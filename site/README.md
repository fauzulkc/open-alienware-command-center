# The public site

`page.dc.html` is the page as designed (a template and its `Component`); `build.mjs` turns it into
`index.html`, a static page that GitHub Pages serves (the `Site` workflow builds and publishes it on every
push to `main` that touches `site/`).

```
node site/build.mjs        # writes site/index.html and site/app.js (not committed)
```

Then serve `site/` with any static server to preview it. `dc-lite.js` renders the template with React
(`vendor/`: React 18.3.1's UMD files, byte-identical to the npm release). Screenshots are in `shots/`:
each `<name>.jpg` (2400x1500) is the source, and the page loads `<name>-{800,1400,2400}.webp`. After
changing a screenshot, remake its WebP files:

```
python -c "from PIL import Image; import sys; im=Image.open(sys.argv[1]).convert('RGB'); n=sys.argv[1][:-4]; [(im if w==2400 else im.resize((w,w*im.height//im.width),Image.LANCZOS)).save(f'{n}-{w}.webp',quality=80,method=6) for w in (800,1400,2400)]" site/shots/<name>.jpg
```
