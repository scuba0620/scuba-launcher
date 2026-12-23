# SPDX-License-Identifier: GPL-3.0-or-later
# Joins lists of drawn pipelines (the owner's and those of the PGO training) into the list the engine ships, so that
# a new player's first game prepares first what is really drawn. A list is keys only: 32 hexadecimal digits a line,
# hashes of a pipeline's description. Anything else is refused, and the caches beside the lists are never opened.
#   scripts\merge-pipeline-seeds.ps1                      the player's pipelines folders and every build\pgo\*\play\cache
#   scripts\merge-pipeline-seeds.ps1 -From <folder>, ...  these pipelines folders instead
#   -DryRun                                               only says what would change
# The join is the engine's own command, `victory-suspect.exe catalog merge` (-Engine, or the newest of build\engine),
# checked here against a second count. Then commit the two lists and seed_pipelines.rs, and run the tests of
# suspect-game.
param(
    # Folders with drawn-pipelines.txt and quad-pipelines.txt. They are only read.
    [string[]]$From,
    # The program that joins them. It is started without a game.
    [string]$Engine,
    # Where the engine's source is: another copy, for tests.
    [string]$Repo = (Split-Path -Parent $PSScriptRoot),
    # Each pipeline of the list is kept in memory on every player's PC, so a list that grows out of hand is refused.
    [ValidateRange(1, 100000)][int]$Most = 12000,
    [switch]$DryRun
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$seeds = Join-Path $Repo 'engine\crates\suspect-game\src\seed_pipelines'
$source = Join-Path $Repo 'engine\crates\suspect-game\src\seed_pipelines.rs'
$build = 'b99f876b74d4a77f'  # game build 1.0.2.1
$kinds = [ordered]@{ drawn = 'drawn-pipelines.txt'; quad = 'quad-pipelines.txt' }

# The keys of a list, or an error that names the line. A run cut short leaves a last line that is not whole: that one
# is left out, as the engine does.
function Read-Keys([string]$path) {
    $keys = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    if ((Get-Item -LiteralPath $path).Length -gt 32MB) { throw "Refused: $path is too long for a list of keys" }
    $lines = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($path)).Split("`n")
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $line = $lines[$i]
        if ($line -cmatch '\A[0-9a-f]{32}\z') { [void]$keys.Add($line); continue }
        if ($i -eq $lines.Count - 1 -and $line -cmatch '\A[0-9a-fA-F]{0,31}\z') { continue }
        throw "Refused: line $($i + 1) of $path is not a key (32 hexadecimal digits in lower case)"
    }
    , $keys
}

if (!$From) {
    $From = @(
        # The launcher gives the engines up to 2.0.0-beta the first folder, and the later ones the second.
        Join-Path $env:LOCALAPPDATA 'VIctorySuspect\suspect-cache\pipelines'
        Join-Path $env:LOCALAPPDATA 'VIctorySuspect\suspect-cache-2\pipelines'
        Get-ChildItem -Path (Join-Path $Repo 'build\pgo\*\play\cache\pipelines') -Directory -ErrorAction Ignore | ForEach-Object FullName
    ) | Where-Object { Test-Path -LiteralPath (Join-Path $_ $kinds.drawn) }
    if (!$From) { throw 'No list found: play once with this engine, or give -From <pipelines folder>.' }
}
if (!$Engine) {
    $Engine = Get-ChildItem -Path (Join-Path $Repo 'build\engine\*\victory-suspect.exe') -ErrorAction Ignore |
        Where-Object { $_.FullName -notmatch 'pgo-train' } | Sort-Object LastWriteTime -Descending | Select-Object -First 1 -ExpandProperty FullName
    if (!$Engine) { throw 'No engine in build\engine: give -Engine <victory-suspect.exe>.' }
}

$before = @{}; $all = @{}
foreach ($kind in $kinds.Keys) {
    $before[$kind] = Read-Keys (Join-Path $seeds "$kind-$build.txt")
    $all[$kind] = [Collections.Generic.HashSet[string]]::new($before[$kind], [StringComparer]::Ordinal)
}
# The engine gets copies with nothing but the two lists: beside the player's there is shader code of the game.
$work = Join-Path ([IO.Path]::GetTempPath()) "suspect-seeds-$PID"
New-Item -ItemType Directory $work | Out-Null
try {
    $inputs = @()
    foreach ($folder in @($seeds) + $From) {
        $into = Join-Path $work "in-$($inputs.Count)"
        New-Item -ItemType Directory $into | Out-Null
        $said = @()
        foreach ($kind in $kinds.Keys) {
            $path = if ($folder -eq $seeds) { Join-Path $seeds "$kind-$build.txt" } else { Join-Path $folder $kinds[$kind] }
            if (!(Test-Path -LiteralPath $path -PathType Leaf)) {
                if ($kind -eq 'drawn') { throw "No $($kinds.drawn) in $folder" }
                continue
            }
            $keys = Read-Keys $path
            if ($kind -eq 'drawn' -and $keys.Count -ge 500) {
                # Lists of the same game and the same way of making keys share much. One that shares nothing is of
                # another build or an older engine, and its keys would be dead weight for everybody.
                $shared = @($keys | Where-Object { $before.drawn.Contains($_) }).Count
                if ($shared -lt $before.drawn.Count / 10) { throw "Refused: $path shares only $shared keys with the engine's list: it is of another build of the game or of another engine" }
            }
            $new = @($keys | Where-Object { !$all[$kind].Contains($_) }).Count
            $all[$kind].UnionWith($keys)
            $said += "$($keys.Count) $kind ($new new)"
            [IO.File]::WriteAllText((Join-Path $into $kinds[$kind]), ((@($keys) -join "`n") + "`n"))
        }
        if ($folder -ne $seeds) { Write-Output "FROM=$folder`: $($said -join ', ')" }
        $inputs += $into
    }
    # A pipeline with a quad variant was drawn: the engine's test holds the lists to that.
    $all.drawn.UnionWith($all.quad)
    [IO.File]::AppendAllText((Join-Path $inputs[0] $kinds.drawn), ((@($all.quad) -join "`n") + "`n"))

    $out = Join-Path $work 'out'
    $said = & $Engine catalog merge --out $out @inputs 2>&1
    if ($LASTEXITCODE) { throw "catalog merge failed ($LASTEXITCODE): $(@($said)[-1])" }
    $text = @{}
    foreach ($kind in $kinds.Keys) {
        $keys = Read-Keys (Join-Path $out $kinds[$kind])
        if (!$keys.SetEquals($all[$kind])) { throw "The engine's $kind list has $($keys.Count) keys and $($all[$kind].Count) were expected" }
        $sorted = [string[]]@($keys); [Array]::Sort($sorted, [StringComparer]::Ordinal)
        $text[$kind] = ($sorted -join "`n") + "`n"
        if ([IO.File]::ReadAllText((Join-Path $out $kinds[$kind])) -cne $text[$kind]) { throw "The engine's $kind list is not in order" }
        Write-Output "$($kind.ToUpperInvariant())=$($before[$kind].Count) -> $($keys.Count)"
    }
    if ($all.drawn.Count -gt $Most) { throw "Refused: $($all.drawn.Count) pipelines are more than -Most $Most" }

    # The numbers the test beside the lists expects.
    $rs = [IO.File]::ReadAllText($source)
    $count = [regex]'\(drawn\.len\(\), quads\.len\(\)\), \((\d+), (\d+)\)\)'
    $found = $count.Matches($rs)
    if ($found.Count -ne 1 -or [int]$found[0].Groups[1].Value -ne $before.drawn.Count -or [int]$found[0].Groups[2].Value -ne $before.quad.Count) {
        throw "$source does not hold the numbers of the lists there are ($($before.drawn.Count), $($before.quad.Count)): look at its test"
    }
    if ($DryRun) { Write-Output 'Nothing written (-DryRun).'; return }
    foreach ($kind in $kinds.Keys) { [IO.File]::WriteAllText((Join-Path $seeds "$kind-$build.txt"), $text[$kind]) }
    [IO.File]::WriteAllText($source, $count.Replace($rs, "(drawn.len(), quads.len()), ($($all.drawn.Count), $($all.quad.Count)))"))
    Write-Output 'Written. Next: cargo test -p suspect-game seed_pipelines, and commit.'
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force
}