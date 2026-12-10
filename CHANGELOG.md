# Changelog

## 1.2.3

* Now described as Quillforge Code Editor.
* Go to Definition (F12) across the open folder, and Jump Back (Alt+-).
* Gutter markers for unsaved changes, next/previous change (Alt+. and Alt+,) and revert.
* Macros: record with Ctrl+Q, play with Ctrl+Shift+Q.
* `--show <command>` runs a command before `--screenshot`.

## 1.2.2

* Windows: the program, Start menu shortcut, installed-apps entry, installer and uninstaller now
  show the Quillforge icon.
* Windows: pinned shortcuts and the running window share one taskbar button.
* macOS: sharp Dock icon. All systems use the same icon artwork at every size.
* C# checks no longer run automatically on save (set `csharp_on_save` to turn that on).
* Updated the zip library to clear known security advisories.
* Smaller program and installer.

## 1.2.0

* Windows: PowerShell scripts run with `RemoteSigned` instead of `Bypass`. Scripts downloaded from
  the internet must be signed or unblocked before Run will start them.
* Windows: the .exe carries publisher and version details; optional code signing for the program,
  uninstaller and installer.
* Windows: the installer now installs for all users (Program Files). Uninstall an older per-user
  copy first.
* About Quillforge window (Help > About): developer, GitHub link, version, build date, target and settings folder.
* Light theme ("Paper") is now a warm off-white instead of bright white, everywhere in the window.
* Cleaner colour coding in both themes: fewer colour groups, quieter punctuation and operators,
  separate colours for constants and parameters.
* Brackets work like the original: the pair next to the caret is highlighted, and when the caret
  isn't next to one, the pair it's inside is highlighted (`match_brackets_content`).
  Ctrl+M jumps to the partner bracket and back; Ctrl+Shift+M selects inside the brackets, then the
  brackets too, then the next pair out.
* Release folder with source and build instructions for Windows, macOS and Linux.

## 1.1.0

* Renamed to Quillforge.
* Packages: built-in and your own, in Sublime Text package formats; Package Manager.
* Built-in packages: CSharp Language, PowerShell Language, SQF Language, Code Diagnostics (native).
* 68 built-in languages, snippets, auto-complete, Build With (Ctrl+Shift+B).
* Installers: Windows (NSIS) built; macOS and Linux set up.

## 1.0.0

* First version (as Glyphsmith): tabs, multiple cursors, find/replace, command palette, go to
  file/line/symbol, minimap, sessions, run current file.
