<!-- A small line without numbers, for a row of a table. The numbers are on the page behind the row. -->
<script lang="ts">
  let { values }: { values: number[] } = $props();
  const points = $derived.by(() => {
    if (!values.length) return '';
    const most = Math.max(1, ...values);
    const denom = Math.max(1, values.length - 1);
    return values.map((v, i) => `${(i / denom * 96).toFixed(1)},${(22 - v / most * 20).toFixed(1)}`).join(' ');
  });
</script>

<svg class="trend" viewBox="0 0 96 24" preserveAspectRatio="none" aria-hidden="true">{#if points}<polygon points="0,24 {points} 96,24" /><polyline {points} />{/if}</svg>
