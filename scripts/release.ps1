# SPDX-License-Identifier: GPL-3.0-or-later
# Builds what a release page has, into dist\release: the launcher, the engine's ZIP, and the list of both (stable.json)
# signed with the key in the variable UPDATE_KEY. The app downloads only what that list names. Publishes nothing.
param(
    # stable.json of the release before: its engine is named again when engine\SCUBA_VERSION is the same.
    [string]$Previous,
    # Hand the launcher over to this folder instead ("Update" beside the app's own): no key, no engine, no GitHub.
    [string]$ToFolder,
    # Programs built before, to skip the building.
    [string]$LauncherExe, [string]$EngineExe,
    # The engine's ZIP with the files it runs with besides itself; downloaded when not given.
    [string]$RuntimeZip
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$src = Join-Path (Join-Path $repo 'launcher') 'src-tauri'
$engine = Join-Path $repo 'engine'
$read = { param($file) [IO.File]::ReadAllText($file) }
$write = { param($file, $text) [IO.File]::WriteAllText($file, $text) }
$version = [regex]::Match((& $read (Join-Path $src 'Cargo.toml')), '(?m)^version = "([^"]+)"').Groups[1].Value
$engineVersion = (& $read (Join-Path $engine 'SCUBA_VERSION')).Trim()
# An empty or odd number makes a list that every launcher refuses.
foreach ($v in $version, $engineVersion) { if ($v -notmatch '^\d+\.\d+\.\d+$') { throw "Not a version: '$v' (launcher '$version', engine '$engineVersion')" } }
$out = Join-Path (Join-Path $repo 'dist') 'release'
if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Recurse -Force }
New-Item -ItemType Directory -Force $out | Out-Null
function Sha([string]$file) { (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() }
function Cargo-Build([string]$dir, [string]$target, [string[]]$with) {
    $env:CARGO_TARGET_DIR = $target
    Push-Location $dir
    try { & cargo build --locked --target x86_64-pc-windows-msvc @with; if ($LASTEXITCODE) { throw "cargo build failed ($LASTEXITCODE)" } } finally { Pop-Location }
}

# --- The launcher ---
if (!$LauncherExe) {
    $env:CFLAGS = '-DNDEBUG'
    Cargo-Build $src (Join-Path $repo 'target\launcher') @('--release', '--features', 'tauri/custom-protocol')
    $LauncherExe = Join-Path $repo 'target\launcher\x86_64-pc-windows-msvc\release\scuba-launcher.exe'
}
$launcher = Join-Path $out 'Scuba-Private-Launcher.exe'
Copy-Item -LiteralPath $LauncherExe -Destination $launcher
$launcherEntry = [ordered]@{ version = $version; tag = "v$version"; url = ''; size = (Get-Item -LiteralPath $launcher).Length; sha256 = Sha $launcher }
if ($ToFolder) {
    New-Item -ItemType Directory -Force $ToFolder | Out-Null
    # The list last: the app counts the program only when it is whole.
    Copy-Item -LiteralPath $launcher -Destination $ToFolder -Force
    & $write (Join-Path $ToFolder 'update.json') ($launcherEntry | ConvertTo-Json)
    Write-Output "Scuba $version is in $ToFolder. The app offers it when it opens."
    exit 0
}

$repoName = (& $read (Join-Path $src 'update-repo.txt')) -split "`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ -and !$_.StartsWith('#') } | Select-Object -First 1
if (!$repoName) { throw 'launcher\src-tauri\update-repo.txt names no repository: run "scripts\Set up updates.ps1" first.' }
if (!$env:UPDATE_KEY) { throw 'The variable UPDATE_KEY has no key.' }
$page = "https://github.com/$repoName/releases/download"
$launcherEntry.url = "$page/v$version/Scuba-Private-Launcher.exe"

# --- The engine: only when it is another one ---
$before = if ($Previous -and (Test-Path -LiteralPath $Previous)) { (& $read $Previous) | ConvertFrom-Json } else { $null }
$engineEntry = if ($before) { $before.engines | Where-Object { $_.version -eq $engineVersion } | Select-Object -First 1 }
if ($engineEntry) { Write-Output "The engine is still $engineVersion." }
else {
    if (!$EngineExe) {
        $env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
        Cargo-Build $engine (Join-Path $repo 'target\engine') @('--release', '-p', 'scuba')
        $env:RUSTFLAGS = $null
        $EngineExe = Join-Path $repo 'target\engine\x86_64-pc-windows-msvc\release\scuba-engine.exe'
    }
    # SDL, Direct3D, FSR and XeSS as they came with an earlier engine of this project, by its SHA-256. Nothing of NVIDIA's.
    if (!$RuntimeZip) {
        $RuntimeZip = Join-Path $out 'runtime.zip'
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest -UseBasicParsing -Uri "$page/v2.1.10/Scuba-Private-Engine-2.0.6.zip" -OutFile $RuntimeZip
        if ((Sha $RuntimeZip) -ne '6489ee60e5347ed8edcac962b0ecafbf023e0a9ec44d58589ff57a85737657b0') { throw 'The files the engine runs with are not the ones expected.' }
    }
    $package = Join-Path $out 'engine'
    Expand-Archive -LiteralPath $RuntimeZip -DestinationPath $package
    Remove-Item -LiteralPath (Join-Path $out 'runtime.zip') -ErrorAction SilentlyContinue
    $theirs = & { try { ((& $read (Join-Path $package 'build-info.json')) | ConvertFrom-Json).shaders } catch { '' } }
    Get-ChildItem -LiteralPath $package -File | Where-Object { $_.Extension -in '.exe', '.pdb' -or $_.Name -in 'build-info.json', 'SOURCE.txt', 'LICENSE', 'NOTICE.md', 'discord-app-id.txt' } | Remove-Item -Force
    Copy-Item -LiteralPath $EngineExe -Destination (Join-Path $package 'scuba-engine.exe')
    Copy-Item -LiteralPath (Join-Path $engine 'LICENSE'), (Join-Path $engine 'NOTICE.md') -Destination $package
    Copy-Item -Path (Join-Path $engine 'packaging\licenses\*') -Destination (Join-Path $package 'licenses') -Force
    Copy-Item -LiteralPath (Join-Path $engine 'docs\upstream\CREDITS.md') -Destination (Join-Path $package 'licenses\UPSTREAM-CREDITS.md') -Force
    Copy-Item -LiteralPath (Join-Path $engine 'docs\upstream\NOTICE-previous-engine.md') -Destination (Join-Path $package 'licenses\PREVIOUS-ENGINE-NOTICE.md') -Force
    & $write (Join-Path $package 'SOURCE.txt') "Scuba Engine $engineVersion. Licence: GPL-3.0-or-later (LICENSE, NOTICE.md).`nSource: https://github.com/$repoName at the tag v$version, the engine folder.`n"
    $exeSha = Sha (Join-Path $package 'scuba-engine.exe')
    $info = [ordered]@{ project = 'scuba-engine'; version = $engineVersion; commit = "v$version"; dirty = $false; cpuTarget = 'x86-64-v3'; profile = 'release'; sha256 = $exeSha; shaders = [string]$theirs }
    & $write (Join-Path $package 'build-info.json') ($info | ConvertTo-Json)
    $name = "Scuba-Private-Engine-$engineVersion.zip"
    $zip = Join-Path $out $name
    Compress-Archive -Path (Join-Path $package '*') -DestinationPath $zip
    Remove-Item -LiteralPath $package -Recurse -Force
    $engineEntry = [ordered]@{ version = $engineVersion; tag = "v$engineVersion"; url = "$page/v$version/$name"; size = (Get-Item -LiteralPath $zip).Length; sha256 = Sha $zip; exe_sha256 = $exeSha; shaders = [string]$theirs }
}

# --- The list, signed ---
$now = [long]([DateTime]::UtcNow - [DateTime]'1970-01-01').TotalSeconds
$list = [ordered]@{ schema = 1; project = 'scuba-engine'; channel = 'stable'; serial = $now; expires = $now + 10 * 365 * 86400; launcher = $launcherEntry; engines = @($engineEntry); news = @(); links = @{} }
$file = Join-Path $out 'stable.json'
& $write $file ($list | ConvertTo-Json -Depth 6)
$openssl = (Get-Command openssl -ErrorAction SilentlyContinue | Select-Object -First 1).Source
if (!$openssl) { $openssl = Join-Path $env:ProgramFiles 'Git\usr\bin\openssl.exe' }
$key = [IO.Path]::GetTempFileName()
$raw = [IO.Path]::GetTempFileName()
try {
    & $write $key ($env:UPDATE_KEY.Trim() + "`n")
    & $openssl pkeyutl -sign -inkey $key -rawin -in $file -out $raw
    if ($LASTEXITCODE) { throw 'The list was not signed.' }
    & $write "$file.sig" ((-join ([IO.File]::ReadAllBytes($raw) | ForEach-Object { $_.ToString('x2') })) + "`n")
    # The key has to be the pair of the one the app has, or nobody could install this.
    $der = Join-Path $out 'public.der'
    & $openssl pkey -in $key -pubout -outform DER -out $der
    $public = -join ([IO.File]::ReadAllBytes($der) | Select-Object -Last 32 | ForEach-Object { $_.ToString('x2') })
    Remove-Item -LiteralPath $der
    if ((& $read (Join-Path $src 'update-keys.txt')) -notmatch $public) { throw 'UPDATE_KEY is not the pair of the key in update-keys.txt.' }
} finally { Remove-Item -LiteralPath $key, $raw -Force }
# The one to download by hand. Versions up to 2.1.3 update only to a file of the other name, so the list keeps that one.
Copy-Item -LiteralPath $launcher -Destination (Join-Path $out 'Scuba-Launcher.exe')
Get-ChildItem -LiteralPath $out | ForEach-Object { Write-Output "$($_.Name)  $($_.Length)" }
