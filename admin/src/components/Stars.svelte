<!-- Five stars, filled as far as the number goes. Always stands beside the number itself, so it is hidden from screen readers. -->
<script lang="ts">
  let { value }: { value: number } = $props();
  const STAR = 'M12 2.6l2.9 5.9 6.5.95-4.7 4.6 1.1 6.45L12 17.45 6.200 20.5l1.1-6.45-4.7-4.6 6.5-.95z';
</script>

<span class="stars" aria-hidden="true">
  {#snippet row()}<svg viewBox="0 0 120 24">{#each [0, 1, 2, 3, 4] as i (i)}<path d={STAR} transform="translate({i * 24} 0)" />{/each}</svg>{/snippet}
  {@render row()}<span style:width="{Math.min(5, Math.max(0, value)) * 20}%">{@render row()}</span>
</span>

<style>
  .stars { position: relative; display: inline-block; flex: none; width: 5em; height: 1em; line-height: 1; }
  .stars svg { display: block; width: 5em; height: 1em; fill: var(--hover); }
  .stars > span { position: absolute; inset: 0 auto 0 0; overflow: hidden; } .stars > span svg { fill: var(--star); }
</style>
