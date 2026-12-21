// Turns the world map into SVG shapes for the mockups. Run again only when the map file changes.
//   node tools/build-map.mjs
// Country codes come from the iso-codes package of the operating system. Projection: Equal Earth, which keeps areas comparable.
import { readFileSync, writeFileSync } from 'node:fs';
const here = f => new URL(`../${f}`, import.meta.url);
const topo = JSON.parse(readFileSync(here('map/countries-110m.json')));
const iso = Object.fromEntries(JSON.parse(readFileSync('/usr/share/iso-codes/json/iso_3166-1.json'))['3166-1'].map(c => [c.numeric, c.alpha_2]));
const [A1, A2, A3, A4] = [1.340264, -.081106, .000893, .003796], S = 1000 / (2 * 2.7066299);
function project(lon, lat) {
  const t = Math.asin(Math.sqrt(3) / 2 * Math.sin(lat * Math.PI / 180)), t2 = t * t, t6 = t2 ** 3;
  const x = 2 * Math.sqrt(3) * lon * Math.PI / 180 * Math.cos(t) / (3 * (9 * A4 * t6 * t2 + 7 * A3 * t6 + 3 * A2 * t2 + A1));
  return [500 + x * S, 243 - (t * (A1 + A2 * t2 + t6 * (A3 + A4 * t2))) * S].map(v => +v.toFixed(1));
}
const { scale: [sx, sy], translate: [tx, ty] } = topo.transform;
const arcs = topo.arcs.map(a => { let x = 0, y = 0; return a.map(([dx, dy]) => project((x += dx) * sx + tx, (y += dy) * sy + ty)); });
const ring = ids => ids.flatMap((i, n) => (i < 0 ? [...arcs[~i]].reverse() : arcs[i]).slice(n ? 1 : 0));
// A ring over the date line would draw a line across the whole map. Its far part is mirrored onto the near side.
const onOneSide = p => p.some(([x], i) => i && Math.abs(x - p[i - 1][0]) > 500) ? p.map(([x, y]) => [x < 500 ? 1000 - x : x, y]) : p;
const shape = g => (g.type === 'Polygon' ? [g.arcs] : g.arcs).flat().map(r => { const p = onOneSide(ring(r)); return p.length > 2 ? `M${p.join('L')}Z` : ''; }).join('');
const land = {}, other = [];
for (const g of topo.objects.countries.geometries) {
  const code = iso[g.id];
  if (code === 'AQ') continue;
  if (code) land[code] = shape(g); else other.push(shape(g)); // three areas without an official code
}
writeFileSync(here('world.js'), `// Made by tools/build-map.mjs from world-atlas 2.0.2 (map/LICENSE-world-atlas), data from Natural Earth. Do not edit.\nconst WORLD = ${JSON.stringify(land)};\nconst WORLD_OTHER = ${JSON.stringify(other)};\n`);
console.log(Object.keys(land).length, 'countries,', other.length, 'without a code');
