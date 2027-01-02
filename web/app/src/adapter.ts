// The adapter of the page: it maps the object of the local or the shared view of `hydra show --json` to what the views of
// rigpack-ui take, and holds the logic of the product's read-only Tables view. The
// kit's views read a session state that a kit session fills. The page creates no session (the kit session opens a file
// with a lossless export and has no shared audience), so this module builds the state itself. Every mapping closes one
// gap of the kit at the pin; openspec/specs/product-web/spec.md (H14.10) lists them.
import type { FindingsSummary, SessionState } from 'rigpack-ui/logic';
import { summarize } from 'rigpack-ui/logic';
import type { CheckReport, Finding, Info } from 'rigpack-js';

/** A header value of the file facts. */
export interface HeaderText {
  text: string | null;
  rest_length: number;
  status: string;
}

/** The `file` member of the show object. */
export interface FileFacts {
  kind: string;
  file_size: number;
  image_size: number;
  container_version: number | null;
  findings: string[];
  section_a_length: number | null;
  section_b_length: number | null;
  extra_length: number;
  model_code: HeaderText;
  model_string: HeaderText;
  firmware_version: HeaderText;
}

/** A finding of the codeplug: its name, or an object with the kind and the place. */
export type CodeplugFinding = string | { kind: string; module?: number | null; node?: number | null };

/** An entry of unknown bytes: its place and length. It holds no content. */
export interface UnknownEntry {
  name?: string;
  offset: number;
  length: number;
}

export interface Record_ {
  index?: number;
  unknown?: UnknownEntry[];
}

export interface Node_ {
  node: number;
  records?: Record_[];
  rest?: { unknown?: UnknownEntry[] } | null;
}

export interface Module_ {
  module: number;
  nodes?: Node_[];
}

/** The `codeplug` member of the show object. */
export interface Codeplug {
  audience: string;
  layout: string;
  findings?: CodeplugFinding[];
  header?: { unknown?: UnknownEntry[] };
  modules?: Module_[];
  /** The decoded tables of the local view: a member for each table. The shared view has none. */
  tables?: Record<string, unknown>;
}

export interface ShowObject {
  file: FileFacts;
  codeplug: Codeplug;
}

/** The error object of a refused file. */
export interface ShowError {
  code: string;
  message: string;
}

export type ShowResult = ShowObject | ShowError;

export function isError(r: ShowResult): r is ShowError {
  return 'code' in r && 'message' in r && !('file' in r);
}

/** What the page gives to its views. */
export interface PageModel {
  st: SessionState;
  summary: FindingsSummary;
}

/** The lines that `hydra show --shared` writes for the tables, which the shared document does not hold. */
export const TABLES_NOT_KNOWN = 'tables: none (the layout is not known)';
export const TABLES_LEFT_OUT = 'tables: left out of shared output';
export const TABLES_NONE = 'tables: none (the layout has no tables)';
export const SHARED_LINE = 'shared output: names, numbers and contacts are left out';
/** The user word for a layout that is not known, and for the one layout that has tables (names module of the product). */
const LAYOUT_NOT_KNOWN = 'not known';
const LAYOUT_WITH_TABLES = 'HP7/HM7';

/** The line of a local view: the stderr line of `hydra show`, with the switch of the page in place of the flag. */
export const PRIVATE_LINE =
  'note: this output is private: it holds names and contacts; the switch "For another person" makes output for another person';

/**
 * The reason line for the tables, as `hydra show` gives it when the document has no tables. The shared audience leaves
 * the tables of the layout that has them out.
 */
export function tablesLine(layout: string, audience = 'shared'): string {
  if (layout === LAYOUT_NOT_KNOWN) return TABLES_NOT_KNOWN;
  return layout === LAYOUT_WITH_TABLES && audience === 'shared' ? TABLES_LEFT_OUT : TABLES_NONE;
}

/** The kit's code pattern (`^[a-z][a-z-]*[a-z]$`): a hydra name with underscores gets hyphens. */
export function codeOf(name: string): string {
  return name.replace(/_/g, '-');
}

/** A place of a finding: `module 1 node 38`, or the name of the member that holds it. */
function regionOf(f: CodeplugFinding): string {
  if (typeof f === 'string') return 'codeplug';
  const parts: string[] = [];
  if (f.module !== undefined && f.module !== null) parts.push(`module ${f.module}`);
  if (f.node !== undefined && f.node !== null) parts.push(`node ${f.node}`);
  return parts.length > 0 ? parts.join(' ') : 'codeplug';
}

function finding(rule: 'file' | 'codeplug', name: string, region: string): Finding {
  // `show` has no severity: warning is the choice of this adapter (design.md of the change)
  return { code: codeOf(name), severity: 'warning', rule, offset: null, region, message: name };
}

/** The findings of the file and of the codeplug as findings of the kit. */
export function findingsOf(obj: ShowObject): Finding[] {
  const out: Finding[] = obj.file.findings.map((n) => finding('file', n, 'file'));
  for (const f of obj.codeplug.findings ?? []) {
    out.push(finding('codeplug', typeof f === 'string' ? f : f.kind, regionOf(f)));
  }
  return out;
}

function unknownLine(place: string, e: UnknownEntry): string {
  return `unknown bytes: ${place}, offset ${e.offset}, ${e.length} bytes`;
}

/** One line for each entry of unknown bytes, with its place and length and no content. */
export function unknownNotes(cp: Codeplug): string[] {
  const notes: string[] = [];
  for (const e of cp.header?.unknown ?? []) notes.push(unknownLine('header', e));
  for (const m of cp.modules ?? []) {
    for (const n of m.nodes ?? []) {
      const place = `module ${m.module} node ${n.node}`;
      for (const r of n.records ?? []) {
        for (const e of r.unknown ?? []) notes.push(unknownLine(`${place} record ${r.index ?? 0}`, e));
      }
      for (const e of n.rest?.unknown ?? []) notes.push(unknownLine(`${place} rest`, e));
    }
  }
  return notes;
}

function headerText(v: HeaderText): string {
  const text = v.text === null ? 'none' : v.text;
  return `${text} (${v.status}, ${v.rest_length} bytes after the first zero byte)`;
}

/** The file facts and the layout and audience as the rows of Overview. */
export function infoOf(obj: ShowObject): Info {
  const f = obj.file;
  const length = (n: number | null): string => (n === null ? 'none' : `${n} bytes`);
  return {
    kind: f.kind,
    file_size: f.file_size,
    image_size: f.image_size,
    container_version: f.container_version === null ? 'none' : f.container_version,
    section_a: length(f.section_a_length),
    section_b: length(f.section_b_length),
    extra_bytes: length(f.extra_length),
    model_code: headerText(f.model_code),
    model_string: headerText(f.model_string),
    firmware_version: headerText(f.firmware_version),
    layout: obj.codeplug.layout,
    audience: obj.codeplug.audience,
  };
}

/** The report of the input: the findings, and the notes that Overview shows. */
export function reportOf(obj: ShowObject): CheckReport {
  const notes: string[] = [];
  if (obj.codeplug.audience === 'shared') notes.push(SHARED_LINE);
  else notes.push(PRIVATE_LINE);
  if (obj.codeplug.tables === undefined) notes.push(tablesLine(obj.codeplug.layout, obj.codeplug.audience));
  notes.push(...unknownNotes(obj.codeplug));
  const findings = findingsOf(obj);
  return { format: null, findings, notes, ok: findings.length === 0 };
}

/** A session state with nothing opened: the views read only some of its fields, and the page never edits. */
function emptyState(): SessionState {
  return {
    pending: [],
    staleCheck: null,
    infoError: null,
    source: null,
    info: null,
    document: null,
    inputReport: null,
    report: null,
    dirty: false,
    changed: false,
    canUndo: false,
    canRedo: false,
    log: [],
    error: null,
    second: null,
    diff: null,
    diffLabel: '',
    built: null,
    effects: [],
    restored: null,
    forceSave: false,
  };
}

/**
 * The model of the page for the chosen file and the result of the wasm function. `bytes` are the chosen bytes, which stay in
 * memory: Overview takes the size from them. A refusal sets `infoError`, which Overview shows with its message and code.
 */
export function modelOf(name: string, bytes: Uint8Array, result: ShowResult): PageModel {
  const st = emptyState();
  st.source = { name, bytes, detected: null, kind: 'file' };
  if (isError(result)) {
    st.infoError = `${result.message} (${result.code})`;
    return { st, summary: summarize(null) };
  }
  st.info = infoOf(result);
  const report = reportOf(result);
  st.inputReport = report;
  st.report = report;
  return { st, summary: summarize(report) };
}

// ---- the logic of the Tables view -------------------------------------------------------------------------------------
// The view walks the document: it holds no list of table, field or node names, so a table or a field that the pack adds
// later shows with no change here. Every value becomes text.

/** The kit's marker of a hidden value: an object with the one member `redacted` set to true. */
function isMarker(v: unknown): boolean {
  if (typeof v !== 'object' || v === null || Array.isArray(v)) return false;
  const m = v as Record<string, unknown>;
  return Object.keys(m).length === 1 && m.redacted === true;
}

/** A key whose text is bytes in hex: `hex`, a key that ends in `_hex`, and `after_terminator` (the rule of the product). */
export function isHexKey(key: string): boolean {
  return key === 'hex' || key.endsWith('_hex') || key === 'after_terminator';
}

/** A value as one line of plain text, as the text of `hydra show` does: the marker is `[hidden]`, hex is a byte count. */
export function inlineText(key: string, v: unknown): string {
  if (v === null || v === undefined) return 'none';
  if (isMarker(v)) return '[hidden]';
  if (typeof v === 'string') return isHexKey(key) ? `[hex, ${Math.floor(v.length / 2)} bytes]` : v;
  if (typeof v === 'number' || typeof v === 'boolean') return String(v);
  if (Array.isArray(v)) return `[${v.map((x) => inlineText(key, x)).join(', ')}]`;
  const parts = Object.entries(v as Record<string, unknown>).map(([k, x]) => `${k}=${inlineText(k, x)}`);
  return `{${parts.join(' ')}}`;
}

type Obj = Record<string, unknown>;

function isObj(v: unknown): v is Obj {
  return typeof v === 'object' && v !== null && !Array.isArray(v) && !isMarker(v);
}

/** A list whose items are all objects with a text `name`: each item is a cell of its own, under that name. */
function isNamedList(v: unknown): v is Obj[] {
  return Array.isArray(v) && v.length > 0 && v.every((x) => isObj(x) && typeof x.name === 'string');
}

function cellsInto(out: Map<string, string>, path: string, v: unknown): void {
  const last = path.includes('.') ? path.slice(path.lastIndexOf('.') + 1) : path;
  if (isNamedList(v)) {
    for (const item of v) {
      const rest = Object.entries(item).filter(([k]) => k !== 'name');
      const text = rest.map(([k, x]) => `${k}=${inlineText(k, x)}`).join(' ');
      out.set(path === '' ? String(item.name) : `${path}.${String(item.name)}`, text);
    }
  } else if (isObj(v)) {
    // a list of named items shows its items as cells of this level
    for (const [k, x] of Object.entries(v)) cellsInto(out, isNamedList(x) ? path : path === '' ? k : `${path}.${k}`, x);
  } else {
    out.set(path, inlineText(last, v));
  }
}

/** The cells of one entry of a table, by column: the position, each field, each mark, each unresolved reference. */
export function cellsOf(entry: unknown): Map<string, string> {
  const out = new Map<string, string>();
  cellsInto(out, '', entry);
  return out;
}

/** A table of the document as its columns (in order of first appearance) and one row of cells for each entry. */
export interface TableView {
  name: string;
  columns: string[];
  rows: Map<string, string>[];
}

/** The tables of the document. A table that is not a list is one entry. */
export function tableViews(tables: Record<string, unknown> | undefined): TableView[] {
  return Object.entries(tables ?? {}).map(([name, value]) => {
    const rows = (Array.isArray(value) ? value : [value]).map(cellsOf);
    const columns: string[] = [];
    for (const row of rows) for (const c of row.keys()) if (!columns.includes(c)) columns.push(c);
    return { name, columns, rows };
  });
}
