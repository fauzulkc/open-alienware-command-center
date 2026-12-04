# The public site

`page.dc.html` is the page as designed (a template and its `Component`); `build.mjs` turns it into
`index.html`, a static page that GitHub Pages serves (the `Site` workflow builds and publishes it on every
push to `main` that touches `site/`).

```
node site/build.mjs        # writes site/index.html, site/app.js and site/live/ (not committed)
```

Then serve `site/` with any static server to preview it. `dc-lite.js` renders the template with React
(`vendor/`: React 18.3.1's UMD files, byte-identical to the npm release). Screenshots are in `shots/`:
each `<name>.jpg` (2400x1500) is the source, and the page loads `<name>-{800,1400,2400}.webp`. After
changing a screenshot, remake its WebP files:

```
python -c "from PIL import Image; import sys; im=Image.open(sys.argv[1]).convert('RGB'); n=sys.argv[1][:-4]; [(im if w==2400 else im.resize((w,w*im.height//im.width),Image.LANCZOS)).save(f'{n}-{w}.webp',quality=80,method=6) for w in (800,1400,2400)]" site/shots/<name>.jpg
```

The tour shows the real app: `build.mjs` builds `app/ui` on its demo data into `live/` (it needs `npm ci` in
`app/` first; without it the tour keeps the screenshots). On a screen with a mouse the tour loads it as it comes
near, scaled from the app's 1200 x 750, and the tour's tabs and the app's own tabs follow each other through
`postMessage` (same origin only; the app side is in `app/ui/src/App.tsx`). Phones keep the screenshots.
