# Local release packaging script for Duskpane.
# Builds release duskpane.exe, compiles installer/duskpane.iss with Inno Setup 7 if present,
# and writes SHA256SUMS.txt into dist/.

param(
    [string]$Version = "0.1.0"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$DistDir = Join-Path $Root "dist"

Push-Location $Root
try {
    Write-Host "==> Building release workspace..."
    cargo build --release --workspace
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

    $ExeSrc = Join-Path $Root "target\release\duskpane.exe"
    $ExeDst = Join-Path $DistDir "duskpane.exe"
    Copy-Item -Force $ExeSrc $ExeDst
    $ExeSizeMB = [math]::Round((Get-Item $ExeDst).Length / 1MB, 2)
    Write-Host "    duskpane.exe: $ExeSizeMB MB"

    $IsccCandidates = @(
        (Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
        "C:\Program Files (x86)\Inno Setup 7\ISCC.exe",
        "C:\Program Files\Inno Setup 7\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 7\ISCC.exe",
        "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
    ) | Where-Object { $_ -and (Test-Path $_) }

    $Iscc = $IsccCandidates | Select-Object -First 1
    $SetupDst = Join-Path $DistDir "Duskpane-Setup.exe"

    if ($Iscc) {
        Write-Host "==> Compiling Inno Setup installer via $Iscc..."
        & $Iscc "/DAppVersion=$Version" (Join-Path $Root "installer\duskpane.iss")
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        Copy-Item -Force (Join-Path $Root "installer\Output\Duskpane-Setup.exe") $SetupDst
        $SetupSizeMB = [math]::Round((Get-Item $SetupDst).Length / 1MB, 2)
        Write-Host "    Duskpane-Setup.exe: $SetupSizeMB MB"
    } else {
        Write-Warning "Inno Setup (ISCC.exe) not found. Skipping Duskpane-Setup.exe."
    }

    Write-Host "==> Generating SHA256SUMS.txt..."
    $Artifacts = @($ExeDst)
    if (Test-Path $SetupDst) { $Artifacts += $SetupDst }

    $Lines = foreach ($file in $Artifacts) {
        $hash = (Get-FileHash -Path $file -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $(Split-Path -Leaf $file)"
    }
    $SumsPath = Join-Path $DistDir "SHA256SUMS.txt"
    Set-Content -Path $SumsPath -Value $Lines -Encoding Ascii
    Write-Host "==> Checksums written to $SumsPath"
    Get-Content $SumsPath
} finally {
    Pop-Location
}
