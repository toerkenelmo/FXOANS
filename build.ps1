# Builds the programs and dist\FX-OANS-Setup-<version>.exe.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$version = [regex]::Match((Get-Content src\bin\fx-oans\app.rs -Raw), 'APP_VERSION: &str = "([^"]+)"').Groups[1].Value
cargo build --release --bin fx-oans
if ($LASTEXITCODE) { exit $LASTEXITCODE }
# Stage the packages into dist\packages and obfuscate our own OANS JavaScript there.
& "$PSScriptRoot\installer\protect-js.ps1"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 is not installed.' }
& $iscc "/DAppVersion=$version" /Q installer\fx-oans.iss
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Get-Item "dist\FX-OANS-Setup-$version.exe"
