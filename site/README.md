# Claudia website

Live at **https://claudia.milantoth.dev/**, served by Cloudflare Pages from
this repository.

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

Then open http://localhost:8787. (The security headers in `_headers` only
apply on Cloudflare.)

## Deployment (Cloudflare Pages, connected to Git)

Every push to `main` that touches the site deploys it. The Pages project
settings (**Workers & Pages → the project → Settings → Build**):

| Setting | Value |
|---|---|
| Framework preset | None |
| Build command | `sh site/build.sh` |
| Build output directory | `site/_site` |
| Root directory | *(empty)* |
| Build watch paths (include) | `site/*`, `assets/crab/*` |

**The output directory must be `site/_site`**, not `site`. With `site`, Pages
publishes this README, `build.sh` and a stray `_site/` folder alongside the
page. `smoke.sh` checks for exactly that.

The custom domain `claudia.milantoth.dev` is attached under **Custom
domains** in the same project. There is no `www.` name. The canonical URL in
`index.html` and `og:url` point at the custom domain.

## Check a deploy

```bash
./site/smoke.sh                                  # the live site
./site/smoke.sh https://<preview>.pages.dev      # a preview deploy
```

It checks that the page and every asset load with the right type (Pages
answers unknown paths with the page itself, so a 200 alone proves nothing),
that `crab.json` is current, the security and cache headers, and that
nothing but the built site is published.

## Files

```
index.html   the page
style.css    styles (light and dark)
main.js      the hero demo, mood gallery and copy buttons
crab.js      sprite sheet loader and player (a port of CrabSprite.swift)
favicon.svg  the idle crab
og.png       social preview, from tools/make_social_preview.swift
_headers     Cloudflare Pages security and cache headers
build.sh     assembles _site/ (public files + crab.json from assets/)
smoke.sh     checks a deployed copy
```

After changing the art, re-run
`swift tools/make_social_preview.swift assets/crab/crab.json site/og.png`.
