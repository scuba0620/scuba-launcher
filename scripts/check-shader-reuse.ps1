# SPDX-License-Identifier: GPL-3.0-or-later
# Tries an engine on a copy of a cache that another one made, as a player's update does, and says what it could use.
#   scripts\check-shader-reuse.ps1 -Engine <folder of the new engine> -Cache <suspect-cache-2 of the last version>
# Without the game: the engine's own `precompile` makes the pipelines of that cache, some minutes of work when they
# are there. It has to find every translation, and to keep no new pipeline. Ends with 1 when it does not.
param(
    [Parameter(Mandatory)][string]$Engine,
    # Only read: the engine works on a copy, which goes at the end.
    [Parameter(Mandatory)][string]$Cache,
    # Only the first ones, for a quick look. 0: all, which is what tells.
    [ValidateRange(0, 1000000)][int]$Limit = 0,
    [ValidateRange(1, 240)][int]$Minutes = 40,
    # Where the copy goes: 3 GB for a cache with everything in it.
    [string]$Work = ([IO.Path]::GetTempPath())
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$exe = Join-Path (Resolve-Path -LiteralPath $Engine).ProviderPath 'victory-suspect.exe'
$from = (Resolve-Path -LiteralPath $Cache).ProviderPath
foreach ($f in $exe, "$from\pipelines\created-pipelines.bin", "$from\shaders\shaders.data") { if (!(Test-Path -LiteralPath $f -PathType Leaf)) { throw "Not found: $f" } }
if (Get-Process victory-suspect -ErrorAction SilentlyContinue) { throw 'The engine is running: close it first.' }
$copy = Join-Path $Work "suspect-reuse-$([guid]::NewGuid())"
try {
    foreach ($part in 'pipelines', 'shaders') {
        & robocopy "$from\$part" "$copy\$part" /E /MT:8 /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
        if ($LASTEXITCODE -ge 8) { throw "robocopy failed ($LASTEXITCODE)" }
    }
    New-Item -ItemType Directory -Force "$copy\data" | Out-Null
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    foreach ($a in 'precompile', '--cache-dir', $copy, '--procs', '2', '--threads', '4') { $start.ArgumentList.Add($a) }
    if ($Limit) { $start.ArgumentList.Add('--limit'); $start.ArgumentList.Add("$Limit") }
    $start.WorkingDirectory = $copy
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($k in @($start.Environment.Keys)) { if ($k -match '^(SUSPECT|VICTORY)_') { [void]$start.Environment.Remove($k) } }
    $start.Environment['SUSPECT_DATA_DIR'] = "$copy\data"
    $start.Environment['SUSPECT_CACHE_DIR'] = $copy
    $p = [Diagnostics.Process]::Start($start)
    $out, $err = $p.StandardOutput.ReadToEndAsync(), $p.StandardError.ReadToEndAsync()
    # An engine that has to make them all needs much longer: that is an answer too.
    $ended = $p.WaitForExit($Minutes * 60000)
    if (!$ended) { $p.Kill($true); $p.WaitForExit() }
    $text = $out.Result + $err.Result
    if ($ended -and $p.ExitCode) { throw "The engine failed ($($p.ExitCode)): $($err.Result)" }
    $shaders = [regex]::Match($text, 'shader cache: flushed.* hits=(\d+) misses=(\d+)')
    $made = [regex]::Match($text, 'precompile: compiled=(\d+) made=(\d+) skipped_warm=(\d+)')
    # Each pipeline leaves a note that it was made; one that was not in the cache leaves itself as well.
    $kept = ([regex]::Matches($text, 'merged \d+ worker shards with (\d+) records') | ForEach-Object { [int]$_.Groups[1].Value } | Measure-Object -Sum).Sum
    if (!$ended) { Write-Output "It did not finish in $Minutes minutes"; Write-Output 'REUSE=no'; exit 1 }
    if (!$made.Success) { throw "The engine did not say what it made: $($err.Result)" }
    # Every pipeline tried had the engine's own note already: it did not even open the shaders.
    $warm = ![int]$made.Groups[1].Value -and [int]$made.Groups[3].Value
    if (!$warm -and !$shaders.Success) { throw "The engine did not say what it found: $($err.Result)" }
    $hits, $misses = if ($warm) { 0, 0 } else { [int]$shaders.Groups[1].Value, [int]$shaders.Groups[2].Value }
    if (!$warm) {
        $workers = [regex]::Match($text, 'workers found (\d+) shader translations in their copies and translated (\d+) themselves')
        if (!$workers.Success) { throw 'No worker cache counters' }
        $misses += [int]$workers.Groups[2].Value
    }
    $new = [Math]::Max(0, [int]$kept - [int]$made.Groups[2].Value)
    Write-Output "SHADERS_FOUND=$hits"
    Write-Output "SHADERS_TRANSLATED=$misses"
    Write-Output "PIPELINES_TRIED=$([int]$made.Groups[1].Value + [int]$made.Groups[3].Value)"
    Write-Output "PIPELINES_NEW=$new"
    if (($hits -or $warm) -and !$misses -and !$new) { Write-Output 'REUSE=yes'; exit 0 }
    Write-Output 'REUSE=no'
    exit 1
} finally {
    if (Test-Path -LiteralPath $copy) { Remove-Item -LiteralPath $copy -Recurse -Force }
}
