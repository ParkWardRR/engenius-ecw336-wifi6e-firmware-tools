#!/usr/bin/env bash
# Build release artifacts into dist/ with a SHA256SUMS manifest.
#
# Host build, plus the static Raspberry Pi targets, which need no cross
# toolchain: this crate has no C dependencies, so rustup's self-contained musl
# targets link with the bundled `rust-lld`. The two Mach-O targets must be built
# on a Mac; the SHA256SUMS is made over whatever ended up in dist/.
#
#   Usage:  scripts/dist.sh [version] [extra-target-triple ...]
#           scripts/dist.sh 0.3.0 --no-pi      (host only)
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

# Raspberry Pi OS, out of the box: 64-bit (every Pi 3/4/5 image), 32-bit armv7
# (Pi 2-5 32-bit images) and 32-bit armv6 (Pi 1 / Zero / Zero W). Static musl, so
# the same file runs on bullseye, bookworm and trixie alike.
PI_TARGETS=(
  aarch64-unknown-linux-musl
  armv7-unknown-linux-musleabihf
  arm-unknown-linux-musleabihf
)
if [[ " $* " != *" --no-pi "* ]] && command -v rustup >/dev/null; then
  for t in "${PI_TARGETS[@]}"; do
    [ "$t" = "$HOST" ] && continue
    rustup target add "$t" >/dev/null 2>&1 || { echo "  skip    $t (rustup target add failed)"; continue; }
    RUSTFLAGS="-Clinker=rust-lld" cargo build --release --quiet --target "$t"
    cp "target/$t/release/ecw336" "$OUT/ecw336-$t"
    echo "  ecw336  $t (static)"
  done
fi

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
