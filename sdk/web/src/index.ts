// The client for websites.
import { Core, type Dwell, type Options } from './core.ts';
import { type Platform } from './platform.ts';
import { browser, nowhere } from './web.ts';

export type * from './core.ts';
export type * from './controls.ts';
export type { Login, SignedIn } from './login.ts';
export type { Kind, Props, Values } from './rules.ts';

class WebCore extends Core {
  private stop = new AbortController();

  constructor(options: Options, out: Platform) {
    super(options, out);
    if (out.off) return;
    const on = (target: EventTarget, names: string, run: (event: Event) => void) => names.split(' ').forEach(name => target.addEventListener(name, run, { passive: true, capture: true, signal: this.stop.signal }));
    const look = () => super.setInUse(document.visibilityState === 'visible');
    on(document, 'visibilitychange', look);
    on(window, 'pageshow', look);
    on(window, 'pagehide', () => super.setInUse(false));
    on(window, 'pointerdown pointermove keydown wheel touchstart', () => this.touch()); // not `scroll`, a page can do that by itself
    on(window, 'online', () => this.wake());
    on(window, 'languagechange', () => this.config.again());
    on(window, 'storage', event => { if (['dwell.consent', 'dwell.elsewhere'].includes((event as StorageEvent).key!)) this.consentChanged(); });
    look();
  }
  /** The browser tells it. */
  override setInUse() {}
  override async close() {
    this.stop.abort();
    super.setInUse(false);
    await super.close();
  }
}

/** Gives a working client in any case. On a server that renders pages it does nothing. `inside` replaces parts of the platform, for tests. */
export function createDwell(options: Options, inside?: Partial<Platform>): Dwell {
  return new WebCore(options, typeof document === 'undefined' && !inside ? nowhere() : { ...browser(), ...inside });
}
