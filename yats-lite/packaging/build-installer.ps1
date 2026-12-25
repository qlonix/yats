param([string]$Version)
$ErrorActionPreference = 'Stop'

if (!$Version) {
    $manifest = Get-Content "$PSScriptRoot/../Cargo.toml" -Raw
    if ($manifest -notmatch '(?m)^version\s*=\s*"([^"]+)"') {
        throw 'Missing package version in Cargo.toml'
    }
    $Version = $Matches[1]
}

$makensis = "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
if (!(Test-Path $makensis)) {
    choco install nsis -y
    if ($LASTEXITCODE) { throw 'NSIS installation failed' }
}

$output = "$PSScriptRoot\..\target\release\YATS_${Version}_light_x64-setup.exe"
& $makensis "/DVERSION=$Version" "/DOUTFILE=$output" "$PSScriptRoot\yats-lite.nsi"
if ($LASTEXITCODE) { throw 'NSIS build failed' }
