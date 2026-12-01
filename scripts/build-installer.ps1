[CmdletBinding()]
param(
    [string]$InputDirectory = (Join-Path $PSScriptRoot '../dist/FolioFerry'),
    [string]$OutputDirectory,
    [string]$Compiler
)

$ErrorActionPreference = 'Stop'
$payload = (Get-Item -LiteralPath $InputDirectory).FullName.TrimEnd('\')
$exe = Get-Item -LiteralPath (Join-Path $payload 'FolioFerry.exe')
$version = $exe.VersionInfo.ProductVersion
if ($version -notmatch '^\d+\.\d+\.\d+$') {
    throw "Expected a release version in FolioFerry.exe. Found '$version'."
}
if (-not ('InstallerFileIntegrity' -as [type])) {
    Add-Type -Path (Join-Path $PSScriptRoot 'InstallerFileIntegrity.cs')
}
$setupName = "FolioFerry-$version-windows-x64-setup.exe"
if (!$OutputDirectory) {
    $OutputDirectory = Split-Path $payload -Parent
    $existing = Join-Path $OutputDirectory $setupName
    if ([InstallerFileIntegrity]::IsBelowMedium($OutputDirectory) -or
        ((Test-Path -LiteralPath $existing -PathType Leaf) -and [InstallerFileIntegrity]::IsBelowMedium($existing))) {
        $OutputDirectory = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'FolioFerry\Releases'
    }
}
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
$setup = Join-Path $out $setupName
if ([InstallerFileIntegrity]::IsBelowMedium($out) -or
    ((Test-Path -LiteralPath $setup -PathType Leaf) -and [InstallerFileIntegrity]::IsBelowMedium($setup))) {
    throw "Windows marks this release location as low integrity: $out. Choose a normal user folder with -OutputDirectory."
}
$stage = (New-Item -ItemType Directory -Path (Join-Path $out ([guid]::NewGuid().ToString('N')))).FullName
$csc = Join-Path $env:WINDIR 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'
try {
    & $compilerPath '/Q' "/DPayloadDir=$payload" "/DAppVersion=$version" "/O$stage" $scriptPath
    if ($LASTEXITCODE -ne 0) { throw "Inno Setup compiler failed ($LASTEXITCODE)." }
    $engine = Join-Path $stage $setupName
    $bootstrap = Join-Path $stage 'OneClick.exe'
    $metadata = Join-Path $stage 'Version.cs'
    @"
using System.Reflection;
[assembly: AssemblyVersion("$version.0")]
[assembly: AssemblyFileVersion("$version.0")]
[assembly: AssemblyInformationalVersion("$version")]
[assembly: AssemblyProduct("页渡 · FolioFerry")]
[assembly: AssemblyCompany("willimt")]
[assembly: AssemblyTitle("FolioFerry Setup")]
"@ | Set-Content -LiteralPath $metadata -Encoding UTF8
    $icon = Join-Path $PSScriptRoot '../assets/icons/FolioFerry.ico'
    $source = Join-Path $PSScriptRoot '../packaging/windows/OneClickSetup.cs'
    & $csc /nologo /optimize+ /target:winexe /platform:x64 /codepage:65001 "/win32icon:$icon" "/resource:$engine,FolioFerry.Setup" "/out:$bootstrap" $metadata $source
    if ($LASTEXITCODE -ne 0) { throw "Installer launcher compiler failed ($LASTEXITCODE)." }
    if ([InstallerFileIntegrity]::IsBelowMedium($bootstrap)) {
        throw 'The compiled installer has a low integrity label. Build from a normal user session and release folder.'
    }
    if ([IO.File]::Exists($setup)) {
        [IO.File]::Replace($bootstrap, $setup, [System.Management.Automation.Language.NullString]::Value)
    } else {
        [IO.File]::Move($bootstrap, $setup)
    }
    if ([InstallerFileIntegrity]::IsBelowMedium($setup)) { throw "Unexpected low integrity label on $setup" }
    Write-Output $setup
} finally {
    if ([IO.Path]::GetDirectoryName($stage) -eq $out -and [IO.Path]::GetFileName($stage) -match '^[a-f0-9]{32}$') {
        Remove-Item -LiteralPath $stage -Force -Recurse
    }
}
