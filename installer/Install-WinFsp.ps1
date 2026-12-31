<#
.SYNOPSIS
    Checks for WinFsp on Windows 10/11 x64 and installs it via winget or official MSI download.
.DESCRIPTION
    T-Drive requires WinFsp (GPLv3 with FOSS exception) to mount drives on Windows.
    Run this script elevated (as Administrator) or let winget prompt for elevation.
#>
[CmdletBinding()]
param(
    [switch]$CheckOnly
)

$ErrorActionPreference = "Stop"

function Test-WinFspInstalled {
    $keys = @(
        "HKLM:\SOFTWARE\WOW6432Node\WinFsp",
        "HKLM:\SOFTWARE\WinFsp"
    )
    foreach ($key in $keys) {
        if (Test-Path $key) {
            $dir = (Get-ItemProperty -Path $key -Name "InstallDir" -ErrorAction SilentlyContinue).InstallDir
            if ($dir) {
                $dll = Join-Path $dir "bin\winfsp-x64.dll"
                if (Test-Path $dll) {
                    return @{ Installed = $true; InstallDir = $dir; DllPath = $dll }
                }
            }
        }
    }
    return @{ Installed = $false }
}

$status = Test-WinFspInstalled
if ($status.Installed) {
    Write-Host "WinFsp is already installed at: $($status.InstallDir)" -ForegroundColor Green
    exit 0
}

if ($CheckOnly) {
    Write-Host "WinFsp is NOT installed." -ForegroundColor Yellow
    exit 1
}

if (Get-Command winget -ErrorAction SilentlyContinue) {
    Write-Host "Installing WinFsp via winget (WinFsp.WinFsp)..." -ForegroundColor Cyan
    winget install --id WinFsp.WinFsp --exact --accept-package-agreements --accept-source-agreements
} else {
    Write-Host "winget not found. Opening official WinFsp releases page (https://winfsp.dev/rel/)..." -ForegroundColor Yellow
    Start-Process "https://winfsp.dev/rel/"
    exit 2
}

$verify = Test-WinFspInstalled
if ($verify.Installed) {
    Write-Host "WinFsp installed successfully at: $($verify.InstallDir)" -ForegroundColor Green
    exit 0
} else {
    Write-Warning "WinFsp installation finished, but winfsp-x64.dll was not detected yet. Try rebooting or installing manually from https://winfsp.dev/rel/."
    exit 1
}
