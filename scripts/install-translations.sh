#!/bin/sh
# SPDX-License-Identifier: BSD-3-Clause
# GNU gettext catalogs keep the original Cutefish toolkit domain.
set -eu
src=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
: "${PREFIX:=/usr}" "${DESTDIR:=}"
for po in "$src"/po/*.po; do
    lang=${po##*/}; lang=${lang%.po}
    dir="$DESTDIR$PREFIX/share/locale/$lang/LC_MESSAGES"
    install -d -- "$dir"
    # Compile first so an invalid PO does not truncate an installed catalog.
    tmp=$(mktemp "$dir/.lawn-catalog.XXXXXX")
    trap 'rm -f -- "$tmp"' EXIT HUP INT TERM
    msgfmt --check --output-file="$tmp" -- "$po"
    chmod 0644 "$tmp"
    mv -f -- "$tmp" "$dir/cutefish-toolkit.mo"
    trap - EXIT HUP INT TERM
done
