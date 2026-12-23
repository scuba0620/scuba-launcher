# SPDX-License-Identifier: GPL-3.0-or-later
# Says whether a build (its build-info.json, from build-engine.ps1 or build-launcher.ps1) holds
# the given commits: made from a clean tree whose commit has each one as an ancestor.
#   scripts\check-build.ps1 -BuildInfo build\engine\<folder>\build-info.json -Needs 856aa73,b213cc5
param(
    [Parameter(Mandatory)][string]$BuildInfo,
    [Parameter(Mandatory)][string[]]$Needs
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$info = Get-Content -LiteralPath $BuildInfo -Raw | ConvertFrom-Json
$ok = $true
"build: $($info.project) $($info.version), commit $($info.commit), dirty $($info.dirty)"
if ($info.dirty) {
    'NOT CLEAN: made with uncommitted changes, so what it holds is not only its commit.'
    $ok = $false
}
foreach ($need in $Needs) {
    & git -C $repo merge-base --is-ancestor $need $info.commit 2>$null
    $has = $LASTEXITCODE -eq 0
    $subject = (& git -C $repo log -1 --format=%s $need 2>$null)
    '{0} {1} {2}' -f ($(if ($has) { 'has    ' } else { 'MISSING' })), $need, $subject
    if (-not $has) { $ok = $false }
}
if (-not $ok) { exit 1 }
