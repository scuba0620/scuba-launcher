# SPDX-License-Identifier: GPL-3.0-or-later
# Builds victory-suspect.exe (the `dist` profile: fat LTO, one code unit) into
# build\engine\<version>-<commit>-<time>\ with its SHA-256 and the build-info.json the launcher checks.
param(
    # x86-64-v3 (AVX2, BMI2, FMA): every Ryzen, and Intel since Haswell.
    # A processor's own name (znver3, znver5) makes a program for that processor only, not for players.
    [ValidatePattern('^[a-z0-9-]+$')][string]$CpuTarget = 'x86-64-v3',
    # release: thin LTO, less memory and time, for trying things out. dist is what goes to players.
    [ValidateSet('dist', 'release')][string]$CargoProfile = 'dist',
    [ValidateRange(1, 64)][int]$Jobs = [Environment]::ProcessorCount,
    [switch]$AllowDirty,
    # For build-engine-pgo.ps1: more rustc flags, Cargo features of the `suspect` app, and a word for the folder name.
    [string[]]$ExtraRustFlags = @(),
    [string]$Features = '',
    [string]$Tag = ''
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repo = Split-Path -Parent $PSScriptRoot
$engine = Join-Path $repo 'engine'
$version = ([regex]::Match([IO.File]::ReadAllText((Join-Path $engine 'Cargo.toml')), '(?ms)^\[workspace\.package\].*?^version = "([^"]+)"')).Groups[1].Value
if (!$version) { throw 'No version in engine\Cargo.toml' }
$commit = (& git -C $repo rev-parse --short=8 HEAD).Trim()
$dirty = [bool]@(& git -C $repo status --porcelain -- engine scripts).Count
if ($dirty -and !$AllowDirty) { throw 'engine\ has uncommitted changes: commit them, or use -AllowDirty for a test build.' }
$suffix = if ($Tag) { "-$Tag" } else { '' }
$out = Join-Path $repo "build\engine\$version-$commit$suffix-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
New-Item -ItemType Directory -Force $out | Out-Null
$home_ = [Environment]::GetFolderPath('UserProfile')
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $home_ '.cargo' }
$rustHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $home_ '.rustup' }
# No folder of this PC in the program.
$flags = @('-C', "target-cpu=$CpuTarget", '-C', 'link-arg=/PDBALTPATH:victory-suspect.pdb',
    "--remap-path-prefix=$engine=/source/victory-suspect", "--remap-path-prefix=$cargoHome=/cargo", "--remap-path-prefix=$rustHome=/rustup") + $ExtraRustFlags
$saved = @{ T = $env:CARGO_TARGET_DIR; F = $env:CARGO_ENCODED_RUSTFLAGS; R = $env:RUSTFLAGS }
$target = Join-Path $repo 'target\engine-release'
# Named, so that the flags are the program's only: build scripts are neither tuned for a CPU nor counted by PGO.
$triple = 'x86_64-pc-windows-msvc'
Push-Location $engine
try {
    $env:CARGO_TARGET_DIR = $target
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
    $env:RUSTFLAGS = $null
    $cargoArgs = @('build', '--profile', $CargoProfile, '--locked', '--target', $triple, '-p', 'suspect', '-j', $Jobs)
    if ($Features) { $cargoArgs += @('--features', $Features) }
    & cargo @cargoArgs 2>&1 | ForEach-Object { "$_" } | Tee-Object -FilePath (Join-Path $out 'build.log')
    if ($LASTEXITCODE) { throw "cargo build failed ($LASTEXITCODE)" }
} finally {
    Pop-Location
    $env:CARGO_TARGET_DIR = $saved.T; $env:CARGO_ENCODED_RUSTFLAGS = $saved.F; $env:RUSTFLAGS = $saved.R
}
$exe = Join-Path $out 'victory-suspect.exe'
Copy-Item -LiteralPath (Join-Path $target "$triple\$CargoProfile\victory-suspect.exe") -Destination $exe
$pdb = Join-Path $target "$triple\$CargoProfile\victory_suspect.pdb"
if (Test-Path -LiteralPath $pdb) { Copy-Item -LiteralPath $pdb -Destination (Join-Path $out 'victory-suspect.pdb') }
$sha = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
$info = [ordered]@{ project = 'victory-suspect'; version = $version; commit = $commit; dirty = $dirty; cpuTarget = $CpuTarget; profile = $CargoProfile; sha256 = $sha; built = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ') }
if ($Tag) { $info['tag'] = $Tag }
[IO.File]::WriteAllText((Join-Path $out 'build-info.json'), ($info | ConvertTo-Json))
Write-Output "BUILT=$out"
Write-Output "SHA256=$sha"
