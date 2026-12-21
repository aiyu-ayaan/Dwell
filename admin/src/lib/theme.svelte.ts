import { parseTheme, resolveTheme, THEME_KEY, type ResolvedTheme, type ThemeChoice } from './theme';

export type { ResolvedTheme, ThemeChoice };

const media = typeof window !== 'undefined' && typeof window.matchMedia === 'function'
  ? window.matchMedia('(prefers-color-scheme: light)')
  : undefined;

function readChoice(): ThemeChoice {
  try {
    return parseTheme(typeof window !== 'undefined' ? window.localStorage.getItem(THEME_KEY) : null);
  } catch {
    return 'system';
  }
}

const initialChoice = readChoice();

export const theme = $state<{ choice: ThemeChoice; resolved: ResolvedTheme }>({
  choice: initialChoice,
  resolved: resolveTheme(initialChoice, media?.matches ?? false),
});

/** Applies the chosen (or current) theme to the document root and reactive state. */
export function applyTheme(choice: ThemeChoice = theme.choice): ResolvedTheme {
  const resolved = resolveTheme(choice, media?.matches ?? false);
  theme.choice = choice;
  theme.resolved = resolved;
  if (typeof document !== 'undefined') {
    document.documentElement.dataset.theme = resolved;
    document.documentElement.style.colorScheme = resolved;
  }
  return resolved;
}

/** Persists the user's theme preference and applies it immediately. */
export function setTheme(choice: ThemeChoice) {
  try {
    if (typeof localStorage !== 'undefined') {
      if (choice === 'system') localStorage.removeItem(THEME_KEY);
      else localStorage.setItem(THEME_KEY, choice);
    }
  } catch {
    // Storage may be unavailable in private browsing or restricted contexts.
  }
  applyTheme(choice);
}

/** Toggles between light and dark themes based on the currently resolved theme. */
export function toggleTheme() {
  setTheme(theme.resolved === 'dark' ? 'light' : 'dark');
}

if (typeof window !== 'undefined') {
  applyTheme(initialChoice);
  media?.addEventListener('change', () => {
    if (theme.choice === 'system') applyTheme('system');
  });
}
