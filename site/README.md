# Claudia website

A static site (plain HTML, CSS and JS, no framework) that draws the crab live
from `assets/crab/crab.json`, the same sprite sheet the app ships.

`build.sh` copies `crab.json` into `site/` so the site always matches the app.
The copy is git-ignored, so run the build before you preview or deploy.

## Preview locally

```bash
./site/build.sh
```

```bash
python3 -m http.server 8787 --directory site
```

Then open http://localhost:8787.

## Deploy to Cloudflare Pages

### Option A: connect the Git repo (deploys on every push)

In the Cloudflare dashboard, go to **Workers & Pages → Create → Pages →
Connect to Git**, pick this repository, and use:

| Setting | Value |
|---|---|
| Framework preset | None |
| Build command | `sh site/build.sh` |
| Build output directory | `site` |
| Root directory | *(leave empty)* |

### Option B: upload from your machine with Wrangler

```bash
./site/build.sh
```

```bash
npx wrangler pages deploy site --project-name claudia
```

The first run asks you to log in and creates the project.

## Files

```
index.html   the page
style.css    styles (light and dark)
main.js      the hero demo, mood gallery and copy buttons
crab.js      sprite sheet loader and player (a port of CrabSprite.swift)
favicon.svg  the idle crab
_headers     Cloudflare Pages security and cache headers
build.sh     copies crab.json in from assets/
```

`build.sh` and `README.md` also get uploaded but aren't linked from anywhere.
