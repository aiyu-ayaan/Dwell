<!-- Percentages as a grid in the colour of the room. Stronger means more. The colour stays below half, so the words can always be read. -->
<script lang="ts" generics="Row extends { name: string; values: (number | null)[] }">
  import type { Snippet } from 'svelte';
  let { cols, rows, none = 'Not yet', name }: { cols: string[]; rows: Row[]; none?: string; name?: Snippet<[Row]> } = $props();
  const tint = (v: number) => `color-mix(in srgb, var(--x) ${Math.round(6 + Math.min(1, Math.max(0, v) / 60) * 34)}%, var(--panel))`;
</script>

<div class="scroll"><table class="heat"><thead><tr><th><span class="sr">Row</span></th>{#each cols as c (c)}<th scope="col">{c}</th>{/each}</tr></thead>
  <tbody>{#each rows as row, i (i)}<tr><th scope="row">{#if name}{@render name(row)}{:else}{row.name}{/if}</th>
    {#each row.values as v, k (k)}<td>{#if v === null}<span class="none">{none}</span>{:else}<span style:background={tint(v)}>{v}%</span>{/if}</td>{/each}</tr>{/each}</tbody></table></div>
