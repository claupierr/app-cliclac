# Contribuer

Signalements et propositions bienvenus, en français ou en anglais.

Cliclac reste volontairement simple : pas d'éditeur, d'annotations ni d'envoi en ligne. Avant une nouvelle fonction, ouvrir un ticket pour en discuter.

Pour un problème, indiquer la version de Windows, le nombre d'écrans et leur échelle, le format choisi et l'application où l'image est collée. Attention aux informations personnelles visibles sur les captures jointes.

## Compiler

```sh
winget install Rustlang.Rustup
winget install BrechtSanders.WinLibs.POSIX.MSVCRT
rustup default stable-x86_64-pc-windows-gnu
```

Puis, dans un nouveau terminal Git Bash :

```sh
source env.sh
cargo build --release    # target/release/cliclac.exe
```

## Avant de proposer une modification

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

- Presse-papiers modifié : compiler `cargo build --release --example pilot`, puis lancer `tests/ppt_paste.ps1 -Out <dossier>`. Le script ouvre PowerPoint et remplace le contenu du presse-papiers.
- Dépendance modifiée : lancer `scripts/third-party.sh` pour mettre à jour les licences.

## Organisation du code

| Fichier | Rôle |
|---|---|
| `src/main.rs` | instance unique, messages, commandes |
| `src/tray.rs` | icône, menu, notifications |
| `src/overlay.rs` | sélection de la zone |
| `src/capture.rs` | lecture de l'écran |
| `src/encode.rs` | JPG, PNG, WebP |
| `src/clipboard.rs` | dépôt dans le presse-papiers |
| `src/settings.rs`, `assets/cliclac.rc` | fenêtre des paramètres |
| `src/config.rs`, `src/naming.rs`, `src/startup.rs` | réglages, noms de fichiers, démarrage |

## Publier une version

Mettre à jour le numéro dans `Cargo.toml`, `assets/cliclac.rc`, `assets/cliclac.manifest` et `CHANGELOG.md`, puis pousser une étiquette `v1.2.3`. GitHub compile et prépare un brouillon de version, à relire avant publication.
