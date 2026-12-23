# SPDX-License-Identifier: GPL-3.0-or-later
# Makes VIctory-Suspect-Engine-<version>.zip and SHA256SUMS.txt from a build-engine.ps1 folder, into
# dist\engine\v<version>\ (or -Folder: an earlier package of the same version stays; or -OutDirectory, any
# other folder). Third-party runtime files are taken from -RuntimeDlls and checked against pinned SHA-256s.
# The mod menu is not in it: the launcher brings VISE's (shared\payload). Builds nothing and publishes nothing.
param(
    [Parameter(Mandatory)][string]$Artifact,
    # The same engine built with -CpuTarget znver5: it goes along as victory-suspect-znver5.exe, and the launcher
    # plays it on AMD's Zen 5 (Ryzen 9000).
    [string]$ArtifactZen5,
    # A folder with D3D12\D3D12Core.dll, SDL3.dll, fsr\ and xess\ (see engine\packaging\licenses\THIRD-PARTY.txt).
    [Parameter(Mandatory)][string]$RuntimeDlls,
    [ValidatePattern('^[A-Za-z0-9.-]+$')][string]$Folder,
    # Where the package goes instead of dist\engine\<folder>, such as a test folder outside the repository.
    [string]$OutDirectory,
    # The suspect-cache-2 of a PC that played the engine published last (see "The shaders players have" below).
    [string]$LastCache,
    # Meant: players make their shaders again with this engine.
    [switch]$NewShaders,
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.IO.Compression.FileSystem
$repo = Split-Path -Parent $PSScriptRoot
$engine = Join-Path $repo 'engine'
$pinned = [ordered]@{
    'D3D12\D3D12Core.dll' = '70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0'
    'SDL3.dll' = '6cffcf8abea2d0368ac7685e1e9bdf02a4f8d02bc33f623801f5898de70c9aa1'
    # The upscaler of NVIDIA cards without DLSS (GTX 16) and of a PC without NVIDIA's DLSS files.
    'fsr\amd_fidelityfx_loader_dx12.dll' = 'e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb'
    'fsr\amd_fidelityfx_upscaler_dx12.dll' = 'aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace'
    # FSR frame generation (2x) on every card, NVIDIA's DLSS frame generation aside: same SDK build 4555.
    'fsr\amd_fidelityfx_framegeneration_dx12.dll' = 'e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6'
    # Intel XeSS SDK 3.0.2: upscaling on every card, frame generation and its latency library.
    'xess\libxess.dll' = '251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7'
    'xess\libxess_fg.dll' = 'ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27'
    'xess\libxell.dll' = 'd2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7'
}
function Get-Sha256([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }

$info = Get-Content -LiteralPath (Join-Path $Artifact 'build-info.json') -Raw | ConvertFrom-Json
$exe = Join-Path $Artifact 'victory-suspect.exe'
if ($info.project -ne 'victory-suspect') { throw 'Not a VIctory Suspect build' }
if ($info.sha256 -ne (Get-Sha256 $exe)) { throw 'victory-suspect.exe does not match its build-info.json' }
if ($info.dirty) {
    if ($info.version -notmatch '-') { throw 'A release is not packaged from a tree with uncommitted changes.' }
    Write-Warning 'Built from a tree with uncommitted changes.'
}

$zen5 = $null
if ($ArtifactZen5) {
    $zen5 = Get-Content -LiteralPath (Join-Path $ArtifactZen5 'build-info.json') -Raw | ConvertFrom-Json
    $zen5Exe = Join-Path $ArtifactZen5 'victory-suspect.exe'
    if ($zen5.sha256 -ne (Get-Sha256 $zen5Exe)) { throw 'The program for Zen 5 does not match its build-info.json' }
    if ($zen5.cpuTarget -ne 'znver5' -or $info.cpuTarget -ne 'x86-64-v3') { throw "-Artifact is for x86-64-v3 and -ArtifactZen5 for znver5, not $($info.cpuTarget) and $($zen5.cpuTarget)" }
    foreach ($k in 'project', 'version', 'commit', 'dirty', 'profile') { if ($zen5.$k -ne $info.$k) { throw "The two programs are not the same engine: $k is $($info.$k) and $($zen5.$k)" } }
}

if ($OutDirectory -and $Folder) { throw '-Folder and -OutDirectory both name the folder: give one' }
$out = if ($OutDirectory) { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutDirectory) } else { Join-Path $repo "dist\engine\$(if ($Folder) { $Folder } else { "v$($info.version)" })" }
$package = Join-Path $out 'package'
if (Test-Path -LiteralPath $package) {
    if (!$Force) { throw "$package exists (-Force makes it again)" }
    Remove-Item -LiteralPath $package -Recurse -Force
}
New-Item -ItemType Directory -Force $package | Out-Null
Copy-Item -LiteralPath $exe, (Join-Path $Artifact 'build-info.json') -Destination $package
if ($zen5) { Copy-Item -LiteralPath $zen5Exe -Destination (Join-Path $package 'victory-suspect-znver5.exe') }
foreach ($rel in $pinned.Keys) {
    $from = Join-Path $RuntimeDlls $rel
    if (!(Test-Path -LiteralPath $from -PathType Leaf)) { throw "Missing: $from" }
    $sha = Get-Sha256 $from
    if ($sha -ne $pinned[$rel]) { throw "$rel SHA-256 $sha is not the pinned $($pinned[$rel])" }
    $to = Join-Path $package $rel
    New-Item -ItemType Directory -Force (Split-Path -Parent $to) | Out-Null
    Copy-Item -LiteralPath $from -Destination $to
}
# discord-app-id.txt: the public id under which Discord shows what is played (the engine's discord.rs reads it).
Copy-Item -LiteralPath (Join-Path $engine 'LICENSE'), (Join-Path $engine 'NOTICE.md'), (Join-Path $engine 'packaging\discord-app-id.txt') -Destination $package
Copy-Item -Recurse -LiteralPath (Join-Path $engine 'packaging\licenses') -Destination $package
# The credits of the programs this engine comes from, word for word (NOTICE.md names them).
Copy-Item -LiteralPath (Join-Path $engine 'docs\upstream\CREDITS.md') -Destination (Join-Path $package 'licenses\UPSTREAM-CREDITS.md')
Copy-Item -LiteralPath (Join-Path $engine 'docs\upstream\NOTICE-previous-engine.md') -Destination (Join-Path $package 'licenses\PREVIOUS-ENGINE-NOTICE.md')
$thirdParty = Join-Path $package 'licenses\THIRD-PARTY.txt'
# GPL-3.0, section 6: where the source of exactly this program is.
[IO.File]::WriteAllText((Join-Path $package 'SOURCE.txt'), @"
VIctory Suspect $($info.version), commit $($info.commit)$(if ($info.dirty) { ' (with local changes: a test build, not for distribution)' })
Licence: GPL-3.0-or-later (LICENSE, NOTICE.md).
Source: the engine folder of the VIctory Suspect repository at that commit. Whoever gives you this
program has to give you that source as well (GPL-3.0, section 6).
"@)
# The shaders players have. Before an update the launcher tells them whether theirs serve on, by a word: an engine
# that goes on with the shaders of the one published before it has the same word, any other a new one.
# scripts\shader-words.json has the engines published, the last one at the end. What the engine says of
# itself (shader-key.ps1) tells a change at once, but not every change: only the cache of the last one, tried here
# (check-shader-reuse.ps1), gives the same word.
$key = & (Join-Path $PSScriptRoot 'shader-key.ps1') -Engine $package
$last = @(Get-Content -LiteralPath (Join-Path $PSScriptRoot 'shader-words.json') -Raw | ConvertFrom-Json -AsHashtable) | Where-Object { $_ -and $_.version -ne $info.version } | Select-Object -Last 1
$own = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes("$($info.version) $($key.shaders)"))).ToLowerInvariant()
if (!$last) { $word, $shaders = $own, 'the first engine with a word' }
else {
    $tried = $null
    if ($key.host -eq $last.host -and $key.shaders -ne $last.key) { $why = 'its translator is another' }
    elseif (!$LastCache) { $why = "-LastCache was not given: the suspect-cache-2 of a PC that played $($last.version), to try it with" }
    else {
        $tried = @(& (Join-Path $PSScriptRoot 'check-shader-reuse.ps1') -Engine $package -Cache $LastCache)
        $tried | ForEach-Object { Write-Host "  $_" }
        $why = "tried with $LastCache, it could not use all of it"
    }
    if ($tried -and $tried[-1] -eq 'REUSE=yes') { $word, $shaders = $last.shaders, "tried: players of $($last.version) keep theirs" }
    elseif ($NewShaders) { $word, $shaders = $own, "players of $($last.version) make theirs again: $why" }
    else { throw "With this engine the players of $($last.version) would make their shaders again, half an hour or more ($why). If that is meant, -NewShaders." }
}
$infoFile = Join-Path $package 'build-info.json'
$all = Get-Content -LiteralPath $infoFile -Raw | ConvertFrom-Json -AsHashtable -DateKind String
$all['shaders'] = $word
if ($zen5) { $all['znver5_sha256'] = $zen5.sha256 }
[IO.File]::WriteAllText($infoFile, ($all | ConvertTo-Json))
$files = @(Get-ChildItem -LiteralPath $package -Recurse -File)
$banned = $files | Where-Object { $_.Name -match '^(nvngx_|sl\.|d3d12SDKLayers|game_)|\.(pdb|log|dmp|rpf|ps1|cmd)$' }
if ($banned) { throw "Must not ship: $($banned.Name -join ', ')" }
# The engine loads every .asi and .dll of its mods folder: the package brings none.
if (Test-Path -LiteralPath (Join-Path $package 'mods')) { throw 'Must not ship: a mods folder' }
$thirdPartyText = [IO.File]::ReadAllText($thirdParty)
foreach ($m in [regex]::Matches($thirdPartyText, '[A-Za-z0-9.-]+-(?:LICENSE|license|NOTICE|files)\.(?:txt|md)')) {
    if (!(Test-Path -LiteralPath (Join-Path $package "licenses\$($m.Value)") -PathType Leaf)) { throw "THIRD-PARTY.txt names $($m.Value), not in the package" }
}
$zip = Join-Path $out "VIctory-Suspect-Engine-$($info.version).zip"
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
[IO.Compression.ZipFile]::CreateFromDirectory($package, $zip, [IO.Compression.CompressionLevel]::Optimal, $false)
$sha = Get-Sha256 $zip
$sums = "$sha  $(Split-Path -Leaf $zip)`n$($info.sha256)  victory-suspect.exe`n"
if ($zen5) { $sums += "$($zen5.sha256)  victory-suspect-znver5.exe`n" }
[IO.File]::WriteAllText((Join-Path $out 'SHA256SUMS.txt'), $sums)
Write-Output "FILES=$($files.Count)"
Write-Output "ZIP=$zip"
Write-Output "SIZE=$((Get-Item -LiteralPath $zip).Length)"
Write-Output "SHA256=$sha"
# `shaders` of the engine's entry in engine-release.json and in the signed manifest; once it is published, the
# line goes at the end of scripts\shader-words.json.
Write-Output "SHADERS=$word ($shaders)"
Write-Output "SHADER_WORDS=$([ordered]@{ version = $info.version; shaders = $word; key = $key.shaders; host = $key.host } | ConvertTo-Json -Compress)"
