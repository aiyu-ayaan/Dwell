<!-- What the numbers of a card mean. Folded, at the end of the card. -->
<script lang="ts">
  import { DEFINITIONS, type Definition } from '../lib/definitions';
  let { of }: { of: Definition[] } = $props();
  const list = $derived(of.map(id => DEFINITIONS[id]));
</script>

<details class="more counted"><summary>How is this counted?<span class="sr"> {list.map(d => d.name).join(', ')}</span></summary>
  <dl>{#each list as d (d.name)}<div><dt>{d.name}{#if d.dev}<small class="dev">{d.dev}</small>{/if}</dt><dd>{d.text}</dd></div>{/each}</dl></details>

<style>
  .counted { font-size: .8125rem; color: var(--soft); align-self: end; } summary { width: fit-content; }
  dl { display: grid; gap: .75rem; max-width: 44rem; } dt { color: var(--ink); font-weight: var(--label); } dt small { font-weight: 400; }
  @media (max-width: 52rem) { summary { padding-block: .8rem; } }
</style>
