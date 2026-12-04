// Builds the public site (site/index.html) from the page's design source (site/page.dc.html).
//   node site/build.mjs
// page.dc.html is copied unchanged from the design canvas; this turns it into a plain static page that runs
// on GitHub Pages: React from cdnjs, site/dc-lite.js for the template, the screenshots from site/shots/.
import { readFileSync, writeFileSync } from 'node:fs';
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

template = template.replace(/\/_blob\/([0-9a-f]{32})/g, (all, id) => {
  if (!SHOTS[id]) throw new Error('unknown screenshot ' + id);
  return 'shots/' + SHOTS[id] + '.jpg';
});
if (template.includes('</template>')) throw new Error('the template must not contain </template>');

// Default props from the design's prop editor (the accent colour).
const props = {};
for (const [k, v] of Object.entries(JSON.parse(propsJson))) if (!k.startsWith('$') && 'default' in v) props[k] = v.default;

const SITE = 'https://fauzulkc.github.io/open-alienware-command-center/';
const description = 'An open-source replacement for Alienware Command Center: fans, modes, per-key lighting and readings in one small Rust app, on Windows and Linux.';

const html = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Alien Cockpit OSS</title>
<meta name="description" content="${description}">
<meta name="theme-color" content="#1a1a18">
<link rel="canonical" href="${SITE}">
<meta property="og:type" content="website">
<meta property="og:title" content="Alien Cockpit OSS">
<meta property="og:description" content="${description}">
<meta property="og:url" content="${SITE}">
<meta property="og:image" content="${SITE}shots/cockpit.jpg">
<meta name="twitter:card" content="summary_large_image">
${helmet.trim()}
<script src="https://cdnjs.cloudflare.com/ajax/libs/react/18.3.1/umd/react.production.min.js" crossorigin="anonymous"></script>
<script src="https://cdnjs.cloudflare.com/ajax/libs/react-dom/18.3.1/umd/react-dom.production.min.js" crossorigin="anonymous"></script>
<script src="dc-lite.js"></script>
</head>
<body>
<div id="app"></div>
<template id="dc-template">${template}</template>
<noscript><p style="color:#eee;font-family:sans-serif;padding:24px">Alien Cockpit OSS: the page's live demos need JavaScript. The project is at <a href="https://github.com/fauzulkc/open-alienware-command-center">github.com/fauzulkc/open-alienware-command-center</a>.</p></noscript>
<script>
${script.trim()}
DCLite.mount(Component, ${JSON.stringify(props)});
</script>
</body>
</html>
`;
writeFileSync(join(here, 'index.html'), html);
console.log('site/index.html: ' + html.length + ' bytes');
