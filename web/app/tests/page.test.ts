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
const wasmShow = (bytes: Uint8Array): ShowResult => JSON.parse(show(bytes)) as ShowResult;

function fileOf(name: string, bytes: Uint8Array): File {
  return new File([bytes as BlobPart], name);
}

async function choose(file: File, run: (bytes: Uint8Array) => ShowResult): Promise<HTMLElement> {
  const view = render(App, { load: async () => run });
  const input = view.container.querySelector('input[type=file]') as HTMLInputElement;
  await fireEvent.change(input, { target: { files: [file] } });
  return view.container;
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
    expect(text).toContain('shared output: names, numbers and contacts are left out');
    const codes = [...page.querySelectorAll('table.findings code')].map((c) => c.textContent);
    expect(codes).toEqual(['module-table-outside', 'layout-not-known']);
  });

  it('shows a saved image with the layout that has tables, and the reason that they are left out', async () => {
    const bytes = conformance('directory/show_tables_basic.sample');
    const page = await choose(fileOf('saved.bin', bytes), wasmShow);
    await waitFor(() => expect(page.textContent).toContain('saved.bin'));
    const text = page.textContent ?? '';
    expect(text).toContain('HP7/HM7');
    expect(text).toContain('tables: left out of shared output');
  });

  it('shows an unknown-bytes entry by place and length and no content', async () => {
    const object = wasmShow(conformance('directory/show_unknown.sample')) as ShowObject;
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
    const good = wasmShow(conformance('plain_valid.sample'));
    expect(good).toHaveProperty('file.kind', 'plain');
    const bad = wasmShow(conformance('unknown_file.sample')) as ShowError;
    expect(Object.keys(bad).sort()).toEqual(['code', 'message']);
    expect(bad.code).toBe('kind_not_known');
  });

  it('has no control that talks to a radio or edits', async () => {
    const page = await choose(fileOf('synthetic.rcdx', conformance('plain_valid.sample')), wasmShow);
    await waitFor(() => expect(page.textContent).toContain('synthetic.rcdx'));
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
