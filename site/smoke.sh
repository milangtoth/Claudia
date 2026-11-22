#!/bin/sh
# Checks a deployed copy of the site:
#   ./site/smoke.sh                                   # the live site
#   ./site/smoke.sh https://<branch>.<project>.pages.dev   # a preview deploy
# Exits non-zero and says what failed.
set -u
BASE="${1:-https://claudia.milantoth.dev}"
BASE="${BASE%/}"
fail=0
ok() { printf '  ok    %s\n' "$1"; }
bad() { printf '  FAIL  %s\n' "$1"; fail=1; }

code() { curl -s -o /dev/null -w '%{http_code}' -m 15 "$BASE$1"; }
ctype() { curl -s -o /dev/null -w '%{content_type}' -m 15 "$BASE$1"; }
headers() { curl -sI -m 15 "$BASE$1" | tr -d '\r'; }

echo "Checking $BASE"

[ "$(code /)" = 200 ] && ok "page loads" || bad "page: HTTP $(code /)"
page="$(curl -s -m 15 "$BASE/")"
case "$page" in *"<title>Claudia</title>"*) ok "title" ;; *) bad "title missing" ;; esac
case "$page" in *'rel="canonical" href="https://claudia.milantoth.dev/"'*) ok "canonical link" ;; *) bad "canonical link missing" ;; esac

# Pages answers unknown paths with the page itself, so a 200 alone proves
# nothing: check the type too.
for f in /crab.json /main.js /crab.js /style.css /favicon.svg /og.png; do
  c="$(code "$f")"; t="$(ctype "$f")"
  case "$c|$t" in
    200\|text/html*) bad "$f is missing (got the page instead)" ;;
    200\|*) ok "$f" ;;
    *) bad "$f: HTTP $c" ;;
  esac
done
curl -s -m 15 "$BASE/crab.json" | grep -q '"usage_exhausted"' && ok "crab.json is current" || bad "crab.json has no usage_exhausted animation"

h="$(headers /)"
for want in "content-security-policy: default-src 'self'" "x-content-type-options: nosniff" "x-frame-options: deny"; do
  printf '%s\n' "$h" | grep -qi "^$want" && ok "header ${want%%:*}" || bad "header ${want%%:*} missing"
done
printf '%s\n' "$h" | grep -qi '^cache-control: .*max-age=0' && ok "HTML not cached for long" || bad "HTML cache-control"

# Only the built site is published.
for f in /README.md /build.sh /smoke.sh /_site/index.html; do
  # A 404 is fine, and so is the page itself (Pages may answer unknown
  # paths with index.html); the file's own contents are not.
  body="$(curl -s -m 15 "$BASE$f" | head -c 100)"
  case "$(code "$f")|$body" in
    200\|"<!doctype html>"*|404*) ok "$f not published" ;;
    *) bad "$f is published" ;;
  esac
done

[ "$fail" = 0 ] && echo "All good." || echo "Some checks failed."
exit "$fail"
