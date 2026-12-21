<!-- The icon of an app: upload a picture, or give a link to one. -->
<script lang="ts">
  import { message } from '../lib/api';
  import { shrink } from '../lib/picture';
  import Mark from './Mark.svelte';
  let { value = $bindable(), name, tone = 1 }: { value: string | null; name: string; tone?: number } = $props();
  let file = $state<HTMLInputElement>(), error = $state(''), linking = $state(false), link = $state('');
  async function pick() { const f = file?.files?.[0]; if (!f) return; error = ''; try { value = await shrink(f); linking = false; } catch (e) { error = message(e); } file!.value = ''; }
  function use() {
    let ok = false; try { ok = new URL(link.trim()).protocol === 'https:'; } catch { /* not an address */ }
    if (!ok) { error = 'The link has to begin with https://'; return; }
    value = link.trim(); linking = false; error = '';
  }
</script>

<fieldset class="field"><legend>Icon</legend>
  <div class="icon-input"><Mark app={{ name: name || '?', icon: value, tone }} />
    <div class="actions">
      <button type="button" class="button" onclick={() => file?.click()}>Upload a picture</button>
      <button type="button" class="button" aria-expanded={linking} onclick={() => { linking = !linking; link = value?.startsWith('https') ? value : ''; }}>Use a link</button>
      {#if value}<button type="button" class="button danger" onclick={() => (value = null)}>Remove icon</button>{/if}
    </div></div>
  <input bind:this={file} type="file" accept="image/png,image/jpeg,image/webp" hidden onchange={pick} aria-label="Picture for the icon" />
  {#if linking}<div class="with-button"><input type="url" aria-label="Link to the picture" placeholder="https://example.com/icon.png" bind:value={link} onkeydown={e => { if (e.key === 'Enter') { e.preventDefault(); use(); } }} /><button type="button" class="button" onclick={use}>Use it</button></div>{/if}
  <small>PNG, JPEG or WebP. An upload is made small and stored in Dwell. A linked picture stays where it is, and the browsers of your team load it from there.</small>
  {#if error}<p class="bad small" role="alert">{error}</p>{/if}
</fieldset>
