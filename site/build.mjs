// Builds the public site (site/index.html) from the page's design source (site/page.dc.html).
//   node site/build.mjs
// page.dc.html is copied unchanged from the design canvas; this turns it into a plain static page that runs
// on GitHub Pages: React 18.3.1 from site/vendor/ (the npm release's UMD files), site/dc-lite.js for the
// template, the screenshots from site/shots/ as WebP at three widths. Writes index.html, app.js and live/ (the
// real app UI on demo data, shown in the tour).
//
// Fast by design: every script is deferred and served from the same host, the fonts don't block the first
// paint, the hero screenshot is preloaded, every image has its size (no layout shift), and all the tour's
// screenshots load up front so switching tabs shows the next one at once.
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const src = readFileSync(join(here, 'page.dc.html'), 'utf8');

// The design canvas stores screenshots as uploaded assets; these are the same images in site/shots/.
const SHOTS = {
  '8cb220441789eab3421b5eeb96cd91f9': 'cockpit', '76f398609be89d6aa45af119f034f5bb': 'cockpit-power',
  '80958e4b2c1dc5f1f78e72c043c5a831': 'thermals', '857a0352076320c683e0e2c82b68d823': 'thermals-curves',
  '4ac158d27471d94a5890c3cb924595d5': 'power', '83c653191532f7473e58bda075b09988': 'lighting',
  '4489cd2478a318e0d002c6759d99b7b2': 'lighting-daynight', '8d6c285d65cfecea8d3b32ac43c466c9': 'timeline',
  'd2d31ca2af1b952490e8440a6e837782': 'health', 'bf8b30ccfb42b2591aa6c0157d37fc21': 'settings-log',
  '01329630d0e6ba5018088e058e99b12e': 'palette',
};

const pick = (re, what) => { const m = src.match(re); if (!m) throw new Error('page.dc.html: no ' + what); return m[1]; };
const helmet = pick(/<helmet>([\s\S]*?)<\/helmet>/, '<helmet>');
let template = pick(/<\/helmet>([\s\S]*?)<script type="text\/x-dc"/, 'template');
const script = pick(/<script type="text\/x-dc"[^>]*>([\s\S]*?)<\/script>/, 'component script');
const propsJson = pick(/data-props='([^']*)'/, 'data-props');

// Screenshots: shots/<name>-{800,1400,2400}.webp, made from shots/<name>.jpg (2400x1500).
const WIDTHS = [800, 1400, 2400];
const srcset = (name) => WIDTHS.map((w) => `shots/${name}-${w}.webp ${w}w`).join(', ');
const SIZES = {
  hero: '(max-width: 1272px) calc(100vw - 32px), 1240px',
  tour: '(max-width: 1000px) calc(100vw - 32px), 940px',
  other: '(max-width: 1000px) calc(100vw - 32px), 940px',
};
let hero = null;
template = template.replace(/<img src="\/_blob\/([0-9a-f]{32})"([^>]*)>/g, (all, id, rest) => {
  const name = SHOTS[id];
  if (!name) throw new Error('unknown screenshot ' + id);
  // The first screenshot is the hero: fetched first. The tour's stacked screenshots load straight after,
  // at low priority, so every tab is ready; the rest wait until they're near the screen.
  const kind = !hero ? 'hero' : rest.includes('grid-area: 1 / 1') ? 'tour' : 'other';
  if (kind === 'hero') hero = name;
  const load = kind === 'hero' ? 'fetchpriority="high"' : kind === 'tour' ? 'fetchpriority="low"' : 'loading="lazy"';
  return `<img src="shots/${name}-1400.webp" srcset="${srcset(name)}" sizes="${SIZES[kind]}" width="2400" height="1500" decoding="async" ${load}${rest}>`;
});
if (/\/_blob\//.test(template)) throw new Error('a screenshot was left unmapped');
if (template.includes('</template>')) throw new Error('the template must not contain </template>');

// Default props from the design's prop editor (the accent colour).
const props = {};
for (const [k, v] of Object.entries(JSON.parse(propsJson))) if (!k.startsWith('$') && 'default' in v) props[k] = v.default;

// The tour's live app: the real UI (app/ui) on its demo data, built into site/live/. Needs app/node_modules
// (`npm ci` in app/); without it the tour keeps its screenshots.
let live = false;
if (existsSync(join(here, '..', 'app', 'node_modules', 'vite'))) {
  execFileSync(process.execPath, ['node_modules/vite/bin/vite.js', 'build', '--base', './', '--outDir', '../../site/live', '--emptyOutDir', '--logLevel', 'warn'],
    { cwd: join(here, '..', 'app'), stdio: 'inherit' });
  live = true;
} else {
  console.warn('app/node_modules is missing: the tour shows screenshots only (run npm ci in app/ for the live app)');
}

const SITE = 'https://fauzulkc.github.io/open-alienware-command-center/';
const description = 'An open-source replacement for Alienware Command Center: fans, modes, per-key lighting and readings in one small Rust app, on Windows and Linux.';

// The fonts' stylesheet loads without blocking the first paint (display=swap shows the fallback meanwhile).
const head = helmet.trim().replace(/<link rel="stylesheet" href="(https:\/\/fonts\.googleapis\.com\/[^"]+)">/,
  (all, href) => `<link rel="stylesheet" href="${href}" media="print" onload="this.media='all'">`);
if (head === helmet.trim()) throw new Error('page.dc.html: the fonts link changed; update build.mjs');

const html = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Alien Cockpit OSS</title>
<meta name="description" content="${description}">
<meta name="theme-color" content="#1a1a18">
${live ? '<meta name="aco-live" content="live/">' : ''}
<link rel="canonical" href="${SITE}">
<meta property="og:type" content="website">
<meta property="og:title" content="Alien Cockpit OSS">
<meta property="og:description" content="${description}">
<meta property="og:url" content="${SITE}">
<meta property="og:image" content="${SITE}shots/cockpit.jpg">
<meta name="twitter:card" content="summary_large_image">
<link rel="preload" as="image" imagesrcset="${srcset(hero)}" imagesizes="${SIZES.hero}" fetchpriority="high">
<script defer src="vendor/react.production.min.js"></script>
<script defer src="vendor/react-dom.production.min.js"></script>
<script defer src="dc-lite.js"></script>
<script defer src="app.js"></script>
${head}
</head>
<body>
<div id="app"></div>
<template id="dc-template">${template}</template>
<noscript><p style="color:#eee;font-family:sans-serif;padding:24px">Alien Cockpit OSS: the page's live demos need JavaScript. The project is at <a href="https://github.com/fauzulkc/open-alienware-command-center">github.com/fauzulkc/open-alienware-command-center</a>.</p></noscript>
</body>
</html>
`;
const app = `// Built by site/build.mjs from page.dc.html: the page's Component, then the mount.
${script.trim()}
DCLite.mount(Component, ${JSON.stringify(props)});
`;
writeFileSync(join(here, 'index.html'), html);
writeFileSync(join(here, 'app.js'), app);
console.log('site/index.html: ' + html.length + ' bytes, site/app.js: ' + app.length + ' bytes');
