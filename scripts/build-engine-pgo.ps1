# SPDX-License-Identifier: GPL-3.0-or-later
# The engine built with profile-guided optimisation (LLVM PGO). It changes no picture and no setting: only how the
# compiler lays out and inlines the same code. Four steps, all on the same commit:
#   1. -Mode Train : an instrumented engine that counts what runs. Slower than a normal one: never measure it.
#   2. -Mode Play  : one training session with it, named by -Scene. It plays on a copy of the player's data, so
#                    saves and settings stay as they are, and says whether the session is any good.
#                    The engine sets its counters to zero once the shaders are made and play is steady, and writes
#                    them when the game is closed normally: a crash or the Task Manager loses that session only.
#   3. -Mode Merge : joins the good sessions. Each scene weighs the same however long it was played; the start
#                    ("arranque") weighs little, but it has to be there: code that no session ran is built small
#                    and slow, and loading and shader translation would be among it.
#   4. -Mode Use   : the engine for players. -Layout also orders the program by use (lld and the ext-tsp block
#                    order). Build with and without it, and keep what scripts\pgo-compare.py finds faster.
# The training engine is for this PC only and is never packaged.
param(
    [Parameter(Mandatory)][ValidateSet('Train', 'Play', 'Merge', 'Use')][string]$Mode,
    # One word for this profile: the folder build\pgo\<Label>.
    [Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9._-]+$')][string]$Label,
    # x86-64-v3 is what players get. A processor's own name (znver3 for a Ryzen 5000) is for that PC only.
    [ValidatePattern('^[a-z0-9-]+$')][string]$CpuTarget = 'x86-64-v3',
    [switch]$AllowDirty,

    # Play: what is played in this session. fsr and xess are a few minutes with those upscalers, which run on every
    # card: players of AMD and Intel cards use them, and code no session ran is built as code nobody uses.
    [ValidateSet('arranque', 'ciudad', 'coche', 'tiroteo', 'interior', 'noche', 'menus', 'fsr', 'xess', 'libre')][string]$Scene = 'libre',
    # Play: an installed version of the engine (its DLL folders are used), and where the player's things are.
    [string]$Version,
    [string]$PlayerHome = (Join-Path $env:LOCALAPPDATA 'VIctorySuspect'),
    [ValidateSet('series-x', 'series-s')][string]$Console = 'series-x',

    # Use: accept a profile trained on an older commit of this line. LLVM leaves out the profile of every function
    # that changed since; their number is printed.
    [switch]$AncestorProfile,
    [switch]$Layout
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repo = Split-Path -Parent $PSScriptRoot
$pgo = Join-Path $repo "build\pgo\$Label"
$raw = Join-Path $pgo 'raw'
$play = Join-Path $pgo 'play'
$merged = Join-Path $pgo 'merged.profdata'
$commit = (& git -C $repo rev-parse --short=8 HEAD).Trim()

function Get-Tool([string]$name) {
    $sysroot = (& rustc --print sysroot).Trim()
    $tool = Get-ChildItem -LiteralPath (Join-Path $sysroot 'lib\rustlib') -Recurse -Filter $name -ErrorAction SilentlyContinue | Select-Object -First 1
    if (!$tool) { throw "$name not found: rustup component add llvm-tools-preview" }
    $tool.FullName
}

function Write-Stamp([string]$step) { [IO.File]::WriteAllText((Join-Path $pgo "$step.commit"), $commit) }

# What a raw file holds: the sum of all its counters, and how many functions ran.
function Get-Counts([string]$file) {
    $text = (& (Get-Tool 'llvm-profdata.exe') show --detailed-summary $file 2>&1) -join "`n"
    if ($LASTEXITCODE) { return $null }
    [pscustomobject]@{
        Total = [double]([regex]::Match($text, 'Total count: (\d+)').Groups[1].Value)
        Functions = [int]([regex]::Match($text, 'Total functions: (\d+)').Groups[1].Value)
    }
}

switch ($Mode) {
    'Train' {
        New-Item -ItemType Directory -Force $raw | Out-Null
        if (Test-Path -LiteralPath (Join-Path $pgo 'train.commit')) { throw "$pgo already has a training engine: use another -Label." }
        # More room for the values it records at indirect calls and memory copies (one per place is the default): the
        # title's calls into the engine go through tables, and those are what the compiler can then call directly.
        $built = & (Join-Path $PSScriptRoot 'build-engine.ps1') -CpuTarget $CpuTarget -AllowDirty:$AllowDirty -Tag "pgo-train-$Label" `
            -ExtraRustFlags @('-C', "profile-generate=$raw", '-C', 'llvm-args=-vp-counters-per-site=4')
        if (!$?) { throw 'build failed' }
        $folder = @($built | Where-Object { $_ -match '^BUILT=' })[-1] -replace '^BUILT=', ''
        [IO.File]::WriteAllText((Join-Path $pgo 'train.folder'), $folder)
        Write-Stamp 'train'
        Write-Output "TRAINING=$folder"
    }
    'Play' {
        $trainer = (Get-Content -LiteralPath (Join-Path $pgo 'train.folder') -Raw).Trim()
        if (!$Version) { throw '-Version: the folder of an installed engine version (for its DLL folders).' }
        if (Get-Process victory-suspect -ErrorAction SilentlyContinue) { throw 'The game is running: close it first.' }
        $config = Get-Content -LiteralPath (Join-Path $PlayerHome 'launcher\config.json') -Raw | ConvertFrom-Json
        $game = Join-Path $config.game_dir 'game_scarlett_master.exe'
        if (!(Test-Path -LiteralPath $game -PathType Leaf)) { throw "The game is not at $game" }

        # A folder of its own: the installed version's files, the training program, and copies of the player's data.
        $engine = Join-Path $play 'engine'
        $data = Join-Path $play 'data'
        if (!(Test-Path -LiteralPath $engine)) {
            New-Item -ItemType Directory -Force $engine | Out-Null
            Copy-Item -Path (Join-Path $Version '*') -Destination $engine -Recurse
        }
        Copy-Item -LiteralPath (Join-Path $trainer 'victory-suspect.exe') -Destination $engine -Force
        if (!(Test-Path -LiteralPath $data)) {
            New-Item -ItemType Directory -Force $data | Out-Null
            $from = Join-Path $PlayerHome 'data'
            if (Test-Path -LiteralPath $from) { Copy-Item -Path (Join-Path $from '*') -Destination $data -Recurse }
        }
        # The engine fills in its defaults only from a file that exists.
        $settings = Join-Path $data 'suspect.toml'
        if (!(Test-Path -LiteralPath $settings)) { [IO.File]::WriteAllText($settings, "[meta]`nconsole = `"$Console`"`n") }

        $name = "$Scene-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
        $session = Join-Path $raw $name
        New-Item -ItemType Directory -Force $session | Out-Null
        $log = Join-Path $session 'engine.log'
        $start = [Diagnostics.ProcessStartInfo]::new((Join-Path $engine 'victory-suspect.exe'))
        foreach ($a in 'run', $game, '--execute', '--console', $Console, '--config', $settings, '--progress-file', (Join-Path $session 'progress.json'), '--') { $start.ArgumentList.Add($a) }
        $start.WorkingDirectory = $engine
        $start.UseShellExecute = $false
        $start.RedirectStandardError = $true
        foreach ($k in @($start.Environment.Keys)) { if ($k -match '^(SUSPECT|VICTORY)_') { [void]$start.Environment.Remove($k) } }
        $start.Environment['SUSPECT_DATA_DIR'] = $data
        $start.Environment['SUSPECT_CACHE_DIR'] = Join-Path $play 'cache'
        $start.Environment['LLVM_PROFILE_FILE'] = Join-Path $session '%m_%p.profraw'
        # The start itself is what "arranque" trains, so that session keeps its counters from the first moment.
        if ($Scene -ne 'arranque') { $start.Environment['SUSPECT_PGO_RESET_AFTER_COMPILE'] = '1' }
        if ($Scene -in 'fsr', 'xess') { $start.Environment['SUSPECT_UPSCALER'] = $Scene }
        # Two shoot-outs ended with the card hung (0x887A0006): the log then names the command each list stopped at.
        if ($Scene -eq 'tiroteo') { $start.Environment['SUSPECT_D3D12_DRED'] = '1' }
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $p = [Diagnostics.Process]::Start($start)
        $writer = [IO.StreamWriter]::new($log)
        while ($null -ne ($line = $p.StandardError.ReadLine())) {
            $writer.WriteLine($line)
            if ($line.Contains('pgo-reset: startup')) { $writer.Flush(); Write-Host "`a>>> Listo: a partir de ahora cuenta. Escena: $Scene" -ForegroundColor Green }
        }
        $writer.Dispose()
        $p.WaitForExit()

        # A session counts only if it was closed normally and, except for the start, if the shaders were left out.
        $text = [IO.File]::ReadAllText($log)
        $files = @(Get-ChildItem -LiteralPath $session -Filter '*.profraw' | Sort-Object Length -Descending)
        $why = @()
        if (!$files) { $why += 'no counters were written (closed by force, or a crash)' }
        elseif (!(Get-Counts $files[0].FullName)) { $why += 'the counters file is damaged' }
        elseif (!(Get-Counts $files[0].FullName).Total) { $why += 'the counters are all zero' }
        if ($text -notmatch 'pgo-flush: __llvm_profile_write_file\(\) completed' -and $files) { $why += 'the game did not close normally' }
        if ($Scene -ne 'arranque' -and $text -notmatch 'pgo-reset: startup/shader compile finished') { $why += 'play never became steady, so the shaders are still in the counters: play a little longer' }
        if ($why) {
            Rename-Item -LiteralPath $session -NewName "descartada-$name"
            Write-Warning "Session not used: $($why -join '; ')."
        } else {
            $c = Get-Counts $files[0].FullName
            Write-Output ('SESSION={0} ({1:N0} min, {2:N0} functions, {3:E2} counts)' -f $name, $clock.Elapsed.TotalMinutes, $c.Functions, $c.Total)
        }
        $done = @(Get-ChildItem -LiteralPath $raw -Directory | Where-Object Name -notlike 'descartada-*' | ForEach-Object { ($_.Name -split '-')[0] } | Sort-Object -Unique)
        Write-Output "SCENES=$($done -join ', ')"
        if ('arranque' -notin $done) { Write-Warning 'Still missing: -Scene arranque (start, wait for the menu, load the game, close).' }
    }
    'Merge' {
        $tool = Get-Tool 'llvm-profdata.exe'
        $sessions = foreach ($d in Get-ChildItem -LiteralPath $raw -Directory | Where-Object Name -notlike 'descartada-*') {
            # The largest file is the game's process; helpers of the engine leave small ones that join as they are.
            $files = @(Get-ChildItem -LiteralPath $d.FullName -Filter '*.profraw' | Sort-Object Length -Descending)
            if (!$files) { continue }
            $total = ($files | ForEach-Object { (Get-Counts $_.FullName).Total } | Measure-Object -Sum).Sum
            if (!$total) { Write-Warning "$($d.Name): nothing was counted, left out."; continue }
            [pscustomobject]@{ Scene = ($d.Name -split '-')[0]; Files = $files.FullName; Total = $total }
        }
        if (!$sessions) { throw "No good session in ${raw}: play the training engine first (-Mode Play)." }
        if ('arranque' -notin $sessions.Scene) { throw 'No "arranque" session: without it loading and shader translation would be built as code nobody uses.' }
        # Every scene to the same sum. llvm-profdata takes whole weights, so all are scaled to the largest scene.
        $scenes = @($sessions | Group-Object Scene | ForEach-Object { [pscustomobject]@{ Name = $_.Name; Total = ($_.Group | Measure-Object Total -Sum).Sum; Files = @($_.Group.Files) } })
        $top = ($scenes | Where-Object Name -ne 'arranque' | Measure-Object Total -Maximum).Maximum
        if (!$top) { throw 'Only the start was played: at least one scene of play is needed.' }
        # Steps of a quarter, so that rounding does not favour the largest scene.
        $inputs = foreach ($s in $scenes) {
            $goal = if ($s.Name -eq 'arranque') { $top / 10 } else { $top }
            $weight = [int][Math]::Clamp([Math]::Round(4 * $goal / $s.Total), 1, 400)
            Write-Output ('  {0,-9} {1,2} file(s), weight {2}' -f $s.Name, $s.Files.Count, $weight) | Out-Host
            foreach ($f in $s.Files) { "--weighted-input=$weight,$f" }
        }
        & $tool merge --failure-mode=any -o $merged @inputs
        if ($LASTEXITCODE) { throw "llvm-profdata merge failed ($LASTEXITCODE)" }
        Copy-Item -LiteralPath (Join-Path $pgo 'train.commit') -Destination (Join-Path $pgo 'merge.commit')
        $c = Get-Counts $merged
        Write-Output ('PROFDATA={0} ({1:N1} MB, {2:N0} functions)' -f $merged, ((Get-Item -LiteralPath $merged).Length / 1MB), $c.Functions)
    }
    'Use' {
        if (!(Test-Path -LiteralPath $merged)) { throw "No ${merged}: run -Mode Merge first." }
        $trained = (Get-Content -LiteralPath (Join-Path $pgo 'train.commit') -Raw).Trim()
        $llvm = @('-pgo-warn-missing-function')
        if ($trained -ne $commit) {
            if (!$AncestorProfile) { throw "The profile was trained on $trained, HEAD is ${commit}: train again on this code, or pass -AncestorProfile." }
            & git -C $repo merge-base --is-ancestor $trained HEAD
            if ($LASTEXITCODE) { throw "-AncestorProfile: $trained is not an ancestor of ${commit}." }
            Write-Warning "Profile trained on $trained, used on ${commit}: functions changed since get none (counted below)."
        } else { $llvm += '-no-pgo-warn-mismatch' }
        $flags = @('-C', "profile-use=$merged")
        $tag = "pgo-$Label"
        if ($Layout) {
            # Rust's own lld; the lld-link.exe beside it is a wrapper that rustc calls with the wrong words.
            $flags += @('-C', 'linker=rust-lld')
            $llvm += '-enable-ext-tsp-block-placement'
            $tag += '-layout'
        }
        if ($CpuTarget -ne 'x86-64-v3') { $tag += "-$CpuTarget" }
        $flags += @('-C', "llvm-args=$($llvm -join ' ')")
        $built = & (Join-Path $PSScriptRoot 'build-engine.ps1') -CpuTarget $CpuTarget -AllowDirty:$AllowDirty -Tag $tag -ExtraRustFlags $flags
        if (!$?) { throw 'build failed' }
        $built | Where-Object { $_ -match '^(BUILT|SHA256)=' }
        $log = Join-Path (@($built | Where-Object { $_ -match '^BUILT=' })[-1] -replace '^BUILT=', '') 'build.log'
        # Thousands of functions without a name in the profile mean it does not fit this build and does nothing.
        Write-Output "MISSING_FUNCTIONS=$(@(Select-String -LiteralPath $log -SimpleMatch 'no profile data available for function').Count)"
        if ($AncestorProfile) { Write-Output "MISMATCHED_FUNCTIONS=$(@(Select-String -LiteralPath $log -SimpleMatch 'hash mismatch').Count)" }
        Write-Stamp 'use'
    }
}
