<script lang="ts" module>
  // The drawings of the mockups.
  const PATHS = {
    all: '<path d="M12 3L3.5 7.5 12 12l8.5-4.5L12 3z"/><path d="M3.5 12L12 16.5l8.5-4.5"/><path d="M3.5 16.5L12 21l8.5-4.5"/>',
    web: '<circle cx="12" cy="12" r="8.5"/><ellipse cx="12" cy="12" rx="3.75" ry="8.5"/><path d="M3.75 12h16.5"/>',
    desktop: '<rect x="4" y="4.5" width="16" height="11" rx="2"/><path d="M2.25 19h19.5"/>',
    android: '<rect x="6.5" y="3.5" width="11" height="17" rx="2.5"/><path d="M10.5 6.5h3"/><path d="M10 17.5h4"/>',
    overview: '<path d="M4 19V9M10 19V5M16 19v-7M21 19H3"/>',
    reports: '<path d="M3 17l6-6 4 4 8-9"/>',
    controls: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
    feedback: '<path d="M4 5h16v11H10l-5 4v-4H4z"/>',
    apps: '<rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5"/>',
    devices: '<rect x="2.5" y="5" width="13" height="9" rx="1.5"/><path d="M6 18h6M9 14v4"/><rect x="17" y="8.5" width="5" height="10" rx="1.2"/>',
    places: '<path d="M12 21c5-5.5 7-8.5 7-11.5a7 7 0 10-14 0C5 12.5 7 15.5 12 21z"/><circle cx="12" cy="9.5" r="2.5"/>',
    people: '<circle cx="12" cy="8" r="4"/><path d="M4 21c1-5 4-7 8-7s7 2 8 7"/>',
    settings: '<path d="M12.22 2h-.44a2 2 0 00-2 2v.18a2 2 0 01-1 1.73l-.43.25a2 2 0 01-2 0l-.15-.08a2 2 0 00-2.73.73l-.22.38a2 2 0 00.73 2.73l.15.1a2 2 0 011 1.72v.51a2 2 0 01-1 1.74l-.15.09a2 2 0 00-.73 2.73l.22.38a2 2 0 002.73.73l.15-.08a2 2 0 012 0l.43.25a2 2 0 011 1.73V20a2 2 0 002 2h.44a2 2 0 002-2v-.18a2 2 0 011-1.73l.43-.25a2 2 0 012 0l.15.08a2 2 0 002.73-.73l.22-.39a2 2 0 00-.73-2.73l-.15-.08a2 2 0 01-1-1.74v-.5a2 2 0 011-1.74l.15-.09a2 2 0 00.73-2.73l-.22-.38a2 2 0 00-2.73-.73l-.15.08a2 2 0 01-2 0l-.43-.25a2 2 0 01-1-1.73V4a2 2 0 00-2-2z"/><circle cx="12" cy="12" r="3"/>',
    auto: '<circle cx="12" cy="12" r="8.5"/><path d="M12 3.5a8.5 8.5 0 010 17z" fill="currentColor" stroke="none"/>',
    sun: '<circle cx="12" cy="12" r="3.75"/><path d="M12 2.75v2M12 19.25v2M5.46 5.46l1.42 1.42M17.12 17.12l1.42 1.42M2.75 12h2M19.25 12h2M5.46 18.54l1.42-1.42M17.12 6.88l1.42-1.42"/>',
    moon: '<path d="M20.25 14.25A8 8 0 019.75 3.75a8.5 8.5 0 1010.5 10.5z"/>',
    monitor: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
    calendar: '<rect x="3.5" y="5" width="17" height="15.5" rx="2.25"/><path d="M3.5 9.5h17M8.25 3v3.25M15.75 3v3.25"/>',
    off: '<circle cx="12" cy="12" r="8.5"/><path d="M6 18L18 6"/>',
    back: '<path d="M15 5l-7 7 7 7"/>',
    next: '<path d="M9 5l7 7-7 7"/>',
    agents: '<rect x="4" y="8" width="16" height="12" rx="3"/><path d="M12 4v4M9 13v1.5M15 13v1.5"/><circle cx="12" cy="3.5" r="1"/>',
    account: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="10" r="3"/><path d="M6.5 18.5c1-3 3-4 5.500-4s4.500 1 5.500 4"/>',
    team: '<circle cx="12" cy="8" r="4"/><path d="M4 21c1-5 4-7 8-7s7 2 8 7"/>',
    bell: '<path d="M6 16V11a6 6 0 0112 0v5l1.500 2h-15z"/><path d="M10 20.500a2 2 0 004 0"/>',
    logins: '<path d="M9 7V3M15 7V3M6 7h12v4a6 6 0 01-12 0zM12 17v4"/>',
    changes: '<path d="M4 6h16M4 12h10M4 18h13"/>',
    updown: '<path d="M8 9l4-4 4 4M8 15l4 4 4-4"/>',
    menu: '<path d="M4 7h16M4 12h16M4 17h16"/>',
    close: '<path d="M6 6l12 12M18 6L6 18"/>',
    check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    warn: '<path d="M12 4l9 16H3zM12 10v4M12 17v.2"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    up: '<path d="M6 15l6-6 6 6"/>',
    down: '<path d="M6 9l6 6 6-6"/>',
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg class="icon {name}" viewBox="0 0 24 24" aria-hidden="true">{@html PATHS[name]}</svg>
