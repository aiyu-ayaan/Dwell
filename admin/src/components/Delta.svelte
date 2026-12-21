<script lang="ts">
  let { value }: { value: number | null } = $props();
</script>

{#if value !== null}<span class={['delta', value > 0 && 'up', value < 0 && 'down']}>{value > 0 ? '+' : value < 0 ? '−' : ''}{Math.abs(value)}%<span class="sr"> compared with the days before</span></span>{/if}

<style>
  .delta { font-variant-numeric: tabular-nums; }
</style>
