# Cliclac

[Français](README.md)

A lightweight region screenshot tool for Windows. It puts an **already compressed** image (JPG, PNG or WebP) on the clipboard. Pasted into PowerPoint, the image keeps its format and size.

![Settings window](docs/parametres.png)

## Why

Most screenshot tools copy a PNG or an uncompressed image. Presentations full of screenshots quickly become very large, and PowerPoint cannot convert those images to JPG. Cliclac compresses before copying.

- A single portable exe of about 1.3 MB, with no installer and no admin rights
- No network access, no data collection
- The interface is in French only for now

## Usage

Windows 10 or 11, 64-bit. Download the [latest release](https://github.com/claupierr/app-cliclac/releases), copy `cliclac.exe` to a writable folder and run it. The blue icon appears near the clock, sometimes behind the `^` arrow.

| Action | Default |
|---|---|
| Capture a region | F8 (Esc or right-click to cancel) |
| Capture the last region again | Shift+F8 |
| Save last capture, Settings (*Paramètres*), Quit (*Quitter*) | right-click the icon |

Another screenshot tool may already use F8: quit it or pick another key. The exe is not signed, so Windows SmartScreen may show a warning on first launch.

## Which format?

| Content | Suggested format | Measured example |
|---|---|---|
| Photos, maps, busy screens | JPG 80% | 102 KB, against 1017 KB as 24-bit PNG |
| Text, software, tables | 8-bit PNG | 16 KB, against 36 KB as JPG 80% |
| Web, archiving | WebP | avoid in PowerPoint, which converts it to a larger PNG |

Settings are stored in `cliclac.toml`, next to the exe. To uninstall, untick the startup option (*Lancer au démarrage de Windows*), quit, and delete the folder.

Multiple monitors and display scaling other than 100% are handled in code but not yet tested on real setups.

## Build

Build steps are in [CONTRIBUTING.md](CONTRIBUTING.md) (French). Issues and pull requests in English are welcome.

## License

[MIT](LICENSE). Third-party components: [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
