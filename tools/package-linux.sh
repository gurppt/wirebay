#!/bin/sh
set -eu

target=${1:?Indiquer x86_64-unknown-linux-gnu ou i686-unknown-linux-musl}
case "$target" in
    x86_64-unknown-linux-gnu | i686-unknown-linux-musl) ;;
    *) printf '%s\n' "Architecture Linux non prévue : $target" >&2; exit 2 ;;
esac
out=${2:?Indiquer le dossier de sortie}
mkdir -p "$out"
cargo build --release --locked --target "$target"
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml)
archive="wirebay-$version-$target.tar.gz"
tar -C "${CARGO_TARGET_DIR:-target}/$target/release" -czf "$out/$archive" wirebay
(
    cd "$out"
    sha256sum "$archive" > "$archive.sha256"
)
printf '%s\n' "$out/$archive"
