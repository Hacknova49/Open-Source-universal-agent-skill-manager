param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$Target
)

$ErrorActionPreference = "Stop"

$pfxPath = $env:WINDOWS_PFX_PATH
$pfxPassword = $env:WINDOWS_PFX_PASSWORD
$required = $env:REQUIRE_WINDOWS_SIGNATURE -eq "1"

if (-not $pfxPath -or -not $pfxPassword) {
    if ($required) {
        throw "Authenticode signing is required, but WINDOWS_PFX_PATH or WINDOWS_PFX_PASSWORD is not configured."
    }

    Write-Host "Skipping Windows Authenticode signing (no PFX configured)."
    exit 0
}

if (-not (Test-Path -LiteralPath $pfxPath)) {
    throw "Windows signing certificate was not found at '$pfxPath'."
}

$signTool = Get-ChildItem `
    -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin" `
    -Filter signtool.exe `
    -Recurse `
    -ErrorAction SilentlyContinue |
    Sort-Object FullName -Descending |
    Where-Object { $_.FullName -match '\\x64\\signtool\.exe$' } |
    Select-Object -First 1

if (-not $signTool) {
    throw "The Windows 10 SDK signtool.exe was not found."
}

& $signTool.FullName sign `
    /fd SHA256 `
    /f $pfxPath `
    /p $pfxPassword `
    /tr http://timestamp.digicert.com `
    /td SHA256 `
    $Target

if ($LASTEXITCODE -ne 0) {
    throw "Authenticode signing failed for '$Target' (exit code $LASTEXITCODE)."
}
