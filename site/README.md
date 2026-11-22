# Claudia website

A static site (plain HTML, CSS and JS, no framework) that draws the crab live
from `assets/crab/crab.json`, the same sprite sheet the app ships.

`build.sh` assembles the deployable site in `site/_site/`: the public files plus
a copy of `crab.json`, so the site always matches the app. `_site/` is
git-ignored, so run the build before you preview or deploy.

## Preview locally

```bash
./site/build.sh
```

```bash
python3 -m http.server 8787 --directory site/_site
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
| Build output directory | `site/_site` |
| Root directory | *(leave empty)* |

### Option B: upload from your machine with Wrangler

```bash
./site/build.sh
```

```bash
npx wrangler pages deploy site/_site --project-name claudia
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
build.sh     assembles _site/ (public files + crab.json from assets/)
```

Only `_site/` is published, so this README and `build.sh` stay private.
Also set **Build watch paths** to `site/*` and `assets/crab/*` so app-only commits don't redeploy the site.
