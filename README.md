# Quillforge

A fast, free code editor with packages, written in Rust. It reads Sublime Text package formats and
includes CSharp Language, PowerShell Language, SQF Language and Code Diagnostics.

* Windows 10/11, macOS 11+, Linux ([supported versions and build steps](BUILDING.md))
* [Changelog](CHANGELOG.md)

## Install (Windows)

Run `quillforge_<version>_x64-setup.exe`. It installs to Program Files and needs administrator
rights; `/S` installs silently. Uninstall from Settings > Apps.

Code Diagnostics runs PowerShell, and `dotnet build` for C# files, when you save. Building a C#
project can run code from that project, so turn off `csharp_enabled` in the Code Diagnostics
settings before opening code you don't trust.

## Code signing policy

Releases are not yet signed with a publicly trusted certificate.

Planned: free code signing from [SignPath.io](https://signpath.io), with a certificate from the
[SignPath Foundation](https://signpath.org), once the project is accepted.

| Role | Member |
|---|---|
| Authors, reviewers and approvers | [Stephen Feil (RogueAssassin)](https://github.com/RogueAssassin) |

Privacy: this program will not transfer any information to other networked systems unless
specifically requested by the user or the person installing or operating it. Commands you run from
the editor, such as builds, follow their own network behaviour.

## Licence

[MIT](LICENSE). Bundled third-party material is listed in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
