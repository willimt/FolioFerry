[CmdletBinding()]
param(
    [string]$InputDirectory = (Join-Path $PSScriptRoot '../dist/PaperRipple'),
    [string]$OutputDirectory,
    [string]$Compiler
)

$ErrorActionPreference = 'Stop'
$payload = (Get-Item -LiteralPath $InputDirectory).FullName.TrimEnd('\')
$exe = Get-Item -LiteralPath (Join-Path $payload 'PaperRipple.exe')
$version = $exe.VersionInfo.ProductVersion
if ($version -notmatch '^\d+\.\d+\.\d+$') {
    throw "Expected a release version in PaperRipple.exe. Found '$version'."
}
if (!$OutputDirectory) { $OutputDirectory = Split-Path $payload -Parent }
$out = [IO.Path]::GetFullPath($OutputDirectory).TrimEnd('\')
if ($out -eq $payload -or $out.StartsWith($payload + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'OutputDirectory must be outside the input payload.'
}
if (!$Compiler) {
    $command = Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    $Compiler = @(
        $command.Source
        (Join-Path $env:LOCALAPPDATA 'Programs/Inno Setup 6/ISCC.exe')
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6/ISCC.exe')
        (Join-Path $env:ProgramFiles 'Inno Setup 6/ISCC.exe')
    ) | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
}
if (!$Compiler) { throw 'Install Inno Setup 6.5 or later, or pass -Compiler with the path to ISCC.exe.' }
$compilerPath = (Get-Item -LiteralPath $Compiler).FullName
$scriptPath = Join-Path $PSScriptRoot '../packaging/windows/setup.iss'
$null = New-Item -ItemType Directory -Path $out -Force
& $compilerPath '/Qp' "/DPayloadDir=$payload" "/DAppVersion=$version" "/O$out" $scriptPath
if ($LASTEXITCODE -ne 0) { throw "Inno Setup compiler failed ($LASTEXITCODE)." }
Write-Output (Join-Path $out "PaperRipple-$version-windows-x64-setup.exe")
