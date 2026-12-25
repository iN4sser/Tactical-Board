// Writes the website to dist/site: a landing page and an illustrated guide in every language.
// Lessons and sport names come from the app's own text table, so the two cannot drift apart.
import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const out = path.join(root, 'dist/site');
const SITE = 'https://in4sser.github.io/tactical-board/';
const REPO = 'https://github.com/iN4sser/tactical-board';
const LANGS = [['en', 'English'], ['ar', 'العربية'], ['es', 'Español'], ['pt', 'Português'], ['fr', 'Français'], ['de', 'Deutsch'], ['it', 'Italiano']];
const FILES = {
  windows: ['Windows', 'tactical-board-windows-x64.zip', 'win'],
  macos: ['macOS', 'tactical-board-macos-universal.zip', 'mac'],
  linux: ['Linux', 'tactical-board-linux-x64.tar.gz', 'linux'],
};
const icon = (d) => `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true"><path d="${d}"/></svg>`;
const ICONS = {
  windows: icon('M4 4h16v16H4zM12 4v16M4 12h16'),
  macos: icon('M5 5h14v11H5zM2 20h20'),
  linux: icon('M3 4h18v16H3zM7 9l3 3-3 3M13 15h4'),
};
// The address of a changed file changes too, so that browsers never mix old and new.
const stamp = (f) => createHash('sha256').update(fs.readFileSync(path.join(root, 'site', f))).digest('hex').slice(0, 8);
// Seconds at which each step of the video begins.
const STEPS = [0, 0.6, 3.2, 5.8];

const table = {};
for (const f of ['locales/strings.tsv', 'site/text.tsv'])
  for (const line of fs.readFileSync(path.join(root, f), 'utf8').split(/\r?\n/)) {
    if (!line || line.startsWith('#')) continue;
    const [k, ...v] = line.split('\t');
    if (v.length !== LANGS.length) throw new Error(`${f}: ${k} has ${v.length} languages`);
    table[(f.startsWith('site') ? 'site.' : '') + k] = v;
  }
const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const version = fs.readFileSync(path.join(root, 'Cargo.toml'), 'utf8').match(/^version = "(.*)"/m)[1];
const sports = Object.keys(table).filter((k) => k.startsWith('sport.')).map((k) => k.slice(6));

for (const [i, [code, name]] of LANGS.entries()) {
  const t = (k) => {
    if (!table[k]) throw new Error(`no text for ${k}`);
    return esc(table[k][i]);
  };
  const s = (k) => t('site.' + k);
  const page = (sub, title, body, script = '') => {
    const dir = (code === 'en' ? '' : code + '/') + sub;
    const up = '../'.repeat(dir.split('/').length - 1) || './';
    const url = (c) => SITE + (c === 'en' ? '' : c + '/') + sub;
    const home = up + (code === 'en' ? '' : code + '/');
    const picker = LANGS.map(([c, n]) => `<a href="${up}${c === 'en' ? '' : c + '/'}${sub}" lang="${c}" hreflang="${c}"${c === code ? ' aria-current="true"' : ''}>${n}</a>`).join('');
    const html = `<!doctype html>
<html lang="${code}" dir="${code === 'ar' ? 'rtl' : 'ltr'}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title}</title>
<meta name="description" content="${s('desc')}">
<meta property="og:title" content="${title}">
<meta property="og:description" content="${s('desc')}">
<meta property="og:image" content="${SITE}pictures/en-4.webp">
<meta property="og:url" content="${url(code)}">
<meta name="theme-color" content="#17252b">
<link rel="canonical" href="${url(code)}">
${LANGS.map(([c]) => `<link rel="alternate" hreflang="${c}" href="${url(c)}">`).join('\n')}
<link rel="icon" href="${up}icon.png">
<link rel="stylesheet" href="${up}style.css?${stamp('style.css')}">
</head>
<body>
<header class="bar">
<a class="brand" href="${home}"><img src="${up}icon.png" width="32" height="32" alt="">Tactical Board</a>
<nav><a href="${home}learn/">${s('learn')}</a><a href="${up}demo/?lang=${code}">${s('try')}</a><a href="${REPO}">GitHub</a></nav>
<details class="lang"><summary aria-label="${s('language')}">${name}</summary><div>${picker}</div></details>
</header>
<main>
${body(up, home)}
</main>
<footer><span>Tactical Board ${version}</span><a href="${home}learn/">${s('learn')}</a><a href="${REPO}">${s('source')}</a><a href="${REPO}/blob/main/LICENSE">MIT</a></footer>
${script}
</body>
</html>
`;
    fs.mkdirSync(path.join(out, dir), { recursive: true });
    fs.writeFileSync(path.join(out, dir, 'index.html'), html);
  };
  const file = (k) => `${REPO}/releases/latest/download/${FILES[k][1]}`;
  const lesson = (n) => t(`tut.${n}`);

  page('', `Tactical Board: ${s('h1')}`, (up, home) => `
<section class="hero">
<div class="intro">
<h1>${s('h1')}</h1>
<div><p>${s('lead')}</p>
<p class="get" id="get"><span>${s('download')}</span>${Object.entries(FILES).map(([k, [n]]) => `<a class="button" data-os="${k}" href="${file(k)}">${ICONS[k]}${n}</a>`).join('')}</p>
<p><a class="button quiet" href="${up}demo/?lang=${code}">${s('try')}</a></p></div>
</div>
<div class="film">
<video id="film" src="${up}pictures/move.mp4" poster="${up}pictures/move.webp" width="1920" height="1080" autoplay muted loop playsinline aria-label="${t('sample.move')}"></video>
<ol class="steps">${STEPS.map((at, n) => `<li><button type="button" data-at="${at}"><b>${n + 1}</b><span>${t('sample.c' + n)}</span></button></li>`).join('')}</ol>
</div>
</section>
<section class="sports">
<h2>${s('sports')}</h2><p>${s('sports.p')}</p>
<ul>${sports.map((k) => `<li><a href="${up}demo/?sport=${k}&amp;lang=${code}"><img src="${up}pictures/sp-${k}.webp" width="800" height="450" alt="" loading="lazy">${t('sport.' + k)}</a></li>`).join('')}</ul>
</section>
<section class="features">
${[['f1', 3], ['f2', 4], ['f3', 8], ['f4', 6]].map(([k, p]) => `<article><div><h2>${s(k)}</h2><p>${s(k + '.p')}</p><a href="${home}learn/#l${p}">${lesson(p)}</a></div><img src="${up}pictures/${code}-${p}.webp" width="1360" height="840" alt="${lesson(p)}" loading="lazy"></article>`).join('\n')}
</section>
<section class="own"><h2>${s('f5')}</h2><p>${s('f5.p')}</p></section>
<section class="lessons">
<h2>${s('learn.h')}</h2>
<ol>${[1, 2, 3, 4, 5, 6, 7, 8].map((n) => `<li><a href="${home}learn/#l${n}">${lesson(n)}</a></li>`).join('')}</ol>
</section>
<section class="download" id="download">
<h2>${s('get')}</h2><p>${s('get.p')}</p>
<div>${Object.entries(FILES).map(([k, [n, f, how]]) => `<article data-os="${k}"><h3>${n}</h3><a class="button" href="${file(k)}">${s('download')}</a><p>${s(how)}</p></article>`).join('')}</div>
<p class="why">${s('why')}</p>
</section>`, `<script src="${'../'.repeat(code === 'en' ? 0 : 1)}site.js?${stamp('site.js')}"></script>`);

  page('learn/', `${t('tut.title')}`, (up) => `
<section class="guide">
<div class="top"><h1>${t('tut.title')}</h1><p>${t('tut.intro')}</p><a class="button" href="${up}demo/?lang=${code}">${s('try')}</a></div>
<nav aria-label="${s('learn')}"><ol>${[1, 2, 3, 4, 5, 6, 7, 8].map((n) => `<li><a href="#l${n}">${lesson(n)}</a></li>`).join('')}</ol><a href="#keys">${s('keys')}</a></nav>
<div class="body">
${[1, 2, 3, 4, 5, 6, 7, 8].map((n) => `<article id="l${n}"><h2>${lesson(n)}</h2><img src="${up}pictures/${code}-${n}.webp" width="1360" height="840" alt="${lesson(n)}" loading="lazy"><ol>${table[`tut.${n}.steps`][i].split('\\n').map((x) => `<li>${esc(x)}</li>`).join('')}</ol></article>`).join('\n')}
<article id="keys"><h2>${s('keys')}</h2><dl>KEYS</dl></article>
</div>
</section>`.replace('KEYS', () => keys(t)));
}

function keys(t) {
  const list = [
    ['V', 'tool.select'], ['P', 'tool.home'], ['O', 'tool.away'], ['B', 'tool.ball'], ['I', 'tool.item'], ['L', 'tool.line'], ['C', 'tool.curve'],
    ['F', 'tool.pen'], ['G', 'tool.polygon'], ['R', 'tool.rect'], ['E', 'tool.ellipse'], ['K', 'tool.link'], ['T', 'tool.text'],
    ['Shift', 'help.shift'],
  ];
  return list.filter(([, k]) => table[k]).map(([k, v]) => `<div><dt><kbd>${k}</kbd></dt><dd>${t(v)}</dd></div>`).join('');
}

const copy = (from, to) => fs.cpSync(path.join(root, from), path.join(out, to), { recursive: true });
copy('site/pictures', 'pictures');
copy('site/style.css', 'style.css');
copy('site/site.js', 'site.js');
copy('assets/icon-256.png', 'icon.png');
copy('assets/fonts', 'fonts');
fs.mkdirSync(path.join(out, 'demo'), { recursive: true });
const words = Object.fromEntries(LANGS.map(([c], i) => [c, [table['site.demo.load'][i], table['site.demo.fail'][i]]]));
fs.writeFileSync(path.join(out, 'demo/index.html'), fs.readFileSync(path.join(root, 'site/demo.html'), 'utf8').replace('WORDS', JSON.stringify(words)));
fs.writeFileSync(path.join(out, '.nojekyll'), '');
console.log(`${LANGS.length * 2 + 1} pages in dist/site`);
