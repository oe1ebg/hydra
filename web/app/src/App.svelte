<script lang="ts">
  import { FindingsTable, Overview } from 'rigpack-ui';
  import { modelOf } from './adapter';
  import type { PageModel, ShowResult } from './adapter';
  import { loadShow } from './wasm';

  interface Props {
    /** Loads the function of the wasm module; a test gives another one. */
    load?: () => Promise<(bytes: Uint8Array) => ShowResult>;
  }
  let { load = loadShow }: Props = $props();

  let model: PageModel | null = $state(null);
  let failure: string | null = $state(null);
  let show: Promise<(bytes: Uint8Array) => ShowResult> | null = null;

  async function choose(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    failure = null;
    try {
      show ??= load();
      const bytes = new Uint8Array(await file.arrayBuffer());
      const run = await show;
      model = modelOf(file.name, bytes, run(bytes));
    } catch {
      model = null;
      failure = 'The page could not read this file.';
    }
  }
</script>

<main>
  <h1>hydra</h1>
  <p>
    Choose a codeplug file of the vendor software or an image saved by hydra. The page shows the file facts, the layout and the
    findings in the shared view: names, numbers and contacts are left out. The file stays in your browser, and the page does not
    connect to a radio.
  </p>
  <label>
    File
    <input type="file" onchange={choose} />
  </label>
  {#if failure}<p role="alert">{failure}</p>{/if}
  {#if model}
    <Overview st={model.st} />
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
