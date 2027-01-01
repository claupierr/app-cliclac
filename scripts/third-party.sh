#!/usr/bin/env bash
# Régénère THIRD-PARTY-LICENSES.txt : tout ce qui est lié dans cliclac.exe.
set -euo pipefail
cd "$(dirname "$0")/.."
source ./env.sh
out=THIRD-PARTY-LICENSES.txt
reg=$(echo "$HOME"/.cargo/registry/src/*/)
doc="$(cygpath "$(rustc --print sysroot)")/share/doc"
title() { printf '\n%s\n%s\n%s\n\n' "$(printf '=%.0s' {1..78})" "$1" "$(printf '=%.0s' {1..78})"; }
{
  echo "Composants tiers inclus dans cliclac.exe"
  echo
  echo "This software is based in part on the work of the Independent JPEG Group."
  echo "Quand plusieurs licences sont au choix, la licence MIT est retenue."
  cargo tree -e normal,no-proc-macro --target x86_64-pc-windows-gnu --prefix none --format '{p}|{l}|{r}' |
    sed 's/ (\*)$//' | grep -v '^cliclac ' | sort -u | while IFS='|' read -r pkg lic repo; do
      title "$pkg - $lic${repo:+ - $repo}"
      d="$reg$(echo "$pkg" | sed 's/ v/-/; s/ .*//')"
      found=
      for f in "$d"/LICENSE "$d"/LICENSE-MIT "$d"/license-mit "$d"/LICENSE.md "$d"/LICENSE-UNICODE; do
        if [ -f "$f" ]; then cat "$f"; found=1; break; fi
      done
      [ -n "$found" ] || echo "(Aucun texte de licence fourni dans le paquet ; licence déclarée : $lic.)"
    done
  title "libwebp - BSD-3-Clause - https://chromium.googlesource.com/webm/libwebp"
  cat "$reg"libwebp-sys-*/vendor/COPYING
  echo; cat "$reg"libwebp-sys-*/vendor/PATENTS
  title "Bibliothèque standard Rust - MIT OR Apache-2.0 - https://github.com/rust-lang/rust"
  cat "$doc"/rust/licenses/MIT.txt
  title "GCC runtime (libgcc) - GPL-3.0 avec GCC Runtime Library Exception"
  cat "$doc"/COPYING.RUNTIME
  title "mingw-w64 runtime - ZPL-2.1 et domaine public - https://www.mingw-w64.org"
  echo "Voir https://sourceforge.net/p/mingw-w64/mingw-w64/ci/master/tree/COPYING.MinGW-w64-runtime/COPYING.MinGW-w64-runtime.txt"
  title "Icône photo_camera, Material Icons (Google) - Apache-2.0"
  echo "https://github.com/google/material-design-icons - https://www.apache.org/licenses/LICENSE-2.0"
} | tr -d '\r' > "$out.tmp"
mv "$out.tmp" "$out"
