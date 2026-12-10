param([Parameter(Mandatory=$true)][string]$FilePath)
$ErrorActionPreference = 'Stop'
if (-not (Get-Command dotnet -ErrorAction SilentlyContinue)) { Write-Output "$FilePath(1,1): error SDK0001: dotnet SDK was not found on PATH."; exit 3 }
$dir = Split-Path -Parent $FilePath
$cursor = Get-Item -LiteralPath $dir
$project = $null
while ($cursor -and -not $project) {
  $candidate = Get-ChildItem -LiteralPath $cursor.FullName -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -in '.sln','.slnx','.csproj' } | Select-Object -First 1
  if ($candidate) { $project = $candidate.FullName; break }
  $cursor = $cursor.Parent
}
if (-not $project) { Write-Output "$FilePath(1,1): error SDK0002: No .csproj, .sln, or .slnx found in this file's directory or parents."; exit 4 }
& dotnet build $project --nologo --verbosity:minimal
exit $LASTEXITCODE
