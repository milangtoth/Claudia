#!/bin/sh
# Prepares site/ for deployment: copies the crab sprite sheet in from
# assets/ so the site always shows the same crab the app ships.
set -eu
cd "$(dirname "$0")"
cp ../assets/crab/crab.json crab.json
echo "✓ site ready: $(pwd)"
