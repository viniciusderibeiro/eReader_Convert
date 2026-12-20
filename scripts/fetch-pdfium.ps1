# Baixa o PDFium (bblanchon/pdfium-binaries) para Windows x64 e confere o SHA-256.
# Uso: powershell -ExecutionPolicy Bypass -File scripts/fetch-pdfium.ps1
$ErrorActionPreference = 'Stop'
$Build = '8179'
$Sha256 = '836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6'
$Root = Split-Path -Parent $PSScriptRoot
$Dest = Join-Path $Root 'vendor\pdfium\win-x64'
$Lib = Join-Path $Dest 'bin\pdfium.dll'

if (Test-Path $Lib) { Write-Host "PDFium já presente em $Lib"; exit 0 }

$Url = "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/$Build/pdfium-win-x64.tgz"
$Tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("pdfium-" + [guid]::NewGuid())
New-Item -ItemType Directory -Force $Tmp | Out-Null
try {
    $Archive = Join-Path $Tmp 'pdfium.tgz'
    Write-Host "Baixando $Url"
    Invoke-WebRequest -Uri $Url -OutFile $Archive -UseBasicParsing
    $Actual = (Get-FileHash -Algorithm SHA256 $Archive).Hash.ToLowerInvariant()
    if ($Actual -ne $Sha256) { throw "SHA-256 inválido: $Actual" }
    New-Item -ItemType Directory -Force $Dest | Out-Null
    # O tar do Windows, e não o do Git, que interpreta "C:" como nome de servidor.
    & "$env:SystemRoot\System32\tar.exe" -xzf $Archive -C $Dest
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $Lib)) { throw "Falha ao extrair $Archive" }
    Write-Host "PDFium instalado em $Lib"
    Write-Host "Defina PDFIUM_DYNAMIC_LIB_PATH=$(Join-Path $Dest 'bin')"
} finally {
    Remove-Item -Recurse -Force $Tmp
}
