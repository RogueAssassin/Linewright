<div align="center">

<img src="packaging/icons/icon-128.png" width="96" alt="Linewright icon">

# Linewright Code Editor

A fast, free, open-source code editor with Sublime Text-compatible packages, written in Rust.

[![release](https://img.shields.io/github/v/release/RogueAssassin/Linewright?label=release&color=2ea8e6)](https://github.com/RogueAssassin/Linewright/releases/latest)
[![rust](https://img.shields.io/badge/rust-1.89%2B-512bd4?logo=rust&logoColor=white)](BUILDING.md)
[![platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-0078d4)](#download)
[![license](https://img.shields.io/badge/license-MIT-2eb872)](LICENSE)

[Download](#download) · [Features](#features) · [Screenshots](#screenshots) · [Shortcuts](#keyboard-shortcuts) · [Building](BUILDING.md) · [Changelog](CHANGELOG.md)

</div>

![Linewright editing a Python file](docs/screenshots/editor.png)

## Features

**Editing**

* Multiple cursors: add the next match, select every match, split a selection into lines
* Line tools: duplicate, move, join, sort, remove duplicates, change case, trim whitespace
* Auto-complete, snippets, auto-closing brackets and quotes, bracket matching
* Comment toggling, indent detection, tabs or spaces, LF or CRLF line endings
* Bookmarks, minimap, indent guides and an optional ruler at column 80
* Gutter markers for unsaved changes, with jump and revert
* Word wrap, split view, and show spaces and tabs
* Compare a file with its saved copy or with another file
* Format JSON and XML without reordering anything
* HTML abbreviations: type `ul>li*3` and press `Tab`
* Keeps each file's encoding (UTF-8, UTF-16, Western) and follows `.editorconfig`
* Drop files or folders onto the window to open them
* Fold `{ }` blocks or any selected lines, from the gutter arrows or the keyboard
* Brackets with no partner are marked in red
* Record a macro and play it back

**Finding your way**

* Command palette, go to file, go to symbol and go to line
* Go to Definition across the open folder, and jump back (matches names of classes, functions and the like)
* Find and replace with regular expressions, case and whole-word options
* Find in folder, and a side bar for open files and folders

**Languages and tools**

* Colouring for about 100 languages, including C#, PowerShell, SQF, TypeScript, Python, Rust, Go, Kotlin, Swift, F#, Visual Basic, Elixir, Zig, Julia, Terraform, Bicep, GraphQL, CMake, Solidity, assembly and shaders
* Run or build the current file, with clickable errors in the output panel
* PowerShell and C# diagnostics

**Your workspace**

* Dark and light themes, full screen and distraction-free modes
* Remembers open tabs and unsaved work between sessions
* Open with Linewright in the Windows right-click menu
* Tells you when a new version is out, and on Windows installs it when you click

## Screenshots

| Light theme | Command palette |
|---|---|
| ![Light theme with a C# file](docs/screenshots/light-theme.png) | ![Command palette](docs/screenshots/command-palette.png) |
| **Find and replace** | **Go to symbol** |
| ![Find and replace bar](docs/screenshots/find-replace.png) | ![Go to symbol list](docs/screenshots/go-to-symbol.png) |
| **Package Manager** | **PowerShell** |
| ![Package Manager](docs/screenshots/package-manager.png) | ![PowerShell script](docs/screenshots/powershell.png) |
| **Unsaved changes: edited, added and removed lines** | |
| ![Change markers in the gutter](docs/screenshots/change-markers.png) | |

## Download

Get the installers from the [latest release](https://github.com/RogueAssassin/Linewright/releases/latest).
From 1.3.2, Linewright checks GitHub for a newer version when it starts and tells you if there is
one. Nothing is installed unless you click, and the check can be turned off in the Help menu
(`"check_for_updates": false` in the settings file).

| System | File | Install |
|---|---|---|
| Windows 10/11 and Server 2016 or later, x64 | `linewright_<version>_x64-setup.exe` | Run it. Installs to Program Files (needs administrator rights); `/S` for silent. Adds Open with Linewright to the right-click menu |
| macOS 11+, Apple Silicon | `Linewright_<version>_aarch64.dmg` | Open it and drag Linewright to Applications |
| Debian / Ubuntu, x86_64 | `linewright_<version>_amd64.deb` | `sudo apt install ./linewright_<version>_amd64.deb` |
| Other Linux, x86_64 | `linewright_<version>_x86_64.AppImage` | `chmod +x` the file, then run it |

On Windows 11, Open with Linewright is under **Show more options**. Windows draws with DirectX 12
and falls back to software rendering on servers and virtual machines with no graphics card. If a
graphics driver misbehaves, set the environment variable `LINEWRIGHT_SOFTWARE_RENDER=1`.

Intel Macs and other processors can [build from source](BUILDING.md).

The downloads are **not code-signed** yet, so Windows SmartScreen and macOS Gatekeeper warn about
them. Compare a download's SHA-256 with the one in its release notes.

## Packages

Linewright reads Sublime Text package formats: syntaxes, snippets, completions, build systems,
settings and menu commands. Python plugins are listed but not run. Add your own from
**Package Manager**, as a folder or a `.sublime-package` file.

| Built-in package | What it adds |
|---|---|
| CSharp Language | C# syntax, snippets and build commands |
| PowerShell Language | PowerShell syntax, snippets and analysis |
| SQF Language | SQF (Bohemia's scripting language) syntax and snippets |
| More Languages | Colouring for TypeScript, Kotlin, Swift, F#, Visual Basic, Zig, Terraform and others |
| Code Diagnostics | Error and warning markers for PowerShell and C# |

Code Diagnostics checks PowerShell files when you save. C# checks run `dotnet build`, which can run
code from the project, so they only run when you ask; set `csharp_on_save` to `true` in the Code
Diagnostics settings to check on save. PowerShell checks use PowerShell 7 (`pwsh`) or Windows
PowerShell, and report more when PSScriptAnalyzer is installed. C# checks need the .NET SDK.

## Keyboard shortcuts

| Action | Shortcut |
|---|---|
| Command palette | `Ctrl+Shift+P` |
| Go to file / symbol / line | `Ctrl+P` / `Ctrl+R` / `Ctrl+G` |
| Find / replace / find in folder | `Ctrl+F` / `Ctrl+H` / `Ctrl+Shift+F` |
| Add next occurrence / select all occurrences | `Ctrl+D` / `Alt+F3` |
| Add cursor above / below | `Ctrl+Alt+Up` / `Ctrl+Alt+Down` |
| Duplicate / delete line | `Ctrl+Shift+D` / `Ctrl+Shift+K` |
| Go to definition / jump back | `F12` / `Alt+-` |
| Next / previous unsaved change | `Alt+.` / `Alt+,` |
| Record or stop macro / play macro | `Ctrl+Q` / `Ctrl+Shift+Q` |
| Fold / unfold | `Ctrl+Shift+[` / `Ctrl+Shift+]` |
| Fold all / unfold all | `Ctrl+K, Ctrl+1` / `Ctrl+K, Ctrl+J` |
| Word wrap / split editor | `Alt+Z` / `Ctrl+\\` |
| Format JSON or XML | `Ctrl+Shift+I` |
| Toggle comment | `Ctrl+/` |
| Toggle bookmark / next bookmark | `Ctrl+F2` / `F2` |
| Run or build | `Ctrl+B` |
| Toggle side bar / output panel | `Ctrl+K, Ctrl+B` / ``Ctrl+` `` |
| Full screen / distraction-free | `F11` / `Shift+F11` |

Every command is also listed in the command palette.

## Open from the command line

```sh
linewright path/to/file-or-folder
```

## Managed computers

IT can turn off updates, running programs and extra packages with a machine-wide policy. See
[Linewright for IT and security teams](docs/IT.md) for that, and for what Linewright connects to,
starts and writes.

## Where settings are kept

| System | Folder |
|---|---|
| Windows | `%APPDATA%\Linewright` |
| macOS | `~/Library/Application Support/Linewright` |
| Linux | `~/.config/linewright` |

## Code signing policy

Releases are not yet signed with a publicly trusted certificate.

Privacy: when it starts, Linewright asks GitHub for the latest release number. GitHub receives the
request, your IP address and the Linewright version; nothing about you or your files is sent. Turn
this off with **Settings > Check for Updates at Startup**. Otherwise nothing is transferred unless you
ask for it. Commands you run from the editor, such as builds, follow their own network behaviour.

## Licence

[MIT](LICENSE) © Stephen Feil ([RogueAssassin](https://github.com/RogueAssassin)). Bundled
third-party material is listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
