[CmdletBinding()]
param(
    [string]$PortableDirectory,
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '../dist/update-site'),
    [string]$Version
)
$ErrorActionPreference='Stop'
if (!$Version) {
    $cargo = Get-Content -LiteralPath (Join-Path $PSScriptRoot '../Cargo.toml') -Raw
    $Version = [regex]::Match($cargo,'(?ms)^\[package\]\s+.*?^version\s*=\s*"([^"]+)"').Groups[1].Value
}
if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9a-zA-Z.-]+)?$') {throw 'Provide a valid release version.'}
if (!$PortableDirectory) {
    $PortableDirectory = Join-Path $PSScriptRoot "../dist/$Version/PaperRipple"
    if (!(Test-Path -LiteralPath $PortableDirectory)) {
        $PortableDirectory = Join-Path $PSScriptRoot '../dist/PaperRipple'
    }
}
$source=(Resolve-Path -LiteralPath $PortableDirectory).Path
$binaryVersion=(Get-Item -LiteralPath (Join-Path $source 'PaperRipple.exe')).VersionInfo.ProductVersion
if ($binaryVersion -cne $Version) {throw "Expected release $Version but $source/PaperRipple.exe is $binaryVersion. Build the matching portable package first."}
$out=[IO.Path]::GetFullPath($OutputDirectory)
$blocks=Join-Path $out 'blocks'
[void][IO.Directory]::CreateDirectory($blocks)
# Git on Windows must preserve the exact bytes addressed by each block hash.
[IO.File]::WriteAllText((Join-Path $out '.gitattributes'),"blocks/* -text`n",[Text.UTF8Encoding]::new($false))
$files=@('PaperRipple.exe','pdfium.dll','vcruntime140.dll','PaperRipple.portable' | ForEach-Object {Get-Item -LiteralPath (Join-Path $source $_)})
$files+=@(Get-ChildItem -LiteralPath (Join-Path $source 'licenses') -File -Recurse | Sort-Object FullName)
$size=262144
function Write-Block([string]$Path,[byte[]]$Bytes,[string]$Hash) {
    if (Test-Path -LiteralPath $Path) {
        $stream=[IO.File]::OpenRead($Path)
        try {
            $decoder=[IO.Compression.GZipStream]::new($stream,[IO.Compression.CompressionMode]::Decompress)
            try {
                if ((Get-FileHash -InputStream $decoder).Hash.ToLowerInvariant() -ne $Hash) { throw "Invalid existing block $Hash" }
            } finally { $decoder.Dispose() }
        } finally { $stream.Dispose() }
        return
    }
    $temporary="$Path.$([guid]::NewGuid()).tmp"
    try {
        $stream=[IO.File]::Create($temporary)
        try {
            $encoder=[IO.Compression.GZipStream]::new($stream,[IO.Compression.CompressionLevel]::Optimal)
            try { $encoder.Write($Bytes,0,$Bytes.Length) } finally { $encoder.Dispose() }
        } finally { $stream.Dispose() }
        [IO.File]::Move($temporary,$Path)
    } finally { if (Test-Path -LiteralPath $temporary) {Remove-Item -LiteralPath $temporary} }
}
$records=foreach($file in $files){
    $chunks=[Collections.Generic.List[string]]::new()
    $stream=[IO.File]::OpenRead($file.FullName)
    $reader=[IO.BinaryReader]::new($stream)
    try {
        while($stream.Position -lt $stream.Length){
            $bytes=$reader.ReadBytes($size)
            $sha=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
            Write-Block (Join-Path $blocks "$sha.gz") $bytes $sha
            $chunks.Add($sha)
        }
    }finally{$reader.Dispose();$stream.Dispose()}
    [ordered]@{path=[IO.Path]::GetRelativePath($source,$file.FullName).Replace('\','/');size=$file.Length;sha256=(Get-FileHash -LiteralPath $file.FullName).Hash.ToLowerInvariant();blocks=$chunks.ToArray()}
}
$manifest=[ordered]@{format=2;product='PaperRipple';target='windows-x64';version=$Version;block_size=$size;files=@($records)}
$temp=Join-Path $out ([guid]::NewGuid().ToString()+'.tmp')
try {
    [IO.File]::WriteAllText($temp,($manifest|ConvertTo-Json -Depth 5 -Compress),[Text.UTF8Encoding]::new($false))
    [IO.File]::Move($temp,(Join-Path $out 'manifest.json'),$true)
}finally{if (Test-Path -LiteralPath $temp) {Remove-Item -LiteralPath $temp}}
Write-Output "Update feed for $Version at $out"
