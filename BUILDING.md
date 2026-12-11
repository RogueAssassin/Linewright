# Building Linewright

Linewright is written in Rust (egui/eframe for the window, syntect for colour coding).
The same source builds on every system below; only the installer step differs.

Developed by Stephen Feil (RogueAssassin), https://github.com/RogueAssassin

## Supported systems

| System | Versions | Processors | Installer | Notes |
|---|---|---|---|---|
| Windows | 10, 11, Server 2016 and later | x64 (x86_64) | `.exe` setup (NSIS) | Draws with DirectX 12, in software if there is no graphics card. ARM64 builds from source (`aarch64-pc-windows-msvc`) |
| macOS | 11 Big Sur and later | Apple Silicon (arm64), Intel (x86_64) | `.app` in a `.dmg` | Build on a Mac; universal builds need both targets |
| Linux | Ubuntu 22.04+, Debian 12+, Fedora 38+ and similar | x86_64, arm64 (aarch64) | `.deb`, `.AppImage` | X11 or Wayland, OpenGL 3.3 or newer |

## 1. Install Rust

All systems: install Rust from https://rustup.rs (stable channel, 1.89 or newer).

### Windows

Either of these works:

* **Visual Studio route (most common):** install "Build Tools for Visual Studio" with the
  "Desktop development with C++" workload, then `rustup default stable-x86_64-pc-windows-msvc`.
* **No Visual Studio (how this copy was built):** `rustup default stable-x86_64-pc-windows-gnu`,
  and get a portable MinGW toolset (for example WinLibs). Create `.cargo/config.toml` (not kept
  in the repository, as the paths are specific to your computer):

  ```toml
  [env]
  LW_WINDRES = "C:/path/to/mingw64/bin/windres.exe"
  LW_AR = "C:/path/to/mingw64/bin/ar.exe"

  [target.x86_64-pc-windows-gnu]
  rustflags = ["-C", "dlltool=C:/path/to/mingw64/bin/dlltool.exe"]
  ```

### macOS

`xcode-select --install` (command line tools), then install Rust. For both chip types:
`rustup target add aarch64-apple-darwin x86_64-apple-darwin`.

### Linux

Debian / Ubuntu:

```sh
sudo apt-get install build-essential pkg-config libgtk-3-dev libxkbcommon-dev libwayland-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libssl-dev
```

Fedora: `sudo dnf install gcc pkgconf-pkg-config gtk3-devel libxkbcommon-devel wayland-devel libxcb-devel openssl-devel`

## 2. Build and run

```sh
cargo build --release
```

The program is `target/release/linewright` (`linewright.exe` on Windows). Run it directly,
or pass files or a folder to open: `linewright path/to/project`.

Check everything works with `cargo test` (the Code Diagnostics test runs only when PowerShell 7
`pwsh` is installed).

Other targets from the same machine type:

| Build | Command |
|---|---|
| Windows ARM64 | `rustup target add aarch64-pc-windows-msvc` then `cargo build --release --target aarch64-pc-windows-msvc` |
| macOS Apple Silicon | `cargo build --release --target aarch64-apple-darwin` |
| macOS Intel | `cargo build --release --target x86_64-apple-darwin` |
| macOS universal | build both, then `lipo -create -output linewright target/aarch64-apple-darwin/release/linewright target/x86_64-apple-darwin/release/linewright` |
| Linux arm64 | build on an arm64 machine (or use `cross build --release --target aarch64-unknown-linux-gnu`) |

## 3. Make installers

Installers are made with cargo-packager (settings in `Cargo.toml` under
`[package.metadata.packager]`), each on its own kind of system:

| System | Command | Output in `dist/` |
|---|---|---|
| Windows | `./packaging/build-installer.ps1` | `linewright_<version>_x64-setup.exe` |
| macOS | `./packaging/build-installer.sh` | `Linewright.app`, `.dmg` |
| Linux | `./packaging/build-installer.sh` | `.deb`, `.AppImage` |

Or let GitHub build all three: run the workflow in `.github/workflows/installers.yml` from the
Actions tab. Tick **publish** to release the version in `Cargo.toml` when all three pass. A version
that is already released is not built again.

### Signing the Windows installer

Set the thumbprint of a code-signing certificate in your Windows certificate store, then build:

```powershell
$env:LW_SIGN_THUMBPRINT = '<thumbprint>'
./packaging/build-installer.ps1
```

The program, uninstaller and installer are signed (SHA-256, timestamped), and the build fails if
any of them isn't. `LW_TIMESTAMP_URL` overrides the timestamp server. Without the thumbprint the
build is unsigned; the GitHub workflow builds are unsigned too.

* Managed devices: a private or self-signed certificate works only once IT deploys it (Trusted
  Root and Trusted Publishers, for example by Intune or Group Policy).
* Public PCs: you need a certificate from a publicly trusted authority.

With the Visual C++ toolchain, `build-installer.ps1` and the GitHub workflow build the C++ runtime
into the program. A plain `cargo build` does not, so its `.exe` needs that runtime installed.

The installer installs to Program Files (needs administrator rights). Silent install: `/S`.

## 4. Make a release folder

`./packaging/make-release.ps1` (Windows PowerShell 7 or `pwsh` on macOS/Linux) gathers the
source, this guide, the changelog and any installers in `dist/` into
`release/Linewright-<version>/`, plus a source `.zip`.

## What's in the source

| Folder / file | What it is |
|---|---|
| `src/` | the program |
| `src/app/` | the window: commands, panels, Package Manager, completion, About |
| `packages/` | built-in packages compiled into the program (CSharp Language, PowerShell Language, SQF Language, More Languages, Code Diagnostics) |
| `packaging/` | installer scripts, icons and notes |
| `build.rs` | records the build date and target for the About window |
| `.github/workflows/` | automatic installer builds for all three systems |
