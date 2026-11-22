#!/bin/sh
# Assembles the deployable site in site/_site/: the public files plus the
# crab sprite sheet from assets/, so the site always shows the same crab the
# app ships. Docs and this script stay out of the published output.
set -eu
cd "$(dirname "$0")"
rm -rf _site
mkdir _site
cp index.html style.css main.js crab.js favicon.svg og.png _headers _site/
cp ../assets/crab/crab.json _site/crab.json
echo "✓ site ready: $(pwd)/_site"
