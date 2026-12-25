// Follows the login of the app, so that it calls neither identify nor reset.
import { type Clock } from './platform.ts';

/** A token of who is signed in, `null` for nobody, or `undefined` when it is not known yet. Unknown never signs anybody out. */
export type SignedIn = string | null | undefined;

export interface Login {
  /** Also `undefined` when it fails or takes longer than 10 seconds. `fresh` asks for a new token instead of a saved one. */
  token(fresh: boolean): SignedIn | Promise<SignedIn>;
  /** Gets a function to call when somebody signed in or out. Without it a change is noticed within 5 minutes of use, and what happens until then belongs to the person before. */
  onChange?(changed: () => void): unknown;
}

const EVERY = 5 * 60_000, LONGEST = 10_000;

/** What the follower needs from the client, or from the page side of a bridge. */
interface Around { later: Clock['later']; using(): boolean; may(): boolean | Promise<boolean>; fresh(): Promise<boolean>; says(who: SignedIn, fresh: boolean): Promise<void> }

export class Follower {
  private login: Login;
  private around: Around;
  private wanted = false;
  private asking = false;
  private stopWaiting?: () => void;
  private stopped = false;

  constructor(login: Login | Login['token'], around: Around) {
    this.login = typeof login === 'function' ? { token: login } : login;
    this.around = around;
    try { this.login.onChange?.(() => void this.ask()); } catch { /* then a change is noticed later */ }
  }

  /** One question at a time. A change during a question is asked about after it. Never without consent. */
  async ask() {
    this.wanted = true;
    if (this.asking) return;
    this.asking = true;
    try {
      // Cleared before may(): a yes that comes while it is checked is asked about next.
      while (this.wanted && !this.stopped) {
        this.wanted = false;
        if (!await this.around.may()) continue;
        const fresh = await this.around.fresh();
        await this.around.says(await this.answer(fresh), fresh);
      }
    } catch { this.wanted = false; /* the storage or the bridge failed, so the next question tries again */ } finally { this.asking = false; }
    this.stopWaiting?.();
    if (!this.stopped) this.stopWaiting = this.around.later(EVERY, () => { if (this.around.using()) void this.ask(); });
  }

  private async answer(fresh: boolean): Promise<SignedIn> {
    let stop = () => {};
    try { return await Promise.race([Promise.resolve(this.login.token(fresh)), new Promise<undefined>(end => { stop = this.around.later(LONGEST, () => end(undefined)); })]); } catch { return undefined; } finally { stop(); }
  }

  stop() { this.stopped = true; this.stopWaiting?.(); }
}
