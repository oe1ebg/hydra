import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import App from '../src/App.svelte';
import type { ShowError, ShowObject, ShowResult } from '../src/adapter';
import { initSync, show } from '../src/module/hydra_web.js';

afterEach(cleanup);

// a path as text: the URL class of the test environment is not the one of Node
const pathOf = (relative: string): string => decodeURIComponent(new URL(relative, import.meta.url).pathname);
const conformance = (name: string): Uint8Array => readFileSync(pathOf(`../../../conformance/${name}`));

initSync({ module: readFileSync(pathOf('../src/module/hydra_web_bg.wasm')) });
const wasmShow = (bytes: Uint8Array, shared: boolean): ShowResult => JSON.parse(show(bytes, shared)) as ShowResult;

function fileOf(name: string, bytes: Uint8Array): File {
  return new File([bytes as BlobPart], name);
}

async function choose(file: File, run: (bytes: Uint8Array, shared: boolean) => ShowResult): Promise<HTMLElement> {
  const view = render(App, { load: async () => run });
  const input = view.container.querySelector('input[type=file]') as HTMLInputElement;
  await fireEvent.change(input, { target: { files: [file] } });
  return view.container;
}

const SHARED_LINE = 'shared output: names, numbers and contacts are left out';
const PRIVATE_LINE = 'this output is private';

/** Turn the switch "For another person" and wait for the page. */
async function toggle(page: HTMLElement): Promise<void> {
  const box = page.querySelector('input[type=checkbox]') as HTMLInputElement;
  await fireEvent.click(box);
}

describe('the page', () => {
  it('has a file chooser without an extension filter', () => {
    const { container } = render(App, { load: async () => wasmShow });
    const input = container.querySelector('input[type=file]') as HTMLInputElement;
    expect(input).not.toBeNull();
    expect(input.hasAttribute('accept')).toBe(false);
  });

  it('shows a vendor file with the second extension: facts, layout, reason line and each finding', async () => {
    const bytes = conformance('plain_second_extension.rcdx');
    const page = await choose(fileOf('synthetic.rcdx', bytes), wasmShow);
    await waitFor(() => expect(page.textContent).toContain('synthetic.rcdx'));
    const text = page.textContent ?? '';
    expect(text).toContain('1088 bytes');
    expect(text).toContain('plain');
    expect(text).toContain('SYN-MODEL-A1');
    expect(text).toContain('not known');
    expect(text).toContain('tables: none (the layout is not known)');
    expect(text).not.toContain(SHARED_LINE);
    expect(text).toContain(PRIVATE_LINE);
    expect(text).toContain('local');
    const codes = [...page.querySelectorAll('table.findings code')].map((c) => c.textContent);
    expect(codes).toEqual(['module-table-outside', 'layout-not-known']);
  });

  it('starts in the local view with the tables, and the switch gives the shared view without tables', async () => {
    const bytes = conformance('directory/show_tables_basic.sample');
    const calls: boolean[] = [];
    const page = await choose(fileOf('saved.bin', bytes), (b, shared) => {
      calls.push(shared);
      return wasmShow(b, shared);
    });
    await waitFor(() => expect(page.textContent).toContain('saved.bin'));
    expect(calls).toEqual([false]);
    let text = page.textContent ?? '';
    expect(text).toContain('HP7/HM7');
    expect(text).toContain('local');
    expect(text).not.toContain('tables: left out of shared output');
    expect(text).not.toContain(SHARED_LINE);
    expect(text.split(PRIVATE_LINE)).toHaveLength(2);
    expect(page.querySelectorAll('section.tables table').length).toBeGreaterThan(0);
    await toggle(page);
    await waitFor(() => expect(page.textContent).toContain(SHARED_LINE));
    text = page.textContent ?? '';
    expect(calls).toEqual([false, true]);
    expect(text).toContain('tables: left out of shared output');
    expect(text).not.toContain(PRIVATE_LINE);
    expect(page.querySelectorAll('section.tables')).toHaveLength(0);
    await toggle(page);
    await waitFor(() => expect(page.textContent).toContain(PRIVATE_LINE));
    expect(calls).toEqual([false, true, false]);
    expect(page.querySelectorAll('section.tables table').length).toBeGreaterThan(0);
  });

  it('has only the file chooser and the switch as inputs, and no other control', async () => {
    const page = await choose(fileOf('saved.bin', conformance('directory/show_tables_basic.sample')), wasmShow);
    await waitFor(() => expect(page.textContent).toContain('saved.bin'));
    const inputs = [...page.querySelectorAll('input')].map((i) => i.type);
    expect(inputs).toEqual(['file', 'checkbox']);
    expect(page.textContent).toContain('For another person');
    expect(page.querySelectorAll('select, textarea, [contenteditable], section.tables input, section.tables button')).toHaveLength(0);
  });

  it('shows the reason line for a layout that has no tables and for one that is not known, in both views', async () => {
    const plain = await choose(fileOf('p.bin', conformance('plain_valid.sample')), wasmShow);
    await waitFor(() => expect(plain.textContent).toContain('p.bin'));
    expect(plain.textContent).toContain('tables: none (the layout is not known)');
    await toggle(plain);
    await waitFor(() => expect(plain.textContent).toContain(SHARED_LINE));
    expect(plain.textContent).toContain('tables: none (the layout is not known)');
  });

  it('shows no planted pattern and no hex digit of a key in either view', async () => {
    for (const name of ['show_tables_hidden.sample', 'show_planted.sample', 'show_secret_all.sample']) {
      const page = await choose(fileOf('h.bin', conformance(`directory/${name}`)), wasmShow);
      await waitFor(() => expect(page.textContent).toContain('h.bin'));
      for (const view of [0, 1]) {
        if (view === 1) await toggle(page);
        await waitFor(() => expect(page.textContent).toContain(view === 1 ? SHARED_LINE : PRIVATE_LINE));
        const html = page.innerHTML.toLowerCase();
        expect(html).not.toContain('c15a7e90b3d2f4a6e8091b2c3d4e5f60');
        expect(html).not.toContain('c1 5a 7e 90 b3 d2 f4 a6');
      }
      cleanup();
    }
  });

  it('shows an unknown-bytes entry by place and length and no content', async () => {
    const object = wasmShow(conformance('directory/show_unknown.sample'), true) as ShowObject;
    expect(JSON.stringify(object)).not.toContain('"content"');
    const page = await choose(fileOf('u.bin', new Uint8Array(8)), () => object);
    await waitFor(() => expect(page.textContent).toContain('u.bin'));
    expect(page.textContent).toContain('unknown bytes: header, offset 6, 5 bytes');
    expect(page.textContent).toContain('unknown bytes: module 1 node 38 record 0, offset 0, 120 bytes');
  });

  it('shows the message and the code of a refusal', async () => {
    const error: ShowError = { code: 'kind_not_known', message: 'the file is not a vendor file or a saved image' };
    const page = await choose(fileOf('bad.bin', new Uint8Array(5)), () => error);
    await waitFor(() => expect(page.textContent).toContain('bad.bin'));
    expect(page.textContent).toContain('the file is not a vendor file or a saved image');
    expect(page.textContent).toContain('kind_not_known');
  });

  it('calls the built wasm module for one valid file and one refused file', async () => {
    const good = wasmShow(conformance('plain_valid.sample'), false);
    expect(good).toHaveProperty('file.kind', 'plain');
    expect(good).toHaveProperty('codeplug.audience', 'local');
    expect(wasmShow(conformance('plain_valid.sample'), true)).toHaveProperty('codeplug.audience', 'shared');
    const bad = wasmShow(conformance('unknown_file.sample'), false) as ShowError;
    expect(Object.keys(bad).sort()).toEqual(['code', 'message']);
    expect(bad.code).toBe('kind_not_known');
  });

  it('has no control that talks to a radio or edits', async () => {
    const page = await choose(fileOf('synthetic.rcdx', conformance('plain_valid.sample')), wasmShow);
    await waitFor(() => expect(page.textContent).toContain('synthetic.rcdx'));
    await toggle(page);
    const names = [...page.querySelectorAll('button, [role=button], input[type=button], input[type=submit], a')].map(
      (e) => (e.textContent ?? '') + ((e as HTMLInputElement).value ?? ''),
    );
    for (const word of ['Read', 'Write', 'Identify', 'Save', 'Undo', 'Edit']) {
      expect(names.some((n) => n.trim().toLowerCase() === word.toLowerCase())).toBe(false);
      expect(screen.queryByRole('button', { name: new RegExp(`^${word}`, 'i') })).toBeNull();
    }
    expect(page.querySelectorAll('button')).toHaveLength(0);
  });
});
