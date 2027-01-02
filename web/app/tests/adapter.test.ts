import { describe, expect, it } from 'vitest';
import {
  SHARED_LINE,
  TABLES_LEFT_OUT,
  TABLES_NONE,
  TABLES_NOT_KNOWN,
  PRIVATE_LINE,
  codeOf,
  findingsOf,
  inlineText,
  isHexKey,
  modelOf,
  unknownNotes,
} from '../src/adapter';
import type { ShowObject } from '../src/adapter';
import probesText from './hex-key-probes.json?raw';

const probes = JSON.parse(probesText) as { keys: { key: string; hex: boolean }[]; lengths: { hex: string; bytes: number }[] };

const CODE_PATTERN = /^[a-z][a-z-]*[a-z]$/;

function header(text: string | null, rest = 0) {
  return { text, rest_length: rest, status: 'unconfirmed' };
}

/** A synthetic show object: the layout is not known, one file finding, one finding with a place, two unknown entries. */
function object(layout = 'not known', audience = 'shared'): ShowObject {
  return {
    file: {
      kind: 'plain',
      file_size: 1088,
      image_size: 1024,
      container_version: 2,
      findings: ['extra_bytes'],
      section_a_length: 7,
      section_b_length: 5,
      extra_length: 9,
      model_code: header('SYN-1', 3),
      model_string: header('Synthetic', 5),
      firmware_version: header(null, 0),
    },
    codeplug: {
      audience,
      layout,
      findings: ['layout_not_known', { kind: 'module_table_outside', module: 2, node: 38 }],
      header: { unknown: [{ name: 'header', offset: 6, length: 5 }] },
      modules: [
        {
          module: 1,
          nodes: [
            { node: 38, records: [{ index: 3, unknown: [{ name: 'node-38', offset: 4, length: 7 }] }], rest: { unknown: [{ offset: 1, length: 2 }] } },
          ],
        },
      ],
    },
  };
}

describe('the adapter', () => {
  it('maps the findings to findings of the kit: warning, rule, region, offset null, name as message', () => {
    const f = findingsOf(object());
    expect(f).toEqual([
      { code: 'extra-bytes', severity: 'warning', rule: 'file', offset: null, region: 'file', message: 'extra_bytes' },
      { code: 'layout-not-known', severity: 'warning', rule: 'codeplug', offset: null, region: 'codeplug', message: 'layout_not_known' },
      { code: 'module-table-outside', severity: 'warning', rule: 'codeplug', offset: null, region: 'module 2 node 38', message: 'module_table_outside' },
    ]);
  });

  it('gives a code that matches the pattern of the kit', () => {
    for (const f of findingsOf(object())) expect(f.code).toMatch(CODE_PATTERN);
    expect(codeOf('a_b_c')).toBe('a-b-c');
  });

  it('turns each unknown-bytes entry into a note with its place and length and no content', () => {
    const notes = unknownNotes(object().codeplug);
    expect(notes).toEqual([
      'unknown bytes: header, offset 6, 5 bytes',
      'unknown bytes: module 1 node 38 record 3, offset 4, 7 bytes',
      'unknown bytes: module 1 node 38 rest, offset 1, 2 bytes',
    ]);
    const { st } = modelOf('a.rcdx', new Uint8Array(3), object());
    expect(st.inputReport?.notes).toEqual(expect.arrayContaining(notes));
    expect(JSON.stringify(st)).not.toContain('content');
  });

  it('gives the reason line of the tables as show gives it', () => {
    const lines = (layout: string) => modelOf('a', new Uint8Array(0), object(layout)).st.inputReport?.notes ?? [];
    expect(lines('not known')).toContain(TABLES_NOT_KNOWN);
    expect(lines('HP7/HM7')).toContain(TABLES_LEFT_OUT);
    expect(lines('older series')).toContain(TABLES_NONE);
    expect(lines('not known')).toContain(SHARED_LINE);
    expect(lines('not known')).not.toContain(PRIVATE_LINE);
  });

  it('gives the private line and no left-out line in the local view', () => {
    const local = (layout: string) =>
      modelOf('a', new Uint8Array(0), object(layout, 'local')).st.inputReport?.notes ?? [];
    expect(PRIVATE_LINE).toBe(
      'note: this output is private: it holds names and contacts; the switch "For another person" makes output for another person',
    );
    expect(local('not known')).toContain(PRIVATE_LINE);
    expect(local('not known')).not.toContain(SHARED_LINE);
    expect(local('not known')).toContain(TABLES_NOT_KNOWN);
    expect(local('older series')).toContain(TABLES_NONE);
    expect(local('HP7/HM7')).not.toContain(TABLES_LEFT_OUT);
    const withTables = object('HP7/HM7', 'local');
    withTables.codeplug.tables = { t: [] };
    const notes = modelOf('a', new Uint8Array(0), withTables).st.inputReport?.notes ?? [];
    expect(notes.some((n) => n.startsWith('tables:'))).toBe(false);
    expect(modelOf('a', new Uint8Array(0), withTables).st.info).toMatchObject({ audience: 'local' });
  });

  it('builds the session state itself: a source file of the chosen bytes, facts, layout and audience', () => {
    const bytes = new Uint8Array(1088);
    const { st, summary } = modelOf('vendor.rcdx', bytes, object('HP7/HM7'));
    expect(st.source?.name).toBe('vendor.rcdx');
    expect(st.source?.bytes).toBe(bytes);
    expect(st.source?.detected).toBeNull();
    expect(st.info).toMatchObject({ kind: 'plain', file_size: 1088, layout: 'HP7/HM7', audience: 'shared' });
    expect(st.infoError).toBeNull();
    expect(st.dirty).toBe(false);
    expect(summary.items).toHaveLength(3);
    expect(summary.warnings).toBe(3);
  });

  it('sets infoError for a refusal, with the message and the code', () => {
    const bytes = new Uint8Array(4);
    const { st, summary } = modelOf('x.bin', bytes, { code: 'kind_not_known', message: 'the file is not a vendor file or a saved image' });
    expect(st.infoError).toBe('the file is not a vendor file or a saved image (kind_not_known)');
    expect(st.source?.bytes).toBe(bytes);
    expect(st.info).toBeNull();
    expect(summary.items).toHaveLength(0);
  });
});

describe('the hex-key rule of the adapter', () => {
  it('gives the table of probe keys that the product gives, and the form of a hex value', () => {
    for (const { key, hex } of probes.keys) expect(isHexKey(key), `key ${JSON.stringify(key)}`).toBe(hex);
    expect(probes.keys.some((e) => e.hex)).toBe(true);
    expect(probes.keys.some((e) => !e.hex)).toBe(true);
    for (const { hex, bytes } of probes.lengths) expect(inlineText('hex', hex)).toBe(`[hex, ${bytes} bytes]`);
    // a key that is not a hex key shows its text as it is
    expect(inlineText('name', 'aabb')).toBe('aabb');
  });
});
