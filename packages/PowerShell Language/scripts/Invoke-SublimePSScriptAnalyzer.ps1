param([Parameter(Mandatory=$true)][string]$Path)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { Write-Output "$Path(1,1): error PSA0000: File not found."; exit 2 }
if (-not (Get-Module -ListAvailable -Name PSScriptAnalyzer)) {
  Write-Output "$Path(1,1): error PSA0001: PSScriptAnalyzer is not installed. Run: Install-Module PSScriptAnalyzer -Scope CurrentUser"
  exit 3
}
Import-Module PSScriptAnalyzer -ErrorAction Stop
$results = @(Invoke-ScriptAnalyzer -Path $Path -Severity Error,Warning,Information)
if ($results.Count -eq 0) { Write-Output "PSScriptAnalyzer: no issues found in $Path"; exit 0 }
$hasError = $false
foreach ($r in $results) {
  $sev = switch ($r.Severity.ToString()) { 'Error' {'error';$hasError=$true} 'Warning' {'warning'} default {'info'} }
  $line = if ($r.Line) { $r.Line } else { 1 }
  $col = if ($r.Column) { $r.Column } else { 1 }
  $rule = if ($r.RuleName) { $r.RuleName } else { 'PSScriptAnalyzer' }
  $msg = ($r.Message -replace '[\r\n]+',' ')
  Write-Output ("{0}({1},{2}): {3} {4}: {5}" -f $Path,$line,$col,$sev,$rule,$msg)
}
if ($hasError) { exit 1 }
