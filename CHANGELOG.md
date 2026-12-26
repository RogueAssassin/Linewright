# Changelog

## 1.5.1

* The font_face setting works: give a font name such as Cascadia Mono, or a .ttf/.otf file.
  Only fixed-width fonts are used. Empty (the default) keeps the usual font (Consolas on Windows).
* Find no longer recounts every match on each redraw.
* On managed computers the Package Manager greys out its install buttons.
* A scroll bar along the bottom when lines are wider than the window: drag it, or hold Shift and
  use the mouse wheel. Selecting past the edge scrolls too.

## 1.5.0

* Managed computers: an administrator can turn off updates, running programs and extra packages
  (docs/IT.md). The same installer serves managed and unmanaged computers.
* New Graphite dark and light themes: neutral greys, one blue accent and a quiet status bar.
* Menus: File, Edit, Find, View, Go, Run, Tools, Settings, Help. Settings has tick boxes for the
  theme, display, typing and saving options; Run has its own menu; File has an Encoding submenu;
  Selection, Indentation and Line Endings are under Edit; Bookmarks are under Go.
* A new page is called Untitled (then Untitled 2, 3… only while others are open), and * marks
  anything not saved yet.
* The left side shows less: the open-files list appears only with two or more files, and the
  settings icon is gone (use the Settings menu).

## 1.4.0

* New look, "Signal": fresh dark and light themes, an icon strip for files, find in folder,
  packages and settings, file-type badges on tabs and in the sidebar, underlined tabs and a
  coloured status bar. A theme chosen in an earlier version carries over to its new version.

## 1.3.2

* Windows Server: Linewright now starts on servers and virtual machines. It draws with DirectX 12,
  with a software fallback when there is no graphics card, and no longer needs the Visual C++
  runtime to be installed.
* Windows: right-click a file or folder and choose Open with Linewright (on Windows 11 it is under
  Show more options).
* Updates: Linewright says when a newer version is out (Help > Check for Updates). On Windows it
  can download and install it when you click; the download must match GitHub's checksum. Turn the
  startup check off with Help > Toggle Update Check at Startup.
* A failure to start now shows a message instead of doing nothing.
* Colouring for 24 more file types, including Visual Basic, F#, Elixir, Julia, Zig, Terraform,
  Bicep, GraphQL, CMake, Solidity, assembly, Verilog, VHDL, Fortran, shaders and ignore files, and
  more extensions for the languages already there.

## 1.3.0

* Quillforge is now called Linewright, with a new logo. Settings and packages are copied across
  the first time it runs.
* Code folding: a block starts on a line ending in `{` and stops at the line starting with `}`.
  Selected lines can be folded too.
* Brackets with no partner are marked in red, with Goto > Next Unmatched Bracket.
* The SQF package is now Linewright's own (SQF Enhanced), replacing the third-party one.
* Fixed C# colouring treating `/` as the start of a comment.
* Fixed saving turning UTF-16 and non-UTF-8 files into UTF-8; the encoding can also be chosen.
* Colouring for TypeScript, TSX/JSX, TOML/INI, Kotlin, Swift, Dart, Dockerfile, SCSS/LESS and XML project files.
* Word wrap, split view, show spaces and tabs, and compare files.
* Format JSON or XML, HTML abbreviations, `.editorconfig` support, and drag and drop.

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
