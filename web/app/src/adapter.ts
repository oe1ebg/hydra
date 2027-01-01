// The adapter of the page: it maps the object of `hydra show --shared --json` to what the views of rigpack-ui take. The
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

/** The reason line for the tables, as `hydra show --shared` gives it (shared audience: the tables are left out). */
export function tablesLine(layout: string): string {
  if (layout === LAYOUT_NOT_KNOWN) return TABLES_NOT_KNOWN;
  return layout === LAYOUT_WITH_TABLES ? TABLES_LEFT_OUT : TABLES_NONE;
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
  notes.push(tablesLine(obj.codeplug.layout));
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
