// Collects the licence texts of every Rust library in the program into THIRD-PARTY-LICENSES.txt.
// Run it after changing dependencies: node packaging/licenses.mjs
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
const args = ['metadata', '--format-version', '1', '--locked'];
const targets = ['x86_64-pc-windows-msvc', 'aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-unknown-linux-gnu', 'wasm32-unknown-unknown'];
const all = new Map();
for (const t of targets) {
  const m = JSON.parse(execFileSync('cargo', [...args, '--filter-platform', t], { maxBuffer: 1 << 28 }));
  const nodes = new Map(m.resolve.nodes.map((n) => [n.id, n]));
  const packages = new Map(m.packages.map((p) => [p.id, p]));
  const todo = [...m.workspace_members];
  const seen = new Set();
  while (todo.length) {
    const id = todo.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    // Build scripts and test helpers are not part of the program.
    for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) todo.push(d.pkg);
  }
  for (const id of seen) if (packages.get(id).source) all.set(id, packages.get(id));
}
const texts = new Map();
const without = [];
for (const p of [...all.values()].sort((a, b) => a.name.localeCompare(b.name))) {
  const dir = path.dirname(p.manifest_path);
  const files = fs.readdirSync(dir).filter((f) => /^(licen[cs]e|copying|notice|copyright|unlicense)/i.test(f) && fs.statSync(path.join(dir, f)).isFile());
  const label = `${p.name} ${p.version} (${p.license ?? 'see text'})`;
  if (!files.length) without.push(`${label} ${p.repository ?? ''}`);
  for (const f of files) {
    const text = fs.readFileSync(path.join(dir, f), 'utf8').replace(/\r/g, '').trim();
    if (!texts.has(text)) texts.set(text, []);
    if (!texts.get(text).includes(label)) texts.get(text).push(label);
  }
}
const line = '='.repeat(78);
let out = 'Licences of the Rust libraries in Tactical Board.\nFonts and other notes: see THIRD-PARTY.md.\n';
for (const [text, who] of texts) out += `\n${line}\n${who.join('\n')}\n${line}\n\n${text}\n`;
out += `\n${line}\nThese packages carry no licence file of their own; their stated licence applies.\n${line}\n\n${without.join('\n')}\n`;
fs.writeFileSync('THIRD-PARTY-LICENSES.txt', out);
const kinds = {};
for (const p of all.values()) kinds[p.license] = (kinds[p.license] ?? 0) + 1;
console.log(all.size, 'packages', kinds);
