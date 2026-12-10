# Making Quillforge installers

Quillforge is one program plus its built-in packages (compiled into it), so an installer
only has to place the program, an icon and a shortcut. Installers are made with
[cargo-packager](https://github.com/crabnebula-dev/cargo-packager), set up in `Cargo.toml`
under `[package.metadata.packager]`.

| System  | Installer                         | Made on |
|---------|-----------------------------------|---------|
| Windows | `Quillforge_x.y.z_x64-setup.exe` (NSIS) | Windows |
| macOS   | `Quillforge.app` and `.dmg`       | a Mac   |
| Linux   | `.deb` and `.AppImage`            | Linux   |

Each installer has to be made on its own kind of system. The easiest way to get all three
is the GitHub workflow in `.github/workflows/installers.yml`: push a tag such as `v1.2.2`
(or run it by hand from the Actions tab) and download the installers from the run.

## On your own computer

Windows (PowerShell): `./packaging/build-installer.ps1`
macOS / Linux: `./packaging/build-installer.sh`

Both install cargo-packager the first time (a few minutes), build Quillforge in release
mode and put the installer in `dist/`.

Linux needs these libraries to build: `libgtk-3-dev libxkbcommon-dev libssl-dev`.

## Icons

All icons come from one drawing in the program (`app_icon` in `src/main.rs`), so Windows, macOS
and Linux match. After changing it, run `./packaging/make-icons.ps1` on Windows to rebuild
`packaging/icons/`.

## Where Quillforge keeps its files

| System  | Settings, sessions, packages |
|---------|------------------------------|
| Windows | `%APPDATA%\Quillforge` |
| macOS   | `~/Library/Application Support/Quillforge` |
| Linux   | `~/.config/quillforge` |

Inside: `Packages/` (package folders; `Packages/User` for your own overrides),
`Installed Packages/` (`.sublime-package` archives) and `Cache/` (unpacked copies, safe to delete).
