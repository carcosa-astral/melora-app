# Measures a release for FOOTPRINT.md: the size of Melora.exe and the zip, and the memory Melora uses
# with a real library loaded. Unzips the release to a temporary folder, gives it a copy of a data
# folder (the test library by default), starts it, waits for the library to load and reads its memory.
#   powershell tools/footprint.ps1                      the version in rust/Cargo.toml
#   powershell tools/footprint.ps1 -Version 3.5.0 -Seconds 60
param(
    [string]$Version,
    [string]$Data = "rust/target/debug/data",
    [int]$Seconds = 45
)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

if (-not $Version) { $Version = [regex]::Match((Get-Content rust/Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value }
$zip = "dist/Melora-$Version-win-x64.zip"
if (-not (Test-Path $zip)) { throw "no $zip; run tools/release.ps1 first" }

$dir = Join-Path ([IO.Path]::GetTempPath()) "melora-footprint-$Version"
Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
Expand-Archive $zip $dir
$app = Join-Path $dir "Melora"
Copy-Item $Data (Join-Path $app "data") -Recurse

$exeMB = (Get-Item (Join-Path $app "Melora.exe")).Length / 1MB
$zipMB = (Get-Item $zip).Length / 1MB

$p = Start-Process (Join-Path $app "Melora.exe") -PassThru
# Task Manager's "Memory" column is the private working set. It moves a little from second to
# second, so the quoted figure is the median of the last 10 readings; the peak catches a scan.
$readings = @()
$peak = 0
for ($i = 0; $i -lt $Seconds; $i++) {
    Start-Sleep 1
    if ($p.HasExited) { throw "Melora closed during the measurement" }
    $ws = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess = $($p.Id)").WorkingSetPrivate
    $readings += $ws
    $peak = [math]::Max($peak, $ws)
}
$last = $readings | Select-Object -Last 10 | Sort-Object
$settled = $last[[int][math]::Floor($last.Count / 2)]
$p.Refresh()
$working = $p.WorkingSet64
Stop-Process -Id $p.Id -Force
Start-Sleep 1
Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue

"Melora $Version"
"  Melora.exe     {0:N1} MB" -f $exeMB
"  zip            {0:N1} MB" -f $zipMB
"  RAM            {0:N0} MB (Task Manager's Memory, settled after $Seconds s)" -f ($settled / 1MB)
"  RAM peak       {0:N0} MB" -f ($peak / 1MB)
"  working set    {0:N0} MB (includes shared Windows libraries)" -f ($working / 1MB)
