# Gathers a release folder: release/Quillforge-<version>/ with the source, build guide,
# changelog, any installers from dist/, and a source zip.
# Run from anywhere with PowerShell 7 (pwsh) or Windows PowerShell: ./packaging/make-release.ps1
$ErrorActionPreference = 'Stop'
$app = Split-Path -Parent $PSScriptRoot
Set-Location $app

$version = (Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$name = "Quillforge-$version"
$out = Join-Path $app "release/$name"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null

# source: everything needed to build, nothing built
$src = Join-Path $out 'source'
New-Item -ItemType Directory -Force $src | Out-Null
$items = @('Cargo.toml', 'Cargo.lock', 'build.rs', 'src', 'packages', 'packaging', '.github', '.gitignore', 'README.md', 'LICENSE', 'THIRD-PARTY-NOTICES.md', 'LICENSE-APACHE-2.0.txt','BUILDING.md', 'CHANGELOG.md')
foreach ($i in $items) {
    if (Test-Path $i) { Copy-Item -Recurse -Force $i (Join-Path $src $i) }
}

Copy-Item -Force 'BUILDING.md', 'CHANGELOG.md' $out

# installers already made on this machine (other systems come from the GitHub workflow)
$inst = Join-Path $out 'installers'
foreach ($pair in @(@('windows', '*.exe'), @('macos', '*.dmg'), @('linux', '*.deb'), @('linux', '*.AppImage'))) {
    $found = Get-ChildItem -Path 'dist' -Filter $pair[1] -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "*$version*" }
    foreach ($f in $found) {
        $dir = Join-Path $inst $pair[0]
        New-Item -ItemType Directory -Force $dir | Out-Null
        Copy-Item -Force $f.FullName $dir
    }
}

$readme = @"
# Quillforge $version

A fast, free code editor with packages.
Developed by Stephen Feil (RogueAssassin) - https://github.com/RogueAssassin

| Folder | What's in it |
|---|---|
| ``installers/`` | ready-made installers for the systems built so far |
| ``source/`` | the full source code: build it with BUILDING.md |
| ``$name-source.zip`` | the same source as one file |
| ``BUILDING.md`` | how to build and package for Windows, macOS and Linux |
| ``CHANGELOG.md`` | what changed in each version |

Supported: Windows 10/11 (x64; ARM64 from source), macOS 11+ (Apple Silicon and Intel),
Linux x86_64 and arm64 (Ubuntu 22.04+, Debian 12+, Fedora 38+).
Installers for macOS and Linux are made on those systems (see BUILDING.md, step 3).
"@
Set-Content -Path (Join-Path $out 'README.md') -Value $readme -Encoding utf8

Compress-Archive -Path (Join-Path $src '*') -DestinationPath (Join-Path $out "$name-source.zip") -Force
Write-Host "Release folder: $out"
Get-ChildItem -Recurse $out -File | Where-Object { $_.FullName -notlike "*\source\*" -and $_.FullName -notlike "*/source/*" } | ForEach-Object { Write-Host "  $($_.FullName.Substring($out.Length + 1))" }
