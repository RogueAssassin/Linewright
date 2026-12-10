# Quillforge

A fast, free code editor with packages, written in Rust. It reads Sublime Text package formats and
includes CSharp Language, PowerShell Language, SQF Language and Code Diagnostics.

* Windows 10/11, macOS 11+, Linux ([supported versions and build steps](BUILDING.md))
* [Changelog](CHANGELOG.md)

## Download

Get the installers from the [latest release](https://github.com/RogueAssassin/Quillforge/releases/latest):
`.exe` for Windows (x64), `.dmg` for macOS (Apple Silicon), `.deb` or `.AppImage` for Linux (x86_64).

## Install (Windows)

Run `quillforge_<version>_x64-setup.exe`. It installs to Program Files and needs administrator
rights; `/S` installs silently. Uninstall from Settings > Apps.

Code Diagnostics checks PowerShell files when you save. C# checks run `dotnet build`, which can run
code from the project, so they only run when you ask; set `csharp_on_save` to `true` in the Code
Diagnostics settings to check on save.

## Code signing policy

Releases are not yet signed with a publicly trusted certificate, so Windows SmartScreen and macOS
Gatekeeper warn about them. Compare a download's SHA-256 with the one in its release notes.

Privacy: this program will not transfer any information to other networked systems unless
specifically requested by the user or the person installing or operating it. Commands you run from
the editor, such as builds, follow their own network behaviour.

## Licence

[MIT](LICENSE). Bundled third-party material is listed in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
