# Contributing

Issues and pull requests are welcome. Please write them in English.

Cliclac is deliberately simple: no editor, annotations, or uploads. Before working on a new feature, open an issue to discuss it.

When reporting a problem, include your Windows version, the number of monitors and their scaling, the selected format, and the application you pasted into. Check attached screenshots for personal information.

## Building

```sh
winget install Rustlang.Rustup
winget install BrechtSanders.WinLibs.POSIX.MSVCRT
rustup default stable-x86_64-pc-windows-gnu
```

Then, in a new Git Bash terminal:

```sh
source env.sh
cargo build --release    # target/release/cliclac.exe
```

## Before opening a pull request

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

- Clipboard changes: run `cargo build --release --example pilot`, then `tests/ppt_paste.ps1 -Out <folder>`. The script opens PowerPoint and replaces the clipboard contents.
- Dependency changes: run `scripts/third-party.sh` to update the licenses.

## Code layout

| File | Purpose |
|---|---|
| `src/main.rs` | single instance, messages, commands |
| `src/tray.rs` | icon, menu, notifications |
| `src/overlay.rs` | region selection |
| `src/capture.rs` | screen reading |
| `src/encode.rs` | JPG, PNG, WebP |
| `src/clipboard.rs` | putting images on the clipboard |
| `src/settings.rs`, `assets/cliclac.rc` | settings window |
| `src/config.rs`, `src/naming.rs`, `src/startup.rs` | settings file, file names, startup |

## Releasing

Update the version in `Cargo.toml`, `assets/cliclac.rc`, `assets/cliclac.manifest`, and `CHANGELOG.md`, then push a tag such as `v1.2.3`. GitHub builds the app and prepares a draft release to review before publishing.
