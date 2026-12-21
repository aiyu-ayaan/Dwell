<!-- A small line without numbers, for a row of a table. The numbers are on the page behind the row. -->
<script lang="ts">
  let { values }: { values: number[] } = $props();
  const most = $derived(Math.max(1, ...values)), at = (v: number, i: number) => `${(i / Math.max(1, values.length - 1) * 96).toFixed(1)},${(22 - v / most * 20).toFixed(1)}`;
</script>

<svg class="trend" viewBox="0 0 96 24" preserveAspectRatio="none" aria-hidden="true"><polyline points={values.map(at).join(' ')} /></svg>
