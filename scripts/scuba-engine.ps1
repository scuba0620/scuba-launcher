# SPDX-License-Identifier: GPL-3.0-or-later
# Builds Scuba Private's engine from engine\ and puts it beside the official one as a version of its own. Windows
# PowerShell 5.1 is enough. Uses the Rust 1.98.1, Visual Studio 2022 and Windows SDK that are there; installs nothing.
#   -Best   all optimizations (`dist`): slower to build, a little faster to run.
param([switch]$Best)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$engine = Join-Path $repo 'engine'
$versions = Join-Path $env:LOCALAPPDATA 'ScubaPrivate\versions'
if ($env:SCUBA_PRIVATE_HOME) { $versions = Join-Path $env:SCUBA_PRIVATE_HOME 'versions' }

function Stop-With($text) { Write-Host ''; Write-Host $text -ForegroundColor Yellow; exit 1 }

# What the engine runs with (NVIDIA's files and the rest) comes from the official version.
$from = Join-Path $versions 'v2.0.1'
if (!(Test-Path -LiteralPath (Join-Path $from 'victory-suspect.exe'))) { Stop-With "The official engine v2.0.1 is not in $versions. Install it in Scuba Private first." }

$rustup = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
$rust = Join-Path $rustup 'toolchains\1.98.1-x86_64-pc-windows-msvc\bin'
if (!(Test-Path -LiteralPath (Join-Path $rust 'cargo.exe'))) { Stop-With "Rust 1.98.1 is not in $rust." }
$where = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (Test-Path -LiteralPath $where) {
    $vs = & $where -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (!$vs) { Stop-With 'Visual Studio 2022 has no C++ tools (Desktop development with C++).' }
}
$kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
if (!$env:DXC -and !(Get-ChildItem -Path "$kits\*\x64\dxc.exe" -ErrorAction SilentlyContinue)) { Stop-With "The Windows SDK's shader compiler (dxc.exe) is not in $kits." }

$profileName = if ($Best) { 'dist' } else { 'release' }
$target = Join-Path $repo 'target\engine'
$log = Join-Path $repo 'target\engine-build.log'
New-Item -ItemType Directory -Force $target | Out-Null
$env:PATH = "$rust;$env:PATH"
$env:CARGO_TARGET_DIR = $target
$env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
$env:CARGO_TERM_COLOR = 'never'

Write-Host "Building the engine ($profileName). The first time takes a while; later ones are much shorter."
Write-Host ''
$started = Get-Date
Push-Location $engine
try {
    # cmd joins the two outputs: in Windows PowerShell each line of cargo's would be an error otherwise.
    cmd /d /c "cargo build --profile $profileName --locked --target x86_64-pc-windows-msvc -p suspect 2>&1" | Tee-Object -FilePath $log
    $code = $LASTEXITCODE
} finally { Pop-Location }
if ($code) { Stop-With "The build stopped. What it said is in $log" }

$exe = Join-Path $target "x86_64-pc-windows-msvc\$profileName\victory-suspect.exe"
if (!(Test-Path -LiteralPath $exe)) { Stop-With "The build made no $exe" }

$tag = "v2.0.1-scuba.$(Get-Date -Format 'yyyyMMdd-HHmm')"
$to = Join-Path $versions $tag
$making = Join-Path $versions "making-$PID"
Write-Host ''
Write-Host "Putting it in $to"
New-Item -ItemType Directory -Force $making | Out-Null
Get-ChildItem -LiteralPath $from -Force | Where-Object { $_.Name -notin @('logs', 'victory-suspect.exe', 'victory-suspect-znver5.exe', 'suspect-install.json', 'build-info.json', 'SOURCE.txt') } |
    ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $making -Recurse -Force }
Copy-Item -LiteralPath $exe -Destination (Join-Path $making 'victory-suspect.exe')
$pdb = Join-Path $target "x86_64-pc-windows-msvc\$profileName\victory_suspect.pdb"
if (Test-Path -LiteralPath $pdb) { Copy-Item -LiteralPath $pdb -Destination (Join-Path $making 'victory-suspect.pdb') }

$sha = (Get-FileHash -LiteralPath (Join-Path $making 'victory-suspect.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
# The same word for its shaders as the official engine: nothing that makes them is changed, so its cache goes on.
$official = Get-Content -LiteralPath (Join-Path $from 'suspect-install.json') -Raw | ConvertFrom-Json
$now = [long]([DateTime]::UtcNow - [DateTime]'1970-01-01').TotalSeconds
$note = [ordered]@{ tag = $tag; version = '2.0.1'; source = 'local'; exe_sha256 = $sha; installed = $now; settings = 'suspect.toml'; shaders = [string]$official.shaders }
$info = [ordered]@{ project = 'victory-suspect'; version = '2.0.1'; commit = 'scuba-private'; dirty = $false; cpuTarget = 'x86-64-v3'; profile = $profileName; sha256 = $sha; built = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ'); tag = 'scuba'; shaders = [string]$official.shaders }
[IO.File]::WriteAllText((Join-Path $making 'suspect-install.json'), ($note | ConvertTo-Json))
[IO.File]::WriteAllText((Join-Path $making 'build-info.json'), ($info | ConvertTo-Json))
Move-Item -LiteralPath $making -Destination $to

$took = [math]::Round(((Get-Date) - $started).TotalMinutes)
Write-Host ''
Write-Host "Done in $took min. Open Scuba Private: it uses $tag from now on." -ForegroundColor Green
Write-Host 'The official v2.0.1 is still there. To go back, choose it under Versions.'
