# SPDX-License-Identifier: GPL-3.0-or-later
# Builds Scuba Private's engine from engine\ and puts it in Data\versions. Windows PowerShell 5.1 is enough. Uses the
# Rust 1.98.1, Visual Studio 2022 and Windows SDK that are there; installs nothing.
#   -Best   all optimizations (`dist`): slower to build, a little faster to run.
param([switch]$Best)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$engine = Join-Path $repo 'engine'
$data = if ($env:SCUBA_PRIVATE_HOME) { $env:SCUBA_PRIVATE_HOME } else { Join-Path (Split-Path -Parent $repo) 'Data' }
$versions = Join-Path $data 'versions'

function Stop-With($text) { Write-Host ''; Write-Host $text -ForegroundColor Yellow; exit 1 }

# What the engine runs with besides itself (NVIDIA's files, SDL, Direct3D): from the newest engine built here, else from
# Scuba Private 1 or Victory Suspect, which are only read. (keep-name)
$from = $null
if (Test-Path -LiteralPath $versions) {
    $from = Get-ChildItem -LiteralPath $versions -Directory | Where-Object { $_.Name -like 'v*' -and (Test-Path -LiteralPath (Join-Path $_.FullName 'D3D12\D3D12Core.dll')) } |
        Sort-Object Name | Select-Object -Last 1 -ExpandProperty FullName
}
if (!$from) {
    foreach ($there in @('ScubaPrivate\versions\v2.0.1', 'VIctorySuspect\versions\v2.0.1')) { # keep-name
        $there = Join-Path $env:LOCALAPPDATA $there
        if (Test-Path -LiteralPath (Join-Path $there 'D3D12\D3D12Core.dll')) { $from = $there; break }
    }
}
if (!$from) { Stop-With 'The files the engine runs with were not found: Scuba Private 1.1 has to be installed on this PC.' }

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

Write-Host "Building the Scuba engine ($profileName). It takes a few minutes the first time."
Write-Host ''
$started = Get-Date
Push-Location $engine
try {
    # cmd joins the two outputs: in Windows PowerShell each line of cargo's would be an error otherwise.
    cmd /d /c "cargo build --profile $profileName --locked --target x86_64-pc-windows-msvc -p scuba 2>&1" | Tee-Object -FilePath $log
    $code = $LASTEXITCODE
} finally { Pop-Location }
if ($code) { Stop-With "The build stopped. What it said is in $log" }

$exe = Join-Path $target "x86_64-pc-windows-msvc\$profileName\scuba-engine.exe"
if (!(Test-Path -LiteralPath $exe)) { Stop-With "The build made no $exe" }

$version = (Get-Content -LiteralPath (Join-Path $engine 'SCUBA_VERSION') -Raw).Trim()
$tag = "v$version-scuba.$(Get-Date -Format 'yyyyMMdd-HHmm')"
$to = Join-Path $versions $tag
$making = Join-Path $versions "making-$PID"
Write-Host ''
Write-Host "Putting it in $to"
New-Item -ItemType Directory -Force $making | Out-Null
$leave = '^(logs|SOURCE\.txt|build-info\.json|.*-install\.json|.*\.pdb|(victory-suspect|scuba-engine).*\.exe)$' # keep-name
Get-ChildItem -LiteralPath $from -Force | Where-Object { $_.Name -notmatch $leave } |
    ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $making -Recurse -Force }
Copy-Item -LiteralPath $exe -Destination (Join-Path $making 'scuba-engine.exe')
$pdb = Join-Path $target "x86_64-pc-windows-msvc\$profileName\scuba_engine.pdb"
if (Test-Path -LiteralPath $pdb) { Copy-Item -LiteralPath $pdb -Destination (Join-Path $making 'scuba-engine.pdb') }

$sha = (Get-FileHash -LiteralPath (Join-Path $making 'scuba-engine.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
# The same word for its shaders as the engine before: nothing that makes them is changed, so its cache goes on.
$before = Get-ChildItem -LiteralPath $from -Filter '*-install.json' | Select-Object -First 1
$shaders = if ($before) { [string](Get-Content -LiteralPath $before.FullName -Raw | ConvertFrom-Json).shaders } else { '' }
$now = [long]([DateTime]::UtcNow - [DateTime]'1970-01-01').TotalSeconds
$note = [ordered]@{ tag = $tag; version = $version; source = 'local'; exe_sha256 = $sha; installed = $now; settings = 'scuba.toml'; shaders = $shaders }
$info = [ordered]@{ project = 'scuba-engine'; version = $version; commit = 'scuba-private'; dirty = $false; cpuTarget = 'x86-64-v3'; profile = $profileName; sha256 = $sha; built = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ'); tag = 'scuba'; shaders = $shaders }
[IO.File]::WriteAllText((Join-Path $making 'scuba-install.json'), ($note | ConvertTo-Json))
[IO.File]::WriteAllText((Join-Path $making 'build-info.json'), ($info | ConvertTo-Json))
Move-Item -LiteralPath $making -Destination $to

$took = [math]::Round(((Get-Date) - $started).TotalMinutes)
Write-Host ''
Write-Host "Done in $took min. Open Scuba Private: it uses this engine from now on." -ForegroundColor Green
