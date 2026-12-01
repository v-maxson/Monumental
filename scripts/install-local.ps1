# Builds the release programs and installs them into a Monumental folder for testing.
# The installed release is backed up once, to <Dest>\backup-original (never overwritten).
#   scripts\install-local.ps1 <folder>            build and install
#   scripts\install-local.ps1 <folder> -NoBuild   install the last build
#   scripts\install-local.ps1 <folder> -Restore   put the backed-up release back
param(
	[Parameter(Mandatory)] [string]$Dest,
	[switch]$NoBuild,
	[switch]$Restore
)
$root = Split-Path -Parent $PSScriptRoot
$backup = Join-Path $Dest 'backup-original'
# Installed name -> build output name.
$programs = [ordered]@{ 'monumental.exe' = 'dsport.exe'; 'monumental-launcher.exe' = 'monumental-launcher.exe' }

if (-not (Test-Path -LiteralPath (Join-Path $Dest 'monumental.exe'))) {
	throw "No monumental.exe in '$Dest'"
}
if (Get-Process -Name 'monumental', 'monumental-launcher' -ErrorAction SilentlyContinue) {
	throw 'Monumental or its launcher is running: close it first'
}

if ($Restore) {
	foreach ($f in $programs.Keys) {
		Copy-Item -LiteralPath (Join-Path $backup $f) -Destination (Join-Path $Dest $f) -Force
	}
	Write-Host "Restored the release from $backup"
	exit 0
}

# (Before ErrorActionPreference=Stop: cargo writes its progress to stderr, which Windows
# PowerShell turns into error records; the exit code tells whether the build failed.)
if (-not $NoBuild) {
	& (Join-Path $PSScriptRoot 'cargo.ps1') build --release
	if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
}
$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $backup)) {
	New-Item -ItemType Directory -Path $backup | Out-Null
	foreach ($f in $programs.Keys) {
		Copy-Item -LiteralPath (Join-Path $Dest $f) -Destination (Join-Path $backup $f)
	}
	Write-Host "Backed up the installed release to $backup"
}

$bin = Join-Path $root 'target\release'
foreach ($f in $programs.Keys) {
	Copy-Item -LiteralPath (Join-Path $bin $programs[$f]) -Destination (Join-Path $Dest $f) -Force
}
$commit = git -C $root log -1 --format='%h %s'
Write-Host "Installed the build of $commit into $Dest"
