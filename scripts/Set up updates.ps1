# SPDX-License-Identifier: GPL-3.0-or-later
# Once, before the first release: names the GitHub repository updates come from and makes the key they are signed with.
# The public half goes into the app; the private half into a file on the desktop, for you to put on GitHub. Needs Git for
# Windows (its openssl). Installs nothing and sends nothing.
param([Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9][A-Za-z0-9-]*/[A-Za-z0-9_][A-Za-z0-9._-]*$')][string]$Repo,
    [string]$KeyFile = (Join-Path ([Environment]::GetFolderPath('Desktop')) 'scuba-update-key.pem'))
$ErrorActionPreference = 'Stop'
$src = Join-Path (Join-Path (Split-Path -Parent $PSScriptRoot) 'launcher') 'src-tauri'
$openssl = (Get-Command openssl -ErrorAction SilentlyContinue | Select-Object -First 1).Source
if (!$openssl) { $openssl = Join-Path $env:ProgramFiles 'Git\usr\bin\openssl.exe' }
if (!(Test-Path -LiteralPath $openssl)) { throw 'openssl was not found: Git for Windows brings it (https://git-scm.com).' }
if (Test-Path -LiteralPath $KeyFile) { throw "$KeyFile is there already. A new key would lock out everyone who has the app: use the one you have." }
& $openssl genpkey -algorithm ed25519 -out $KeyFile
if ($LASTEXITCODE) { throw 'The key was not made.' }
$der = [IO.Path]::GetTempFileName()
& $openssl pkey -in $KeyFile -pubout -outform DER -out $der
$public = -join ([IO.File]::ReadAllBytes($der) | Select-Object -Last 32 | ForEach-Object { $_.ToString('x2') })
Remove-Item -LiteralPath $der
[IO.File]::WriteAllText((Join-Path $src 'update-repo.txt'), "# The GitHub repository updates come from, as owner/name. Empty: the app looks for none.`n$Repo`n")
[IO.File]::WriteAllText((Join-Path $src 'update-keys.txt'), "# The public half of the key updates are signed with (scripts/Set up updates.ps1 writes it). Nothing secret here.`n$public`n")
Write-Host "Updates will come from https://github.com/$Repo" -ForegroundColor Green
Write-Host "1. Open https://github.com/$Repo/settings/secrets/actions/new"
Write-Host '   Name: UPDATE_KEY'
Write-Host "   Secret: everything in $KeyFile"
Write-Host '2. Keep that file somewhere safe and private, never in the repository. Without it you cannot send updates any more.'
Write-Host '3. Commit the two changed files, then make a release: see "Publishing an update" in README.md.'
