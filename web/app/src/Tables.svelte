<script lang="ts">
  import { tableViews } from './adapter';

  interface Props {
    /** The `tables` member of the local document. */
    tables: Record<string, unknown>;
  }
  let { tables }: Props = $props();

  const views = $derived(tableViews(tables));
</script>

<!-- The read-only view of the decoded tables: it walks the document and holds no list of names. Every value is text. -->
{#each views as view (view.name)}
  <section class="tables">
    <h2>{view.name}</h2>
    {#if view.rows.length === 0}
      <p>no entries</p>
    {:else}
      <table>
        <thead>
          <tr>
            {#each view.columns as column (column)}<th scope="col">{column}</th>{/each}
          </tr>
        </thead>
        <tbody>
          {#each view.rows as row, i (i)}
            <tr>
              {#each view.columns as column (column)}<td>{row.get(column) ?? ''}</td>{/each}
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </section>
{/each}

<style>
  table {
    border-collapse: collapse;
    font-size: 0.85rem;
  }
  th,
  td {
    border: 1px solid #ccc;
    padding: 0.2rem 0.4rem;
    text-align: left;
    vertical-align: top;
  }
  section {
    overflow-x: auto;
  }
</style>
