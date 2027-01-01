# Prépare la compilation dans Git Bash : source env.sh
export PATH="$HOME/.cargo/bin:$PATH"
for d in "$(cygpath "$LOCALAPPDATA")"/Microsoft/WinGet/Packages/BrechtSanders.WinLibs.POSIX.MSVCRT_*/mingw64/bin; do
  [ -d "$d" ] && export PATH="$d:$PATH"
done
# L'exe ne doit pas contenir le nom d'utilisateur de la personne qui compile.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$(cygpath -w "$HOME/.cargo")=cargo"
