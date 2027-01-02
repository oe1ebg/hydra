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

/** The known pattern that the tests write into a hidden range, and the forms in which it could show up. */
const PATTERN = Uint8Array.from([0xc1, 0x5a, 0x7e, 0x90, 0xb3, 0xd2, 0xf4, 0xa6, 0xe8, 0x09, 0x1b, 0x2c, 0x3d, 0x4e, 0x5f, 0x60]);

function formsOf(pattern: Uint8Array): string[] {
  const hexes = [...pattern].map((b) => b.toString(16).padStart(2, '0'));
  const hex = hexes.join('');
  const spaced = hexes.join(' ');
  const forms = [hex, hex.toUpperCase(), spaced, spaced.toUpperCase(), [...pattern].join(','), [...pattern].join(', ')];
  // base64 at each of the three alignments: the middle part is the same for any neighbour bytes
  for (let lead = 0; lead < 3; lead++) {
    const data = [...new Array<number>(lead).fill(0), ...pattern];
    const s = btoa(String.fromCharCode(...data)).replace(/=+$/, '');
    const skip = Math.ceil((lead * 8) / 6);
    forms.push(s.slice(skip + 1, s.length - 1));
  }
  return forms;
}
const FORMS = formsOf(PATTERN);

function contains(bytes: Uint8Array, pattern: Uint8Array): boolean {
  for (let i = 0; i + pattern.length <= bytes.length; i++) {
    if (pattern.every((b, j) => bytes[i + j] === b)) return true;
  }
  return false;
}

/** The position of the first hidden range of a node, at least 16 bytes long, in the MANIFEST of the directory images. */
function hiddenRangeOf(file: string): number {
  const manifest = JSON.parse(new TextDecoder().decode(readFileSync(pathOf('../../../conformance/directory/MANIFEST.json')))) as Record<string, string>[];
  const range = manifest.find((e) => e.file === file && e.type === 'range' && e.place === 'node' && Number(e.length) >= PATTERN.length);
  if (!range) throw new Error(`no hidden range for ${file}`);
  return Number(range.position);
}

async function choose(file: File, run: (bytes: Uint8Array, shared: boolean) => ShowResult): Promise<HTMLElement> {
  const view = render(App, { load: async () => run });
  const input = view.container.querySelector('input[type=file]') as HTMLInputElement;
  await fireEvent.change(input, { target: { files: [file] } });
  return view.container;
}

const SHARED_LINE = 'shared output: names, numbers and contacts are left out';
const PRIVATE_LINE =
  'note: this output is private: it holds names and contacts; the switch "For another person" makes output for another person';
const TABLES_NOT_KNOWN = 'tables: none (the layout is not known)';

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

  it('has only the file chooser, the switch and the example button as controls', async () => {
    const page = await choose(fileOf('saved.bin', conformance('directory/show_tables_basic.sample')), wasmShow);
    await waitFor(() => expect(page.textContent).toContain('saved.bin'));
    const inputs = [...page.querySelectorAll('input')].map((i) => i.type);
    expect(inputs).toEqual(['file', 'checkbox']);
    const buttons = [...page.querySelectorAll('button')];
    expect(buttons).toHaveLength(1);
    expect(screen.getAllByRole('button', { name: 'Show an example file' })).toHaveLength(1);
    expect(buttons[0].type).toBe('button');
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
    const found = (page: HTMLElement): string[] => {
      const haystack = [page.innerHTML, page.textContent ?? ''];
      return FORMS.filter((f) => haystack.some((h) => h.includes(f)));
    };
    // the control: a document where each hidden marker holds the pattern as text, under a key that is not a hex key
    const hex = FORMS[0];
    const reveal = (v: unknown): unknown => {
      if (Array.isArray(v)) return v.map(reveal);
      if (typeof v === 'object' && v !== null) {
        const o = v as Record<string, unknown>;
        if (Object.keys(o).length === 1 && o.redacted === true) return hex;
        return Object.fromEntries(Object.entries(o).map(([k, x]) => [k, reveal(x)]));
      }
      return v;
    };
    let tables = 0;
    let markers = 0;
    for (const name of ['show_tables_hidden.sample', 'show_planted.sample', 'show_secret_all.sample']) {
      // the pattern goes into memory, into the first hidden range of a node (from the MANIFEST)
      const image = Uint8Array.from(conformance(`directory/${name}`));
      image.set(PATTERN, hiddenRangeOf(name));
      expect(contains(image, PATTERN), name).toBe(true);
      const page = await choose(fileOf('h.bin', image), wasmShow);
      await waitFor(() => expect(page.textContent).toContain('h.bin'));
      tables += page.querySelectorAll('section.tables').length;
      const markerShown = (page.textContent ?? '').includes('[hidden]');
      expect(found(page), name).toEqual([]);
      await toggle(page);
      await waitFor(() => expect(page.textContent).toContain(SHARED_LINE));
      expect(found(page), name).toEqual([]);
      cleanup();
      // control: the same search finds the pattern when the hidden marker is off. In the value, for each image; on the
      // page, where the page shows a hidden marker (the tables of the image whose node is hidden as a whole)
      expect(JSON.stringify(reveal(wasmShow(image, false))), name).toContain(hex);
      const revealed = await choose(fileOf('h.bin', image), (b, shared) => reveal(wasmShow(b, shared)) as ShowResult);
      await waitFor(() => expect(revealed.textContent).toContain('h.bin'));
      if (markerShown) expect(found(revealed), name).toContain(hex);
      markers += markerShown ? 1 : 0;
      cleanup();
    }
    expect(markers).toBeGreaterThan(0);
    expect(tables).toBeGreaterThan(0);
  });

  it('shows no tables and the reason line for a file whose layout is not known, in both views', async () => {
    const page = await choose(fileOf('u.bin', conformance('directory/show_unknown.sample')), wasmShow);
    await waitFor(() => expect(page.textContent).toContain('u.bin'));
    let text = page.textContent ?? '';
    expect(page.querySelectorAll('section.tables')).toHaveLength(0);
    expect(text).toContain(TABLES_NOT_KNOWN);
    expect(text).toContain(PRIVATE_LINE);
    expect(text).not.toContain(SHARED_LINE);
    await toggle(page);
    await waitFor(() => expect(page.textContent).toContain(SHARED_LINE));
    text = page.textContent ?? '';
    expect(page.querySelectorAll('section.tables')).toHaveLength(0);
    expect(text).toContain(TABLES_NOT_KNOWN);
    expect(text).not.toContain(PRIVATE_LINE);
  });

  it('the intro and the private line fit the chosen view and name the switch, not a command flag', async () => {
    const introOf = (page: HTMLElement): string => page.querySelector('main > p')?.textContent?.replace(/\s+/g, ' ') ?? '';
    // before any file: the local view
    const start = render(App, { load: async () => wasmShow });
    let intro = introOf(start.container);
    expect(intro).toContain('The view is local');
    expect(intro).not.toContain('The view is shared');
    cleanup();
    const page = await choose(fileOf('saved.bin', conformance('directory/show_tables_basic.sample')), wasmShow);
    await waitFor(() => expect(page.textContent).toContain('saved.bin'));
    intro = introOf(page);
    expect(intro).toContain('The view is local');
    expect(intro).toContain('it holds names and contacts');
    expect(intro).toContain('switch "For another person"');
    expect(intro).not.toContain('The view is shared');
    expect(intro).toContain('stays in your browser');
    expect(intro).toContain('does not connect to a radio');
    expect((page.textContent ?? '').split(PRIVATE_LINE)).toHaveLength(2);
    await toggle(page);
    await waitFor(() => expect(page.textContent).toContain(SHARED_LINE));
    intro = introOf(page);
    expect(intro).toContain('The view is shared');
    expect(intro).toContain('names, numbers and contacts are left out');
    expect(intro).toContain('switch "For another person"');
    expect(intro).not.toContain('The view is local');
    expect(intro).toContain('stays in your browser');
    expect(page.textContent).not.toContain(PRIVATE_LINE);
    for (const view of [0, 1]) {
      if (view === 1) await toggle(page);
      await waitFor(() => expect(page.textContent).toContain(view === 1 ? PRIVATE_LINE : SHARED_LINE));
      // no text of the page holds a command flag
      expect(page.textContent).not.toMatch(/(^|\s)--/);
      expect(page.innerHTML).not.toContain('--shared');
    }
    intro = introOf(page);
    expect(intro).toContain('The view is local');
    expect(intro).not.toContain('The view is shared');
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
    const buttons = [...page.querySelectorAll('button')];
    expect(buttons).toHaveLength(1);
    expect(screen.getAllByRole('button', { name: 'Show an example file' })).toHaveLength(1);
  });
});

const EXAMPLE_NOTICE = 'This is a generated example file. It is not from a radio and it is not your file.';
const EXAMPLE_FAILURE = 'The page could not load the example file.';
const SAMPLE = 'directory/show_tables_basic.sample';

/** Replace fetch for one test; the calls are the URLs that were asked for. */
function stubFetch(answer: () => Promise<Response>): { calls: string[]; restore: () => void } {
  const original = globalThis.fetch;
  const calls: string[] = [];
  globalThis.fetch = ((input: RequestInfo | URL) => {
    calls.push(String(input));
    return answer();
  }) as typeof fetch;
  return { calls, restore: () => void (globalThis.fetch = original) };
}

const sampleResponse = (): Promise<Response> => Promise.resolve(new Response(conformance(SAMPLE) as BlobPart));

async function press(page: HTMLElement): Promise<void> {
  await fireEvent.click(screen.getByRole('button', { name: 'Show an example file' }));
  void page;
}

describe('the example file', () => {
  it('the example button shows the example through the same function as a chosen file', async () => {
    const stub = stubFetch(sampleResponse);
    try {
      const seen: { bytes: Uint8Array; shared: boolean }[] = [];
      const run = (b: Uint8Array, shared: boolean): ShowResult => {
        seen.push({ bytes: b, shared });
        return wasmShow(b, shared);
      };
      const view = render(App, { load: async () => run });
      await press(view.container);
      await waitFor(() => expect(view.container.textContent).toContain('generated-example.sample'));
      await toggle(view.container);
      await waitFor(() => expect(seen).toHaveLength(2));
      expect(seen.map((s) => s.shared)).toEqual([false, true]);
      for (const s of seen) expect([...s.bytes]).toEqual([...conformance(SAMPLE)]);
      await toggle(view.container);
      await waitFor(() => expect(seen).toHaveLength(3));
      const example = view.container.querySelector('section.tables')?.innerHTML;
      cleanup();
      const other = await choose(fileOf('generated-example.sample', conformance(SAMPLE)), wasmShow);
      await waitFor(() => expect(other.textContent).toContain('generated-example.sample'));
      expect(other.querySelector('section.tables')?.innerHTML).toBe(example);
    } finally {
      stub.restore();
    }
  });

  it('the example shows the tables in the local view and the shared line in the shared view', async () => {
    const stub = stubFetch(sampleResponse);
    try {
      const view = render(App, { load: async () => wasmShow });
      await press(view.container);
      await waitFor(() => expect(view.container.textContent).toContain('generated-example.sample'));
      const page = view.container;
      expect(page.querySelectorAll('section.tables table').length).toBeGreaterThan(0);
      expect(page.textContent).toContain(PRIVATE_LINE);
      await toggle(page);
      await waitFor(() => expect(page.textContent).toContain(SHARED_LINE));
      expect(page.querySelectorAll('section.tables')).toHaveLength(0);
      await toggle(page);
      await waitFor(() => expect(page.textContent).toContain(PRIVATE_LINE));
      expect(page.querySelectorAll('section.tables table').length).toBeGreaterThan(0);
    } finally {
      stub.restore();
    }
  });

  it('the example makes one request to the own origin and none before the button is pressed', async () => {
    const stub = stubFetch(sampleResponse);
    try {
      const view = render(App, { load: async () => wasmShow });
      expect(stub.calls).toHaveLength(0);
      await press(view.container);
      await waitFor(() => expect(view.container.textContent).toContain('generated-example.sample'));
      expect(stub.calls).toHaveLength(1);
      const url = new URL(stub.calls[0], window.location.href);
      expect(url.origin).toBe(window.location.origin);
      expect(['data:', 'blob:']).not.toContain(url.protocol);
      await toggle(view.container);
      await waitFor(() => expect(view.container.textContent).toContain(SHARED_LINE));
      expect(stub.calls).toHaveLength(1);
    } finally {
      stub.restore();
    }
  });

  it('the example shows the notice that it is generated, and a chosen file removes it', async () => {
    const stub = stubFetch(sampleResponse);
    try {
      const view = render(App, { load: async () => wasmShow });
      const page = view.container;
      await press(page);
      await waitFor(() => expect(page.textContent).toContain('generated-example.sample'));
      for (const view2 of [0, 1]) {
        if (view2 === 1) await toggle(page);
        await waitFor(() => expect(page.textContent).toContain(view2 === 1 ? SHARED_LINE : PRIVATE_LINE));
        expect(page.textContent).toContain(EXAMPLE_NOTICE);
        expect(page.textContent).toContain('generated-example.sample');
        expect(page.querySelector('main > p')?.textContent).toContain('Choose a codeplug file');
      }
      const input = page.querySelector('input[type=file]') as HTMLInputElement;
      await fireEvent.change(input, { target: { files: [fileOf('mine.bin', conformance(SAMPLE))] } });
      await waitFor(() => expect(page.textContent).toContain('mine.bin'));
      expect(page.textContent).not.toContain(EXAMPLE_NOTICE);
    } finally {
      stub.restore();
    }
  });

  it('a failed load of the example shows a message and no document', async () => {
    for (const answer of [
      () => Promise.reject(new Error('offline')),
      () => Promise.resolve(new Response('no', { status: 404 })),
    ]) {
      const stub = stubFetch(answer);
      try {
        const view = render(App, { load: async () => wasmShow });
        await press(view.container);
        await waitFor(() => expect(view.container.querySelector('[role=alert]')?.textContent).toBe(EXAMPLE_FAILURE));
        expect(view.container.textContent).not.toContain(EXAMPLE_NOTICE);
        expect(view.container.querySelectorAll('section.tables')).toHaveLength(0);
        expect(view.container.textContent).not.toContain('generated-example.sample');
      } finally {
        stub.restore();
        cleanup();
      }
    }
  });

  it('a file chosen while the example loads stays on the page', async () => {
    let release: (r: Response) => void = () => {};
    const stub = stubFetch(() => new Promise<Response>((resolve) => void (release = resolve)));
    try {
      const view = render(App, { load: async () => wasmShow });
      const page = view.container;
      await press(page);
      const input = page.querySelector('input[type=file]') as HTMLInputElement;
      await fireEvent.change(input, { target: { files: [fileOf('mine.bin', conformance(SAMPLE))] } });
      await waitFor(() => expect(page.textContent).toContain('mine.bin'));
      release(new Response(conformance(SAMPLE) as BlobPart));
      await new Promise((r) => setTimeout(r, 50));
      expect(page.textContent).toContain('mine.bin');
      expect(page.textContent).not.toContain('generated-example.sample');
      expect(page.textContent).not.toContain(EXAMPLE_NOTICE);
    } finally {
      stub.restore();
    }
  });

  it('the notice is never shown over a chosen file', async () => {
    const stub = stubFetch(sampleResponse);
    try {
      const view = render(App, { load: async () => wasmShow });
      const page = view.container;
      let releaseRead: (b: ArrayBuffer) => void = () => {};
      const file = fileOf('mine.bin', conformance(SAMPLE));
      file.arrayBuffer = () => new Promise<ArrayBuffer>((resolve) => void (releaseRead = resolve));
      const input = page.querySelector('input[type=file]') as HTMLInputElement;
      await fireEvent.change(input, { target: { files: [file] } });
      await press(page);
      await waitFor(() => expect(page.textContent).toContain('generated-example.sample'));
      releaseRead(conformance(SAMPLE).slice().buffer as ArrayBuffer);
      await new Promise((r) => setTimeout(r, 50));
      const shows = page.textContent ?? '';
      expect(shows.includes('mine.bin') && shows.includes(EXAMPLE_NOTICE)).toBe(false);
      expect(shows).toContain('generated-example.sample');
      await waitFor(() => expect(page.textContent).toContain(EXAMPLE_NOTICE));
    } finally {
      stub.restore();
    }
  });

  it('a failed show of the example shows the failure and no notice', async () => {
    const stub = stubFetch(sampleResponse);
    try {
      const view = render(App, {
        load: async () => () => {
          throw new Error('broken');
        },
      });
      await press(view.container);
      await waitFor(() => expect(view.container.querySelector('[role=alert]')).not.toBeNull());
      expect(view.container.textContent).not.toContain(EXAMPLE_NOTICE);
      expect(view.container.querySelectorAll('section.tables')).toHaveLength(0);
    } finally {
      stub.restore();
    }
  });

  it('pressing the example button clears the file chooser', async () => {
    const stub = stubFetch(sampleResponse);
    try {
      const view = render(App, { load: async () => wasmShow });
      const page = view.container;
      const input = page.querySelector('input[type=file]') as HTMLInputElement;
      await fireEvent.change(input, { target: { files: [fileOf('mine.bin', conformance(SAMPLE))] } });
      await waitFor(() => expect(page.textContent).toContain('mine.bin'));
      await press(page);
      await waitFor(() => expect(page.textContent).toContain('generated-example.sample'));
      expect(input.value).toBe('');
      await waitFor(() => expect(page.textContent).toContain(EXAMPLE_NOTICE));
    } finally {
      stub.restore();
    }
  });
});
