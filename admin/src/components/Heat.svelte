<!-- Percentages as a grid. Lighter means more. Grey, because each colour already means a device or an app. -->
<script lang="ts" generics="Row extends { name: string; values: (number | null)[] }">
  import type { Snippet } from 'svelte';
  import { theme } from '../lib/theme.svelte';
  let { cols, rows, none = 'Not yet', name }: { cols: string[]; rows: Row[]; none?: string; name?: Snippet<[Row]> } = $props();
  const tone = (v: number, light: boolean) => {
    const t = Math.min(1, v / 55) ** 1.3;
    const [from, to] = light ? [[236, 238, 242], [45, 48, 57]] : [[40, 42, 48], [214, 216, 222]];
    return from.map((a, i) => Math.round(a + (to[i] - a) * t));
  };
</script>

<div class="scroll"><table class="heat"><thead><tr><th><span class="sr">Row</span></th>{#each cols as c (c)}<th>{c}</th>{/each}</tr></thead>
  <tbody>{#each rows as r, i (i)}<tr><th scope="row">{#if name}{@render name(r)}{:else}{r.name}{/if}</th>
    {#each r.values as v, k (k)}<td>{#if v === null}<span class="none">{none}</span>{:else}{@const c = tone(v, theme.resolved === 'light')}<span style:background="rgb({c})" style:color={c[0] > 117 ? '#111216' : '#fff'}>{v}%</span>{/if}</td>{/each}</tr>{/each}</tbody></table></div>
