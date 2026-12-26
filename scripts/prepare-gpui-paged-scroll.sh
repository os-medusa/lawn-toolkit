#!/usr/bin/env bash
# Prepare the small version-pinned GPUI Fast Wayland scroll compatibility
# patch, outside the Cargo cache. The consumer chooses its own patch path.
set -euo pipefail
root=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
version=0.1.24
crate=gpui-fast-linux
checksum=6cc51a31e5e6ced7a24010af692016d99c3748c5aaa00873e6f9179dd94e24ec
patchfile="$root/patches/$crate-$version-wayland-scroll.patch"
if (( $# > 1 )); then
  echo "Usage: $0 [destination-directory]" >&2
  exit 2
fi
dest="${1:-$root/deps/$crate}"
name=$(basename -- "$dest")
if [[ "$name" == "." || "$name" == ".." || "$name" == "/" ]]; then
  echo "Refusing invalid destination" >&2
  exit 2
fi
mkdir -p -- "$(dirname -- "$dest")"
parent=$(cd -- "$(dirname -- "$dest")" && pwd -P)
dest="$parent/$name"
tmp=$(mktemp -d "$parent/.gpui-scroll.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
archive="$tmp/$crate-$version.crate"
if [[ -n "${GPUI_FAST_LINUX_ARCHIVE:-}" ]]; then
  cp -- "$GPUI_FAST_LINUX_ARCHIVE" "$archive"
else
  shopt -s nullglob
  for cached in "${CARGO_HOME:-$HOME/.cargo}"/registry/cache/*/"$crate-$version.crate"; do
    if [[ "$(sha256sum -- "$cached" | cut -d ' ' -f1)" == "$checksum" ]]; then
      cp -- "$cached" "$archive"
      break
    fi
  done
  shopt -u nullglob
  if [[ ! -e "$archive" ]]; then
    curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
      "https://static.crates.io/crates/$crate/$crate-$version.crate" -o "$archive"
  fi
fi
printf '%s  %s\n' "$checksum" "$archive" | sha256sum --check --status || {
  echo "Refusing GPUI Fast archive with unexpected SHA-256" >&2
  exit 1
}
mkdir "$tmp/source"
# The byte-exact archive was authenticated above; extract only its crate.
tar -xzf "$archive" --strip-components=1 --no-same-owner --no-same-permissions -C "$tmp/source"
patch --batch --forward --fuzz=0 -p1 -d "$tmp/source" < "$patchfile"
if [[ -L "$dest" ]]; then
  echo "Refusing symlink at $dest" >&2
  exit 1
elif [[ -e "$dest" ]]; then
  # Never replace a consumer's different GPUI patch or edit its cache.
  diff -qr -- "$tmp/source" "$dest" || {
    echo "Refusing unrelated changes to $dest; choose a fresh destination" >&2
    exit 1
  }
else
  mv -T -- "$tmp/source" "$dest"
fi
printf 'Prepared GPUI Fast %s Wayland scroll compatibility source: %s\n' "$version" "$dest"
