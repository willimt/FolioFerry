[CmdletBinding()]
param(
    [switch]$Offline,
    [string]$OutputDirectory = (& (Join-Path $PSScriptRoot 'get-release-directory.ps1'))
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$previousEnv = @{}
foreach ($name in 'PATH','CARGO_HOME','RUSTUP_HOME','TMP','TEMP') {
    $previousEnv[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
}
$previousOutputEncoding = $null
Push-Location $root
try {
    try {
        $previousOutputEncoding = [Console]::OutputEncoding
        [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    } catch {}
    $localBin = Join-Path $root '.build/rustup/toolchains/stable-x86_64-pc-windows-msvc/bin'
    if (!(Get-Command cargo -ErrorAction SilentlyContinue) -and (Test-Path -LiteralPath (Join-Path $localBin 'cargo.exe'))) {
        $env:CARGO_HOME = Join-Path $root '.build/cargo'
        $env:RUSTUP_HOME = Join-Path $root '.build/rustup'
        $env:PATH = "$localBin;$env:PATH"
    }
    if (!$env:TEMP -or !(Test-Path -LiteralPath $env:TEMP)) {
        $buildTemp = Join-Path $root '.build/tmp'
        New-Item -ItemType Directory -Force -Path $buildTemp | Out-Null
        $env:TEMP = $buildTemp
        $env:TMP = $buildTemp
    }
    $cargoFlags = @('--locked')
    if ($Offline) { $cargoFlags += '--offline' }
    $vendor = Join-Path $root 'vendor/pdfium'
    if (!(Test-Path -LiteralPath (Join-Path $vendor 'pdfium.dll'))) {
        if ($Offline) { throw 'Run scripts/get-pdfium.ps1 before the offline build.' }
        & (Join-Path $PSScriptRoot 'get-pdfium.ps1')
    }
    & cargo build --release @cargoFlags
    if ($LASTEXITCODE -ne 0) { throw 'Cargo release build failed.' }
    $metadataRaw = (& cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-msvc @cargoFlags) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw 'Unable to identify dependency licenses.' }
    $metadata = $metadataRaw | ConvertFrom-Json
    $out = Join-Path ([IO.Path]::GetFullPath($OutputDirectory)) 'PaperSail'
    $notices = Join-Path $out 'licenses'
    $pdfNotices = Join-Path $notices 'pdfium'
    $dictionaries = Join-Path $out 'dictionaries'
    $tools = Join-Path $out 'tools'
    New-Item -ItemType Directory -Path $out, $notices, $pdfNotices, $dictionaries, $tools -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $metadata.target_directory 'release/papersail.exe') -Destination (Join-Path $out 'PaperSail.exe') -Force
    Copy-Item -LiteralPath (Join-Path $vendor 'pdfium.dll') -Destination $out -Force
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
    $runtime = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT\vcruntime140.dll' |
        Get-Item | Sort-Object { [version]$_.VersionInfo.FileVersionRaw } -Descending | Select-Object -First 1
    if (!$runtime) { throw 'Cannot find the x64 Visual C++ redistributable in Visual Studio.' }
    Copy-Item -LiteralPath $runtime.FullName -Destination $out -Force
    $marker = Join-Path $out 'PaperSail.portable'
    if (!(Test-Path -LiteralPath $marker)) { New-Item -ItemType File -Path $marker | Out-Null }
    Copy-Item -LiteralPath (Join-Path $vendor 'LICENSE') -Destination $pdfNotices -Force
    # Older builds copied the dictionary itself under licenses. A reused
    # output directory must not put that generated file back into the ZIP.
    $legacyDictionary = Join-Path $notices 'freedict/freedict-en-zh.tsv'
    if (Test-Path -LiteralPath $legacyDictionary -PathType Leaf) { Remove-Item -LiteralPath $legacyDictionary }
    Copy-Item -LiteralPath (Join-Path $root 'assets/dictionary/SumatraDict-NOTICE.txt') -Destination $notices -Force
    Copy-Item -LiteralPath (Join-Path $root 'assets/mermaid/MERMAID-NOTICE.txt') -Destination $notices -Force
    $oldPack = Join-Path $out 'dictionaries/ecdict-en-zh-v1.tsv.gz'
    if (Test-Path -LiteralPath $oldPack -PathType Leaf) { Remove-Item -LiteralPath $oldPack }
    Copy-Item -LiteralPath (Join-Path $root 'assets/dictionary/sumatra-text-v1.pack.gz') -Destination (Join-Path $dictionaries 'sumatra-text-v1.pack.gz') -Force
    Copy-Item -LiteralPath (Join-Path $root 'assets/mermaid/mermaid.min.js.gz') -Destination (Join-Path $tools 'mermaid.min.js.gz') -Force
    foreach ($file in Get-ChildItem -LiteralPath (Join-Path $vendor 'licenses')) {
        Copy-Item -LiteralPath $file.FullName -Destination $pdfNotices -Force -Recurse
    }
    $writer = [IO.StreamWriter]::new((Join-Path $notices 'rust-dependencies.txt'), $false, [Text.UTF8Encoding]::new($false))
    try {
        foreach ($dep in ($metadata.packages | Where-Object source | Sort-Object name,version)) {
            $writer.WriteLine("=== $($dep.name) $($dep.version) ===")
            $writer.WriteLine("License: $($dep.license)")
            $writer.WriteLine("Source: https://crates.io/crates/$($dep.name)/$($dep.version)")
            $directory = Split-Path $dep.manifest_path -Parent
            $files = @(Get-ChildItem -File -LiteralPath $directory | Where-Object Name -match '^(LICENSE|LICENCE|COPYING|NOTICE|UNLICENSE)([.-]|$)')
            if ($dep.license_file) { $files += Get-Item -LiteralPath (Join-Path $directory $dep.license_file) }
            foreach ($file in ($files | Sort-Object FullName -Unique)) {
                $writer.WriteLine($file.Name)
                $writer.WriteLine([IO.File]::ReadAllText($file.FullName))
            }
            $writer.WriteLine()
        }
    } finally { $writer.Dispose() }
    $zip = Join-Path (Split-Path $out -Parent) 'PaperSail-windows-x64.zip'
    # The unpacked reader may have local reading history beside it. Package only shipped files.
    $files = @('PaperSail.exe','pdfium.dll','vcruntime140.dll','PaperSail.portable','dictionaries/sumatra-text-v1.pack.gz','tools/mermaid.min.js.gz' | ForEach-Object { Get-Item -LiteralPath (Join-Path $out $_) })
    $files += @(Get-ChildItem -LiteralPath $notices -Recurse -File)
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $stageZip = "$zip.$([guid]::NewGuid()).tmp"
    try {
        $archive = [IO.Compression.ZipFile]::Open($stageZip, [IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($file in $files) {
                $entry = 'PaperSail/' + $file.FullName.Substring($out.Length + 1).Replace('\','/')
                [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $entry)
            }
        } finally { $archive.Dispose() }
        Move-Item -LiteralPath $stageZip -Destination $zip -Force
    } finally {
        if (Test-Path -LiteralPath $stageZip) { Remove-Item -LiteralPath $stageZip }
    }
    Write-Output "Portable build: $out"
    Write-Output "Archive: $zip"
} finally {
    Pop-Location
    try {
        if ($null -ne $previousOutputEncoding) {
            [Console]::OutputEncoding = $previousOutputEncoding
        }
    } catch {}
    foreach ($name in $previousEnv.Keys) {
        [Environment]::SetEnvironmentVariable($name, $previousEnv[$name], 'Process')
    }
}
