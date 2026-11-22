#!/bin/sh
# Run the ClaudiaPet Swift tests. With full Xcode this is just `swift test`;
# with only the Command Line Tools, Swift Testing lives outside the default
# search paths, so point the compiler and linker at it.
set -e
cd "$(dirname "$0")/ClaudiaPet"
DEV="$(xcode-select -p)"
case "$DEV" in
  */CommandLineTools)
    F="$DEV/Library/Developer/Frameworks"
    L="$DEV/Library/Developer/usr/lib"
    exec swift test -Xswiftc -F -Xswiftc "$F" -Xlinker -F -Xlinker "$F" \
      -Xlinker -rpath -Xlinker "$F" -Xlinker -rpath -Xlinker "$L" "$@"
    ;;
  *) exec swift test "$@" ;;
esac
