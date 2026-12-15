#!/usr/bin/env bash
# Build release artifacts into dist/ with a SHA256SUMS manifest.
#
# Host build only — cross targets are built per machine (Linux targets on a
# Linux box, the two Mach-O targets on a Mac), then the SHA256SUMS is made over
# whatever ended up in dist/.
#
#   Usage:  scripts/dist.sh [version]   (default: git describe)
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${1:-$(git describe --tags --always --dirty 2>/dev/null || echo dev)}"
OUT="dist"
mkdir -p "$OUT"
echo "building ecw336 $VERSION -> $OUT/"

cargo build --release --quiet
HOST="$(rustc -vV | sed -n 's/host: //p')"
cp "target/release/ecw336" "$OUT/ecw336-${HOST}"
echo "  ecw336  $HOST"

# Any extra targets installed with `rustup target add` are built too.
for t in "$@"; do
  case "$t" in
    *-*-*) ;;            # looks like a target triple
    *) continue ;;
  esac
  [ "$t" = "$HOST" ] && continue
  cargo build --release --quiet --target "$t"
  cp "target/$t/release/ecw336" "$OUT/ecw336-$t"
  echo "  ecw336  $t"
done

( cd "$OUT" && shasum -a 256 ecw336-* > SHA256SUMS ) 2>/dev/null || \
  ( cd "$OUT" && sha256sum ecw336-* > SHA256SUMS )
echo "wrote $OUT/SHA256SUMS"
ls -1 "$OUT"
