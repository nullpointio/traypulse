# Packs target\release\traypulse.exe into an unsigned MSIX for the Microsoft
# Store, which signs the package on upload. Needs makeappx.exe from the
# Windows SDK; without it the package folder is still staged in target\msix.
# Usage, after cargo build --release:  .\installer\pack-msix.ps1 -Version 0.4.0
param([Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'

$root = Split-Path $PSScriptRoot
$stage = Join-Path $root 'target\msix\stage'
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "$root\target\release\traypulse.exe", "$PSScriptRoot\msix\*.png" $stage

# The Store wants four version parts, the last one 0.
$manifest = Get-Content -Raw "$PSScriptRoot\msix\AppxManifest.xml"
$manifest.Replace('Version="0.0.0.0"', "Version=`"$Version.0`"") |
  Set-Content -NoNewline -Encoding utf8 "$stage\AppxManifest.xml"

$makeappx = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
  Sort-Object { [version]$_.Directory.Parent.Name } |
  Select-Object -Last 1
if (-not $makeappx) { throw "makeappx.exe not found: install the Windows SDK. Staged folder: $stage" }

$out = Join-Path $root "target\msix\traypulse-v$Version.msix"
& $makeappx.FullName pack /o /d $stage /p $out
if ($LASTEXITCODE -ne 0) { throw "makeappx failed with exit code $LASTEXITCODE" }
$out
