# Builds the app for another processor and adds its setup and zip to dist.
# The pages (frontend/dist) have to be there, and x64 has to be packed already.
param([Parameter(Mandatory = $true)][ValidateSet('x86', 'arm64')][string]$Arch, [Parameter(Mandatory = $true)][string]$Version)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
$target = @{ x86 = 'i686-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Arch]

function Invoke-Step([scriptblock]$step) {
  & $step
  if ($LASTEXITCODE -ne 0) { throw "Failed with ${LASTEXITCODE}: $step" }
}

Invoke-Step { cargo build --release --locked --target $target -p smooth-shell --manifest-path vendor/smooth/Cargo.toml }
Invoke-Step { cargo build --release --locked --target $target --features custom-protocol }
Invoke-Step { cargo build --release --locked --target $target -p utility-updater -p utility-uninstaller }
& (Join-Path $PSScriptRoot 'package-release.ps1') -Version $Version -Arch $Arch
