# Sets up the build in Git Bash: source env.sh
export PATH="$HOME/.cargo/bin:$PATH"
for d in "$(cygpath "$LOCALAPPDATA")"/Microsoft/WinGet/Packages/BrechtSanders.WinLibs.POSIX.MSVCRT_*/mingw64/bin; do
  [ -d "$d" ] && export PATH="$d:$PATH"
done
# The exe must not contain the user name of whoever builds it.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$(cygpath -w "$HOME/.cargo")=cargo"
