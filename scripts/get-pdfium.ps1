# Downloads the exact x64 PDFium runtime used by this application.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$version = '8179'
$hash = '836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6'
$work = Join-Path $root ".build/pdfium-$version"
$vendor = Join-Path $root 'vendor/pdfium'
New-Item -ItemType Directory -Force -Path $work, $vendor | Out-Null
$archive = Join-Path $work 'pdfium-win-x64.tgz'
if (!(Test-Path -LiteralPath $archive) -or (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $hash) {
    Invoke-WebRequest -Uri "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/$version/pdfium-win-x64.tgz" -OutFile $archive
}
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $hash) { throw 'PDFium archive SHA-256 mismatch.' }
& tar.exe -xzf $archive -C $work
if ($LASTEXITCODE -ne 0) { throw 'PDFium extraction failed.' }
Copy-Item -LiteralPath (Join-Path $work 'bin/pdfium.dll') -Destination $vendor -Force
$licenseItems = Get-ChildItem -LiteralPath $work | Where-Object { $_.Name -match '^(LICENSE|NOTICE)' }
if (!$licenseItems) { throw 'Cannot find PDFium license files.' }
foreach ($item in $licenseItems) { Copy-Item -LiteralPath $item.FullName -Destination $vendor -Recurse -Force }
Write-Output "PDFium chromium/$version installed in $vendor"
