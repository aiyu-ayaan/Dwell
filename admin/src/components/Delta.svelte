<script lang="ts">
  let { value }: { value: number | null } = $props();
</script>

{#if value !== null}<span class="delta" class:up={value > 0} class:down={value < 0}>{value > 0 ? '+' : value < 0 ? '−' : ''}{Math.abs(value)}%<span class="sr"> compared with the days before</span></span>{/if}
