<!-- What the numbers of a card mean. Folded, at the end of the card. -->
<script lang="ts">
  import { DEFINITIONS, type Definition } from '../lib/definitions';
  import Icon from './Icon.svelte';
  let { of }: { of: Definition[] } = $props();
  const list = $derived(of.map(id => DEFINITIONS[id]));
</script>

<details class="more counted"><summary><Icon name="next" />How is this counted?<span class="sr"> {list.map(d => d.name).join(', ')}</span></summary>
  <dl>{#each list as d (d.name)}<div><dt>{d.name}{#if d.dev}<small class="dev">{d.dev}</small>{/if}</dt><dd>{d.text}</dd></div>{/each}</dl></details>

<style>
  .counted { font-size: .8125rem; color: var(--soft); align-self: end; } summary { display: flex; align-items: center; gap: .35rem; width: fit-content; list-style: none; } summary::-webkit-details-marker { display: none; }
  summary :global(.icon) { width: .75rem; height: .75rem; transition: transform 140ms ease-out; } [open] > summary :global(.icon) { transform: rotate(90deg); }
  dl { display: grid; gap: .75rem; max-width: 44rem; } dt { color: var(--ink); font-weight: var(--label); } dt small { font-weight: 400; }
  @media (max-width: 52rem) { summary { padding-block: .8rem; } }
</style>
