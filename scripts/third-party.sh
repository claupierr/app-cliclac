#!/usr/bin/env bash
# Regenerates THIRD-PARTY-LICENSES.txt: everything linked into cliclac.exe.
set -euo pipefail
cd "$(dirname "$0")/.."
source ./env.sh
out=THIRD-PARTY-LICENSES.txt
reg=$(echo "$HOME"/.cargo/registry/src/*/)
doc="$(cygpath "$(rustc --print sysroot)")/share/doc"
title() { printf '\n%s\n%s\n%s\n\n' "$(printf '=%.0s' {1..78})" "$1" "$(printf '=%.0s' {1..78})"; }
{
  echo "Third-party components included in cliclac.exe"
  echo
  echo "This software is based in part on the work of the Independent JPEG Group."
  echo "Where several licenses are offered, the MIT license is used."
  cargo tree -e normal,no-proc-macro --target x86_64-pc-windows-gnu --prefix none --format '{p}|{l}|{r}' |
    sed 's/ (\*)$//' | grep -v '^cliclac ' | sort -u | while IFS='|' read -r pkg lic repo; do
      title "$pkg - $lic${repo:+ - $repo}"
      d="$reg$(echo "$pkg" | sed 's/ v/-/; s/ .*//')"
      found=
      for f in "$d"/LICENSE "$d"/LICENSE-MIT "$d"/license-mit "$d"/LICENSE.md "$d"/LICENSE-UNICODE; do
        if [ -f "$f" ]; then cat "$f"; found=1; break; fi
      done
      [ -n "$found" ] || echo "(The package includes no license text; declared license: $lic.)"
    done
  title "libwebp - BSD-3-Clause - https://chromium.googlesource.com/webm/libwebp"
  cat "$reg"libwebp-sys-*/vendor/COPYING
  echo; cat "$reg"libwebp-sys-*/vendor/PATENTS
  title "Rust standard library - MIT OR Apache-2.0 - https://github.com/rust-lang/rust"
  cat "$doc"/rust/licenses/MIT.txt
  title "GCC runtime (libgcc) - GPL-3.0 with GCC Runtime Library Exception"
  cat "$doc"/COPYING.RUNTIME
  title "mingw-w64 runtime - ZPL-2.1 and public domain - https://www.mingw-w64.org"
  echo "See https://sourceforge.net/p/mingw-w64/mingw-w64/ci/master/tree/COPYING.MinGW-w64-runtime/COPYING.MinGW-w64-runtime.txt"
  title "photo_camera icon, Material Icons (Google) - Apache-2.0"
  echo "https://github.com/google/material-design-icons - https://www.apache.org/licenses/LICENSE-2.0"
} | tr -d '\r' > "$out.tmp"
mv "$out.tmp" "$out"
