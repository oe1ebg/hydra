<script lang="ts">
  import { FindingsTable, Overview } from 'rigpack-ui';
  import { isError, modelOf } from './adapter';
  import type { PageModel, ShowResult } from './adapter';
  import Tables from './Tables.svelte';
  import { loadShow } from './wasm';
  // the synthetic conformance sample, referenced from its place: the build copies it as an asset
  import exampleUrl from '../../../conformance/directory/show_tables_basic.sample?url';

  type ShowFn = (bytes: Uint8Array, shared: boolean) => ShowResult;

  interface Props {
    /** Loads the function of the wasm module; a test gives another one. */
    load?: () => Promise<ShowFn>;
  }
  let { load = loadShow }: Props = $props();

  let model: PageModel | null = $state(null);
  let failure: string | null = $state(null);
  let result: ShowResult | null = $state(null);
  let shared = $state(false);
  let example = $state(false);
  let chooser: HTMLInputElement | undefined;
  let chosen: { name: string; bytes: Uint8Array } | null = null;
  let show: Promise<ShowFn> | null = null;

  // Each press of the example button and each file choice starts a new generation.
  // The result of an older generation is dropped and changes no state.
  let generation = 0;

  /** Show the chosen bytes for the audience of the switch. Gives true when they are shown. */
  async function update(token: number): Promise<boolean> {
    if (!chosen) return false;
    const { name, bytes } = chosen;
    failure = null;
    try {
      show ??= load();
      const run = await show;
      if (token !== generation) return false;
      const r = run(bytes, shared);
      result = r;
      model = modelOf(name, bytes, r);
      return true;
    } catch {
      if (token !== generation) return false;
      example = false;
      model = null;
      result = null;
      failure = 'The page could not read this file.';
      return false;
    }
  }

  async function audience(event: Event): Promise<void> {
    shared = (event.currentTarget as HTMLInputElement).checked;
    await update(generation);
  }

  /** Put the bytes of the generated example where a chosen file goes, and show them. */
  async function showExample(): Promise<void> {
    const token = ++generation;
    failure = null;
    if (chooser) chooser.value = '';
    let bytes: Uint8Array;
    try {
      const response = await fetch(exampleUrl);
      if (!response.ok) throw new Error('no example');
      bytes = new Uint8Array(await response.arrayBuffer());
    } catch {
      if (token !== generation) return;
      chosen = null;
      example = false;
      model = null;
      result = null;
      failure = 'The page could not load the example file.';
      return;
    }
    if (token !== generation) return;
    chosen = { name: 'generated-example.sample', bytes };
    example = false;
    if ((await update(token)) && token === generation) example = true;
  }

  async function choose(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const token = ++generation;
    example = false;
    failure = null;
    let bytes: Uint8Array;
    try {
      bytes = new Uint8Array(await file.arrayBuffer());
    } catch {
      if (token !== generation) return;
      chosen = null;
      model = null;
      result = null;
      failure = 'The page could not read this file.';
      return;
    }
    if (token !== generation) return;
    chosen = { name: file.name, bytes };
    await update(token);
  }
</script>

<main>
  <h1>hydra</h1>
  <p>
    Choose a codeplug file of the vendor software or an image saved by hydra. The page shows the file facts, the layout, the
    findings and the tables.
    {#if shared}
      The view is shared: names, numbers and contacts are left out. Turn off the switch "For another person" to get the
      local view.
    {:else}
      The view is local: it holds names and contacts. Turn on the switch "For another person" to get the shared view, which
      leaves names, numbers and contacts out.
    {/if}
    The file stays in your browser, and the page does not connect to a radio.
  </p>
  <label>
    File
    <input type="file" bind:this={chooser} onchange={choose} />
  </label>
  <label>
    <input type="checkbox" checked={shared} onchange={audience} />
    For another person
  </label>
  <button type="button" onclick={showExample}>Show an example file</button>
  {#if example}
    <p>This is a generated example file. It is not from a radio and it is not your file.</p>
  {/if}
  {#if failure}<p role="alert">{failure}</p>{/if}
  {#if model}
    <Overview st={model.st} />
    {#if result && !isError(result) && result.codeplug.tables}
      <Tables tables={result.codeplug.tables} />
    {/if}
    {#if model.summary.items.length > 0}
      <section>
        <h2>Findings: {model.summary.headline}</h2>
        <FindingsTable summary={model.summary} />
      </section>
    {/if}
  {/if}
</main>

<style>
  main {
    max-width: 60rem;
    margin: 0 auto;
    padding: 1rem;
    font-family: system-ui, sans-serif;
  }
</style>
