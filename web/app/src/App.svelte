<script lang="ts">
  import { FindingsTable, Overview } from 'rigpack-ui';
  import { isError, modelOf } from './adapter';
  import type { PageModel, ShowResult } from './adapter';
  import Tables from './Tables.svelte';
  import { loadShow } from './wasm';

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
  let chosen: { name: string; bytes: Uint8Array } | null = null;
  let show: Promise<ShowFn> | null = null;

  /** Show the chosen bytes for the audience of the switch. */
  async function update(): Promise<void> {
    if (!chosen) return;
    failure = null;
    try {
      show ??= load();
      const run = await show;
      const r = run(chosen.bytes, shared);
      result = r;
      model = modelOf(chosen.name, chosen.bytes, r);
    } catch {
      model = null;
      result = null;
      failure = 'The page could not read this file.';
    }
  }

  async function audience(event: Event): Promise<void> {
    shared = (event.currentTarget as HTMLInputElement).checked;
    await update();
  }

  async function choose(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    failure = null;
    try {
      chosen = { name: file.name, bytes: new Uint8Array(await file.arrayBuffer()) };
    } catch {
      chosen = null;
      model = null;
      result = null;
      failure = 'The page could not read this file.';
      return;
    }
    await update();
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
    <input type="file" onchange={choose} />
  </label>
  <label>
    <input type="checkbox" checked={shared} onchange={audience} />
    For another person
  </label>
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
