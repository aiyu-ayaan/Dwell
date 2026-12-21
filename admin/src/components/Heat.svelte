<!-- Percentages as a grid. Lighter means more. Grey, because each colour already means a device or an app. -->
<script lang="ts" module>
  function channelLum(c: number): number {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  }
  function luminance(rgb: [number, number, number]): number {
    return 0.2126 * channelLum(rgb[0]) + 0.7152 * channelLum(rgb[1]) + 0.0722 * channelLum(rgb[2]);
  }
  /** Guarantees >= 4.5:1 WCAG AA contrast for every greyscale cell in both dark and light themes. */
  function cellColors(v: number, light: boolean): { bg: string; fg: string } {
    const t = Math.min(1, Math.max(0, v) / 55) ** 1.3;
    const from: [number, number, number] = light ? [236, 238, 242] : [40, 42, 48];
    const to: [number, number, number] = light ? [45, 48, 57] : [214, 216, 222];
    let rgb: [number, number, number] = [
      Math.round(from[0] + (to[0] - from[0]) * t),
      Math.round(from[1] + (to[1] - from[1]) * t),
      Math.round(from[2] + (to[2] - from[2]) * t),
    ];
    const lum = luminance(rgb);
    // Avoid the narrow mid-grey dead zone (L in 0.18..0.205) where neither dark ink nor white reaches 4.5:1.
    if (lum > 0.18 && lum < 0.205) {
      rgb = lum < 0.192 ? [112, 114, 120] : [132, 134, 140];
    }
    const fg = luminance(rgb) >= 0.205 ? '#111216' : '#ffffff';
    return { bg: `rgb(${rgb[0]} ${rgb[1]} ${rgb[2]})`, fg };
  }
</script>

<script lang="ts" generics="Row extends { name: string; values: (number | null)[] }">
  import type { Snippet } from 'svelte';
  import { theme } from '../lib/theme.svelte';
  let { cols, rows, none = 'Not yet', name }: { cols: string[]; rows: Row[]; none?: string; name?: Snippet<[Row]> } = $props();
  const rendered = $derived(rows.map(row => ({
    row,
    cells: row.values.map(v => v === null ? null : { v, ...cellColors(v, theme.resolved === 'light') }),
  })));
</script>

<div class="scroll"><table class="heat"><thead><tr><th><span class="sr">Row</span></th>{#each cols as c (c)}<th scope="col">{c}</th>{/each}</tr></thead>
  <tbody>{#each rendered as item, i (i)}<tr><th scope="row">{#if name}{@render name(item.row)}{:else}{item.row.name}{/if}</th>
    {#each item.cells as cell, k (k)}<td>{#if cell === null}<span class="none">{none}</span>{:else}<span style:background={cell.bg} style:color={cell.fg}>{cell.v}%</span>{/if}</td>{/each}</tr>{/each}</tbody></table></div>
