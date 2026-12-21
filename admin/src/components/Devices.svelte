<script lang="ts">
  import type { Devices } from '../lib/api';
  import Shell from './Shell.svelte';
  import Load from './Load.svelte';
  import DevicesPage from './DevicesPage.svelte';
</script>

<Shell page="devices" title="Devices" lead="Where people use your apps: on the web, on desktop and on Android." filters>
  {#snippet children(context)}<Load path="/reports/devices?{context.query}">{#snippet children(data: Devices | null)}<DevicesPage {data} {...context} />{/snippet}</Load>{/snippet}
</Shell>
