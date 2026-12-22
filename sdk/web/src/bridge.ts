// For pages in Electron and Tauri. The client runs in the main process or in Rust, so all windows are one install.
import { type Controls, type ConfigInfo, type Details, type Refreshed, Reads, goodDetails } from './controls.ts';
import { type Dwell, type Status } from './core.ts';
import { type Kind, type Props, type Values, goodEvent, goodFeedback, isGroup, parse } from './rules.ts';
import { nothingLost } from './store.ts';

export type * from './core.ts';
export type * from './controls.ts';
export type { Kind, Props, Values } from './rules.ts';

/** Forwards one call to the client on the other side, for example with `ipcRenderer.invoke` or Tauri's `invoke`. */
export type Call = (method: string, args: unknown[]) => Promise<unknown>;

const LOOK = 60_000, AWAY = 'The other side of the bridge does not answer.';

/** Null when the call failed or the other side answered with an error. */
async function safe(call: Call, method: string, ...args: unknown[]): Promise<unknown> {
  try {
    const answer = await call(method, args);
    return isGroup(answer) && typeof answer.error === 'string' ? null : answer ?? null;
  } catch { return null; }
}

class FarControls extends Reads implements Controls {
  private call: Call;
  private known: ConfigInfo = { lastAnswer: null, problem: AWAY, waiting: false };
  constructor(call: Call) { super(); this.call = call; }

  async look() {
    const s = await safe(this.call, 'config.snapshot');
    if (!isGroup(s)) return;
    this.known = s.info as ConfigInfo;
    this.take(isGroup(s.values) ? s.values : {}, isGroup(s.defaults) ? s.defaults : {});
  }
  async refresh() {
    const answer = await safe(this.call, 'config.refresh');
    await this.look();
    return (answer ?? 'failed') as Refreshed;
  }
  async apply() {
    const changed = await safe(this.call, 'config.apply') === true;
    await this.look();
    return changed;
  }
  info() { return this.known; }
}

class Bridge implements Dwell {
  readonly config: FarControls;
  private call: Call;
  private timer: ReturnType<typeof setInterval>;
  constructor(call: Call) {
    this.call = call;
    this.config = new FarControls(call);
    // shortcut: values that count at once are noticed within a minute; let the other side push them when somebody needs it sooner.
    this.timer = setInterval(() => void this.config.look(), LOOK);
    (this.timer as { unref?(): void }).unref?.();
  }
  setConsent(analytics: boolean) { void safe(this.call, 'setConsent', analytics); }
  /** What JSON leaves of the properties, as on a website. The channel cannot carry everything, for example functions. An event that is not valid goes without a name, and the other side counts it. */
  track(name: string, props: Props = {}) {
    const text = goodEvent(name, props);
    void safe(this.call, 'track', ...text === null ? ['', {}] : [name, parse(text)]);
  }
  identify(token: string) { void safe(this.call, 'identify', token); }
  reset() { void safe(this.call, 'reset'); }
  feedback(kind: Kind, score: number | null, message = '') {
    if (!goodFeedback(kind, score, message)) return false;
    void safe(this.call, 'feedback', kind, score ?? null, message);
    return true;
  }
  setDetails(details: Details) { void safe(this.call, 'setDetails', goodDetails(details)); }
  setInUse(inUse: boolean) { void safe(this.call, 'setInUse', inUse); }
  async status() {
    const status = await safe(this.call, 'status');
    return (status ?? { consent: false, waiting: 0, messages: 0, dropped: nothingLost(), lastSent: null, problem: AWAY, saved: false }) as Status;
  }
  async flush() { await safe(this.call, 'flush'); }
  /** Ends only this page's side. */
  async close() { clearInterval(this.timer); }
}

/** Gives a working object in any case. Waits once, for the values of the controls. */
export async function connectDwell(call: Call): Promise<Dwell> {
  const bridge = new Bridge(call);
  await bridge.config.look();
  return bridge;
}
