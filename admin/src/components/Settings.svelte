<!-- Settings with their categories. Each one has its own address. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import Shell, { type Context } from './Shell.svelte';
  import Icon, { type IconName } from './Icon.svelte';
  let { section, title, lead, crumbs = [], children, actions }: { section: string; title: string; lead: string; crumbs?: { name: string; href: string }[]; children: Snippet<[Context]>; actions?: Snippet<[Context]> } = $props();
  const SECTIONS: { id: string; icon: IconName; name: string; text: string; href: string; owner?: boolean }[] = [
    { id: 'apps', icon: 'apps', name: 'Apps', text: 'Icon, keys, places, delete', href: '/settings/' },
    { id: 'team', icon: 'team', name: 'Team', text: 'Who may see and change what', href: '/settings/team/', owner: true },
    { id: 'logins', icon: 'logins', name: 'Login services', text: 'Google, Microsoft and others', href: '/settings/logins/', owner: true },
    { id: 'notifications', icon: 'bell', name: 'Notifications', text: 'Discord, ntfy or email', href: '/settings/notifications/', owner: true },
    { id: 'changes', icon: 'changes', name: 'Change log', text: 'Who did what', href: '/settings/changes/', owner: true },
    { id: 'agents', icon: 'agents', name: 'AI agents', text: 'Claude, Copilot, Antigravity and more', href: '/settings/agents/' },
    { id: 'account', icon: 'account', name: 'Your account', text: 'Password, codes and logins', href: '/settings/account/' },
  ];
  /** On a phone the sections are one row that scrolls sideways. */
  const show = (nav: HTMLElement) => nav.querySelector('[aria-current]')?.scrollIntoView({ inline: 'center', block: 'nearest' });
</script>

<Shell page="settings" {title} {lead} {actions} crumbs={[{ name: 'Settings', href: '/settings/' }, ...crumbs]}>
  {#snippet children(context)}
    <div class="settings">
      <nav aria-label="Settings" {@attach show}><ul>{#each SECTIONS.filter(s => context.owner || !s.owner) as s (s.id)}<li><a href={s.href} aria-current={s.id === section ? 'page' : undefined}><Icon name={s.icon} /><span>{s.name}<small>{s.text}</small></span></a></li>{/each}</ul></nav>
      <div class="stack">{@render body(context)}</div>
    </div>
  {/snippet}
</Shell>
{#snippet body(context: Context)}{@render children(context)}{/snippet}
