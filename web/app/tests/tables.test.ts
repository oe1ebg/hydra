import { cleanup, render } from '@testing-library/svelte';
import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import Tables from '../src/Tables.svelte';
import { inlineText, tableViews } from '../src/adapter';
import type { ShowObject, ShowResult } from '../src/adapter';
import { initSync, show } from '../src/module/hydra_web.js';

afterEach(cleanup);

const pathOf = (relative: string): string => decodeURIComponent(new URL(relative, import.meta.url).pathname);
initSync({ module: readFileSync(pathOf('../src/module/hydra_web_bg.wasm')) });
const local = (name: string): ShowObject => {
  const bytes = readFileSync(pathOf(`../../../conformance/directory/${name}`));
  return JSON.parse(show(bytes, false)) as ShowResult as ShowObject;
};

describe('the tables view', () => {
  it('shows every table of the local document with position, fields, marks and status', () => {
    for (const name of ['show_tables_basic.sample', 'show_tables_values.sample']) {
      const doc = local(name);
      const tables = doc.codeplug.tables as Record<string, unknown[]>;
      const { container } = render(Tables, { tables });
      const headings = [...container.querySelectorAll('h2')].map((h) => h.textContent);
      expect(headings).toEqual(Object.keys(tables));
      for (const key of ['digital_channels', 'analog_channels', 'contacts', 'zones']) expect(headings).toContain(key);
      const text = container.textContent ?? '';
      expect(text).toContain('unconfirmed');
      expect(container.querySelectorAll('tbody tr').length).toBe(
        Object.values(tables).reduce((n, t) => n + Math.max(t.length, 0), 0),
      );
      if (name === 'show_tables_values.sample') {
        expect(text).toContain('not_known');
        expect(text).toContain('Analog A');
        expect(text).toContain('37763081');
      }
      expect([...container.querySelectorAll('th')].some((th) => th.textContent === 'position')).toBe(true);
    }
  });

  it('has no input, button or edit control', () => {
    const { container } = render(Tables, { tables: local('show_tables_values.sample').codeplug.tables ?? {} });
    expect(container.querySelectorAll('input, button, select, textarea, [contenteditable]')).toHaveLength(0);
  });

  it('shows an extra table and an extra field with no change of the view', () => {
    const tables = {
      extra_table: [{ position: 1, fields: [{ name: 'extra_field', value: 5, status: 'unconfirmed', marks: ['not_resolved'] }] }],
    };
    const { container } = render(Tables, { tables });
    const text = container.textContent ?? '';
    expect(text).toContain('extra_table');
    expect(text).toContain('extra_field');
    expect(text).toContain('value=5');
    expect(text).toContain('not_resolved');
  });

  it('holds no name of a table in its source', () => {
    const text = (relative: string): string => new TextDecoder().decode(readFileSync(pathOf(relative)));
    const source = text('../src/Tables.svelte') + text('../src/adapter.ts');
    // the word contacts is in the text of a line; a name of a table would stand alone, as a key or a string
    for (const name of ['digital_channels', 'analog_channels', 'contacts', 'zones']) {
      expect(source).not.toMatch(new RegExp(`['"\`.]${name}['"\`]|^\\s*${name}\\s*[:=]`, 'm'));
    }
    expect(text('../src/Tables.svelte')).not.toMatch(/digital_channels|analog_channels|contacts|zones/);
  });

  it('renders markup and control characters as text, never as an element', () => {
    const tables = { t: [{ fields: [{ name: '<b>x</b>\u0007', value: '<img src=x onerror=1>' }] }] };
    const { container } = render(Tables, { tables });
    expect(container.querySelectorAll('img, b')).toHaveLength(0);
    expect(container.textContent).toContain('<img src=x onerror=1>');
    expect(container.textContent).toContain('<b>x</b>');
    const escaped = local('show_tables_escape.sample').codeplug.tables ?? {};
    const page = render(Tables, { tables: escaped });
    expect(page.container.querySelectorAll('img, b, script, i, a, svg')).toHaveLength(0);
  });

  it('shows hex as a byte count and the hidden marker as [hidden]', () => {
    expect(inlineText('hex', 'aabbccdd')).toBe('[hex, 4 bytes]');
    expect(inlineText('tail_hex', '00')).toBe('[hex, 1 bytes]');
    expect(inlineText('after_terminator', '00'.repeat(5))).toBe('[hex, 5 bytes]');
    expect(inlineText('value', { redacted: true })).toBe('[hidden]');
    const tables = { t: [{ fields: [{ name: 'k', value: { hex: 'c15a7e90' }, tail_hex: '0a0b' }, { name: 'h', value: { redacted: true } }] }] };
    const [view] = tableViews(tables);
    const row = [...view.rows[0].values()].join(' ');
    expect(row).toContain('[hex, 4 bytes]');
    expect(row).toContain('[hidden]');
    expect(row).not.toContain('c15a');
    const { container } = render(Tables, { tables });
    expect(container.textContent).not.toMatch(/c15a7e90|0a0b/);
  });
});
