# SPDX-License-Identifier: GPL-3.0-or-later
# What an engine says it keeps its translated shaders under. With another key none of the shaders a player has can be
# used, and making them takes half an hour. With the same key most can, but not surely all: parts of the translator
# and of the pipelines are not in it. check-shader-reuse.ps1 tries it.
#   scripts\shader-key.ps1 -Engine <folder with victory-suspect.exe and D3D12\>
# The engine says it itself (`shader-cert manifest`), with no game and no cache. The key also holds what the graphics
# card can do (`host`): only keys taken on the same PC are compared.
param([Parameter(Mandatory)][string]$Engine)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$exe = Join-Path (Resolve-Path -LiteralPath $Engine).ProviderPath 'victory-suspect.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Not found: $exe" }
$work = Join-Path ([IO.Path]::GetTempPath()) "suspect-shader-key-$([guid]::NewGuid())"
New-Item -ItemType Directory -Force (Join-Path $work 'none'), (Join-Path $work 'cache'), (Join-Path $work 'data') | Out-Null
try {
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    foreach ($a in 'shader-cert', 'manifest', '--cache-dir', "$work\cache", '--containers-dir', "$work\none", '--out', "$work\manifest.vicman") { $start.ArgumentList.Add($a) }
    $start.WorkingDirectory = $work
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    # The engine's own defaults, and nothing of the player's folders.
    foreach ($k in @($start.Environment.Keys)) { if ($k -match '^(SUSPECT|VICTORY)_') { [void]$start.Environment.Remove($k) } }
    $start.Environment['SUSPECT_DATA_DIR'] = "$work\data"
    $start.Environment['SUSPECT_CACHE_DIR'] = "$work\cache"
    $p = [Diagnostics.Process]::Start($start)
    $out, $err = $p.StandardOutput.ReadToEndAsync(), $p.StandardError.ReadToEndAsync()
    if (!$p.WaitForExit(120000)) { $p.Kill($true); throw 'The engine did not answer in two minutes' }
    $said = [regex]::Match($out.Result, 'shader-cert manifest: build=([0-9a-f]{64}) host_profile=([0-9a-f]{64})')
    if ($p.ExitCode -or !$said.Success) { throw "The engine did not say its shader key ($($p.ExitCode)): $($err.Result)" }
    [pscustomobject]@{ shaders = $said.Groups[1].Value; host = $said.Groups[2].Value }
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force
}
