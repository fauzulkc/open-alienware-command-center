# The public site

`page.dc.html` is the page as designed (a template and its `Component`); `build.mjs` turns it into
`index.html`, a static page that GitHub Pages serves (the `Site` workflow builds and publishes it on every
push to `main` that touches `site/`).

```
node site/build.mjs        # writes site/index.html (not committed)
```

Then serve `site/` with any static server to preview it. `dc-lite.js` renders the template with React;
screenshots are in `shots/`.
