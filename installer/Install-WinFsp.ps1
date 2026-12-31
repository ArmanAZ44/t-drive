# Offline helper to verify and install/upgrade/repair the bundled WinFsp MSI.
# Contains ZERO download URLs and works completely offline.

param(
    [string]$MsiPath = "",
    [string]$ExpectedSha256 = "36ce01f9eedbbe6842b7fb4bedc79d7d4f71983e8aceb6877b46a07b331c7e19",
    [string]$LogPath = "$env:TEMP\tdrive-winfsp-repair.log"
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($MsiPath)) {
    $candidates = @(
        (Join-Path $PSScriptRoot "prerequisites\winfsp-2.2.26323.msi"),
        (Join-Path $PSScriptRoot "winfsp-2.2.26323.msi"),
        (Join-Path $env:ProgramFiles "T-Drive\prerequisites\winfsp-2.2.26323.msi")
    )
    foreach ($c in $candidates) {
        if (Test-Path -LiteralPath $c) {
            $MsiPath = $c
            break
        }
    }
}

if ([string]::IsNullOrWhiteSpace($MsiPath) -or -not (Test-Path -LiteralPath $MsiPath)) {
    Write-Error "Bundled WinFsp MSI not found. Re-run the T-Drive installer to restore prerequisites."
    exit 2
}

$actualHash = (Get-FileHash -LiteralPath $MsiPath -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actualHash -ne $ExpectedSha256.ToLowerInvariant()) {
    Write-Error "SHA-256 verification failed for bundled WinFsp MSI! Expected $ExpectedSha256, got $actualHash."
    exit 3
}

$sig = Get-AuthenticodeSignature -LiteralPath $MsiPath
if ($sig.Status -ne "Valid") {
    Write-Error "Authenticode signature check failed for bundled WinFsp MSI (status: $($sig.Status))."
    exit 4
}

Write-Host "Installing/repairing bundled WinFsp offline from $MsiPath..."
$proc = Start-Process -FilePath "$env:WINDIR\System32\msiexec.exe" `
    -ArgumentList @("/i", "`"$MsiPath`"", "/qn", "/norestart", "/l*v", "`"$LogPath`"") `
    -Wait -PassThru

switch ($proc.ExitCode) {
    0    { Write-Host "WinFsp is installed and healthy." }
    3010 { Write-Warning "WinFsp installed successfully; a Windows restart is required (exit 3010)." }
    1641 { Write-Warning "WinFsp installed successfully; restart initiated (exit 1641)." }
    1602 { Write-Warning "WinFsp installation was cancelled (exit 1602)." }
    1223 { Write-Warning "WinFsp installation was cancelled (exit 1223)." }
    1618 { Write-Warning "Another MSI installation is in progress (exit 1618)." }
    default { Write-Error "WinFsp MSI failed with exit code $($proc.ExitCode). See $LogPath" }
}
exit $proc.ExitCode
