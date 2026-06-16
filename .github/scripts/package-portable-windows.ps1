param(
    [Parameter(Mandatory = $true)]
    [string]$Tag,

    [Parameter(Mandatory = $true)]
    [string]$SourceExe,

    [Parameter(Mandatory = $false)]
    [string]$Thumbprint = ""
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $SourceExe)) {
    throw "Source executable not found: $SourceExe"
}

$outName = "NoteBuns-Portable-$Tag.exe"
Copy-Item $SourceExe $outName -Force

$sizeBefore = (Get-Item $outName).Length
Write-Host "Portable size before compression: $sizeBefore bytes ($([math]::Round($sizeBefore / 1MB, 2)) MB)"

# UPX — maximum practical compression for PE (LZMA + best preset)
$upxRoot = Join-Path $env:RUNNER_TEMP "upx"
New-Item -ItemType Directory -Force -Path $upxRoot | Out-Null
$upxZip = Join-Path $upxRoot "upx.zip"
Invoke-WebRequest -Uri "https://github.com/upx/upx/releases/download/v4.2.4/upx-4.2.4-win64.zip" -OutFile $upxZip
Expand-Archive $upxZip -DestinationPath $upxRoot -Force
$upx = Get-ChildItem -Path $upxRoot -Recurse -Filter "upx.exe" | Select-Object -First 1
if (-not $upx) {
    throw "upx.exe not found after extraction"
}

Write-Host "Running UPX ($($upx.FullName)) with --best --lzma ..."
& $upx.FullName --best --lzma --force $outName
if ($LASTEXITCODE -ne 0) {
    throw "UPX failed with exit code $LASTEXITCODE"
}

$sizeAfter = (Get-Item $outName).Length
$ratio = [math]::Round(100 - ($sizeAfter / $sizeBefore * 100), 1)
Write-Host "Portable size after UPX: $sizeAfter bytes ($([math]::Round($sizeAfter / 1MB, 2)) MB, -$ratio%)"

if ($Thumbprint) {
    $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue |
        Sort-Object { $_.Directory.Parent.Name } -Descending |
        Select-Object -First 1

    if (-not $signtool) {
        throw "signtool.exe not found in Windows SDK"
    }

    Write-Host "Re-signing compressed portable with thumbprint $Thumbprint ..."
    & $signtool.FullName sign /fd sha256 /tr http://timestamp.digicert.com /td sha256 /sha1 $Thumbprint $outName
    if ($LASTEXITCODE -ne 0) {
        throw "signtool failed with exit code $LASTEXITCODE"
    }
} else {
    Write-Host "::warning::CERT_THUMBPRINT is empty — portable exe is NOT signed"
}

$sig = Get-AuthenticodeSignature $outName
Write-Host "Final signature status: $($sig.Status)"
if ($sig.SignerCertificate) {
    Write-Host "Signed by: $($sig.SignerCertificate.Subject)"
    Write-Host "Thumbprint: $($sig.SignerCertificate.Thumbprint)"
}

Write-Output "portable_file=$outName" >> $env:GITHUB_OUTPUT
Write-Output "portable_size_bytes=$sizeAfter" >> $env:GITHUB_OUTPUT
Write-Output "compression_ratio_percent=$ratio" >> $env:GITHUB_OUTPUT
