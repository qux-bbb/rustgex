[CmdletBinding()]
param(
    [string]$Version,
    [string]$MakeNSIS
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

if (-not $Version) {
    $cargoToml = Join-Path $root 'Cargo.toml'
    $text = [IO.File]::ReadAllText($cargoToml, [Text.Encoding]::UTF8)
    $match = [regex]::Match($text, '(?m)^version\s*=\s*"([^"]+)"')
    if (-not $match.Success) {
        throw "Could not find the workspace version in $cargoToml"
    }
    $Version = $match.Groups[1].Value
}

$releaseExe = Join-Path $root 'target\release\rustgex.exe'
if (-not (Test-Path -LiteralPath $releaseExe)) {
    throw "Release executable not found: $releaseExe. Run: cargo build --release -p rustgex-app"
}

if (-not $MakeNSIS) {
    if ($env:MAKENSIS) {
        $MakeNSIS = $env:MAKENSIS
    }
    if (-not $MakeNSIS) {
        $command = Get-Command makensis -ErrorAction SilentlyContinue
        if ($command) {
            $MakeNSIS = $command.Source
        }
    }
    if (-not $MakeNSIS) {
        $candidates = @(
            "$env:ProgramFiles(x86)\NSIS\makensis.exe",
            "$env:ProgramFiles\NSIS\makensis.exe"
        )
        foreach ($candidate in $candidates) {
            if ($candidate -and (Test-Path -LiteralPath $candidate)) {
                $MakeNSIS = $candidate
                break
            }
        }
    }
}
if (-not $MakeNSIS) {
    throw 'makensis.exe not found. Install NSIS 3 or pass -MakeNSIS <path>.'
}

$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Path $dist -Force | Out-Null
$nsi = Join-Path $PSScriptRoot 'rustgex.nsi'

$previousPreference = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
try {
    & $MakeNSIS "/DAPP_VERSION=$Version" $nsi
    $exitCode = $LASTEXITCODE
} finally {
    $ErrorActionPreference = $previousPreference
}
if ($exitCode -ne 0) {
    throw "makensis failed with exit code $exitCode"
}

$installerName = "Rustgex-v$Version-windows-x64-setup.exe"
$installer = Join-Path $dist $installerName
if (-not (Test-Path -LiteralPath $installer)) {
    throw "Expected installer not found: $installer"
}

$hash = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash.ToLowerInvariant()
$shaPath = Join-Path $dist "Rustgex-v$Version-windows-x64-setup.sha256"
$shaLine = "$hash  $installerName`n"
[IO.File]::WriteAllText($shaPath, $shaLine, (New-Object Text.UTF8Encoding($false)))

Write-Output "Installer: $installer"
Write-Output "SHA256:    $hash"
Write-Output "Checksum:  $shaPath"
