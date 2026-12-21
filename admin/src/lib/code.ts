/** Code for the developer of an app, for the libraries in sdk/. A change there belongs here too. */
import type { Kind, Platform } from './api.ts';

const quote = (text: string) => JSON.stringify(text), kotlin = (text: string) => quote(text).replaceAll('$', '\\$');
export const GUIDE: Record<Platform, string> = { web: 'web', desktop: 'rust', android: 'android' };

/** From the start to the first event. Nothing is recorded before the consent. */
export function startCode(platform: Platform, url: string, key: string): string {
  if (platform === 'web') return `import { createDwell } from 'dwell-sdk';
export const dwell = createDwell({ url: ${quote(url)}, appKey: ${quote(key)}, version: '1.0.0' });

dwell.setConsent(true);   // after the person agreed. Nothing is recorded before
dwell.track('document_exported', { format: 'pdf' });`;
  if (platform === 'desktop') return `use dwell::{Config, Dwell, props};
let dwell = Dwell::start(Config::new(${quote(url)}, ${quote(key)}, env!("CARGO_PKG_VERSION"), folder));

dwell.set_consent(true);  // after the person agreed. Nothing is recorded before
dwell.set_in_use(true);   // false when the window is no longer in front. The time of use comes from this
dwell.track("document_exported", props! { "format" => "pdf" });`;
  return `// In Application.onCreate
Dwell.start(this, DwellConfig(url = ${kotlin(url)}, appKey = ${kotlin(key)}))

Dwell.setConsent(true)    // after the person agreed. Nothing is recorded before
Dwell.track("document_exported", mapOf("format" to "pdf"))`;
}

/** Reads one control. The value is the one that is built into the app. Kotlin has no short way to write JSON, so there it comes from the defaults. */
export function readCode(platform: Platform, key: string, kind: Kind, value: unknown, details: string[]): string {
  // Always a number with decimals: somebody may change 20 to 20.5, which a read of a whole number would refuse.
  const json = kind === 'json', part = typeof value === 'number' && Number.isInteger(value) ? `${value}.0` : JSON.stringify(value);
  if (platform === 'web') {
    const read = kind === 'switch' ? 'bool' : kind === 'text' ? 'text' : json ? 'json' : 'number';
    return `${details.length ? `dwell.setDetails({ ${details.map(d => `${quote(d)}: …`).join(', ')} });\n` : ''}const value = dwell.config.${read}(${quote(key)}, ${JSON.stringify(value)});`;
  }
  if (platform === 'desktop') {
    const read = kind === 'switch' ? 'bool' : kind === 'text' ? 'text' : json ? 'json' : 'number';
    return `${details.length ? `dwell.set_details(props! { ${details.map(d => `${quote(d)} => …`).join(', ')} });\n` : ''}let value = dwell.config().${read}(${quote(key)}, ${json ? `serde_json::json!(${JSON.stringify(value)})` : part});`;
  }
  const read = kind === 'switch' ? 'bool' : kind === 'text' ? 'text' : json ? 'json' : 'double';
  const given = typeof value === 'string' ? kotlin(value) : part;
  return `${details.length ? `Dwell.setDetails(mapOf(${details.map(d => `${kotlin(d)} to …`).join(', ')}))\n` : ''}val value = Dwell.config.${read}(${kotlin(key)}${json ? '' : `, ${given}`})`;
}
