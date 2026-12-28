# Runs the tests, builds the app and copies it to test\PkgMngr_v<next version>-dev-<n>.exe.
# Older builds are kept; an existing exe is never overwritten.
# Usage:  .\build-test.ps1            tests + build
#         .\build-test.ps1 -NoTests   build only
param([switch]$NoTests)
$ErrorActionPreference = 'Continue'  # cargo writes progress to stderr; failures are caught by $LASTEXITCODE
Set-Location $PSScriptRoot
. .\scripts\env.ps1

if (-not $NoTests) {
    cargo test --workspace
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }
}

New-Item -ItemType Directory -Force test | Out-Null
$counter = 'test\build_number.txt'
$n = if (Test-Path $counter) { [int](Get-Content $counter) + 1 } else { 1 }
# A test build is of the release after the newest stable tag, as in scripts\next-version.sh.
$patch = @(git tag -l 'v0.0.*' | Where-Object { $_ -match '^v0\.0\.\d+$' } | ForEach-Object { [int]($_ -split '\.')[2] }) + 0 | Measure-Object -Maximum
$base = "0.0.$([int]$patch.Maximum + 1)"
while (@(Get-Item "test\PkgMngr*_v$base-dev-$n.exe" -ErrorAction SilentlyContinue).Count) { $n++ }
$env:PKGMNGR_VERSION = "$base-dev-$n"  # shown on the About page
cargo build --release -p pkgmngr
Remove-Item env:PKGMNGR_VERSION
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$out = "test\PkgMngr_v$base-dev-$n.exe"
Copy-Item target\release\pkgmngr.exe $out -ErrorAction Stop
$n | Set-Content $counter
Write-Host "Built $out ($([math]::Round((Get-Item $out).Length / 1MB, 1)) MB)"
