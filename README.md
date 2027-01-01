# Cliclac

A lightweight region screenshot tool for Windows. It puts an **already compressed** image (JPG, PNG, or WebP) on the clipboard. Pasted into PowerPoint, a JPG or PNG keeps its format and size.

![Settings window](docs/settings.png)

## Why

Most screenshot tools copy a PNG or an uncompressed image. Presentations full of screenshots quickly become very large, and PowerPoint cannot convert those images to JPG. Cliclac compresses before copying.

- A single portable exe of about 1.3 MB, with no installer and no admin rights
- No network access, no data collection

## Usage

Windows 10 or 11, 64-bit. Download the [latest release](https://github.com/claupierr/app-cliclac/releases), copy `cliclac.exe` to a writable folder, and run it. The blue icon appears near the clock, sometimes behind the `^` arrow.

| Action | Default |
|---|---|
| Capture region | F8 (Esc or right-click to cancel) |
| Recapture last region | Shift+F8 |
| Settings | double-click the icon |
| Save last capture, Include mouse pointer, Settings, Exit | right-click the icon |

Another screenshot tool, such as Greenshot, may already use F8: close it or pick another key.

The exe is not signed, so Windows SmartScreen may show a warning the first time you run it.

## Which format?

| Content | Suggested format | Measured example |
|---|---|---|
| Photos, maps, busy screens | JPG (90% by default) | 102 KB at 80%, compared with 1017 KB as 24-bit PNG |
| Text, software, tables | 8-bit PNG | 16 KB, compared with 36 KB as JPG 80% |
| Web, archiving | WebP | avoid in PowerPoint, which converts it to a larger PNG |

From 90% up, JPG keeps full color detail: colored text is sharper, but files are larger.

## Mouse pointer

Right-click the icon and check **Include mouse pointer** to show it in captures. It appears where it was when you pressed the hotkey, so place it before pressing F8.

## File names

`YYYY` year, `MM` month, `DD` day, `hh` hour, `nn` minutes, `ss` seconds, `extension` depending on the format.
Existing files are never overwritten.

## Files and uninstalling

- Settings: `cliclac.toml`, next to the exe.
- Launch at startup: one entry in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, only if the box is checked.
- WebP only: temporary files in `%TEMP%\Cliclac`, deleted on exit, or at the next launch if one of them is still on the clipboard.

To uninstall, uncheck the startup option, exit, and delete the folder.

## Known limitations

- The interface is in English only.
- Multiple monitors and display scaling other than 100% are handled in code but not yet tested on real setups.

## Building and contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE). Third-party components: [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
