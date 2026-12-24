param([switch]$UseExistingBuild)

$ErrorActionPreference = 'Stop'
$uninstallKey = 'Software/Microsoft/Windows/CurrentVersion/Uninstall/{B34CFEDD-3263-436E-AE18-FAFB2E68772B}_is1'
$installation = Get-ItemProperty -LiteralPath "HKCU:/$uninstallKey" -ErrorAction SilentlyContinue
if (-not $installation.InstallLocation) {
    throw 'No current-user installation of DiffCode was found.'
}

$installedExe = Get-Item -LiteralPath (Join-Path $installation.InstallLocation 'DiffCode.exe')
$backupPath = Join-Path $installedExe.DirectoryName 'DiffCode.exe.previous'

function Assert-InstalledDiffCodeClosed {
    $running = Get-Process -Name DiffCode -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $installedExe.FullName }
    if ($running) {
        throw 'Close the installed DiffCode and run this script again from VS Code or a separate PowerShell window.'
    }
}

Assert-InstalledDiffCodeClosed
$windowsDir = Split-Path -Parent $PSScriptRoot
$buildDir = Join-Path $windowsDir 'target'
if (-not $UseExistingBuild) {
    Write-Host 'Building DiffCode (Release)...'
    Push-Location -LiteralPath $windowsDir
    try {
        cargo build --locked --release -p diffcode --target-dir $buildDir
        if ($LASTEXITCODE -ne 0) { throw "Cargo build failed with exit code $LASTEXITCODE." }
    } finally {
        Pop-Location
    }
}

$builtExe = Get-Item -LiteralPath (Join-Path $buildDir 'release/DiffCode.exe')
if ($builtExe.FullName -eq $installedExe.FullName) {
    throw 'The build output and the installed executable point to the same file.'
}
if ((Get-FileHash -LiteralPath $builtExe.FullName).Hash -eq (Get-FileHash -LiteralPath $installedExe.FullName).Hash) {
    Write-Host 'The installed DiffCode already matches the build.'
    exit 0
}
Assert-InstalledDiffCodeClosed

# Stage on the same volume so Windows can replace the executable and save a backup in one operation.
$stagedPath = Join-Path $installedExe.DirectoryName ('DiffCode-' + [guid]::NewGuid().ToString('N') + '.tmp')
try {
    [IO.File]::Copy($builtExe.FullName, $stagedPath)
    [IO.File]::Replace($stagedPath, $installedExe.FullName, $backupPath)
} finally {
    if (Test-Path -LiteralPath $stagedPath) { Remove-Item -LiteralPath $stagedPath }
}

Write-Host "Updated $($installedExe.FullName)"
Write-Host "Previous executable: $backupPath"
