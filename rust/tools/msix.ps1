<#
.SYNOPSIS
Packs a program for the Microsoft Store, with makepri and makeappx of the Windows SDK.

.DESCRIPTION
Without -Test, it makes one unsigned .msixbundle for all architectures: Partner Center signs it.
With -Test, it makes for each architecture a folder to install with
`Add-AppxPackage -Register <folder>\AppxManifest.xml` in Developer Mode. The test package has
another identity, so that it keeps its own data and leaves an installed Store version alone.

.EXAMPLE
./msix.ps1 -App easycashaccount -Version 2.1.0 -Exe @{ x64 = 'x64\easycashaccount.exe' } -Out dist
#>
param(
    [Parameter(Mandatory)] [string] $App,
    # The version in Cargo.toml: x.y.z.
    [Parameter(Mandatory)] [string] $Version,
    # The program of each architecture: x64, arm64.
    [Parameter(Mandatory)] [hashtable] $Exe,
    [Parameter(Mandatory)] [string] $Out,
    [switch] $Test
)
$ErrorActionPreference = 'Stop'

if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "The version must be x.y.z: $Version" }
# Windows needs four numbers, and the Store keeps the last one for itself.
$full = "$Version.0"

function Find-Tool([string] $name) {
    $bin = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $tool = Get-ChildItem $bin -Directory -Filter '10.*' |
        Sort-Object { [version] $_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName "x64\$name" } |
        Where-Object { Test-Path $_ } |
        Select-Object -First 1
    if (-not $tool) { throw "$name is not found: install the Windows SDK" }
    $tool
}

function Invoke-Tool([string] $tool, [string[]] $arguments) {
    & $tool @arguments
    if ($LASTEXITCODE -ne 0) { throw "$(Split-Path -Leaf $tool) failed: $LASTEXITCODE" }
}

# The tools run in the folder of the process, which Set-Location does not change.
$Out = [IO.Path]::GetFullPath($Out, $PWD.Path)
foreach ($arch in @($Exe.Keys)) { $Exe[$arch] = (Resolve-Path $Exe[$arch]).Path }

$makepri = Find-Tool makepri.exe
$makeappx = Find-Tool makeappx.exe
$source = Join-Path $PSScriptRoot "..\apps\$App\windows\msix"
$work = Join-Path ([IO.Path]::GetTempPath()) "msix-$App-$([guid]::NewGuid())"
New-Item -ItemType Directory -Force $Out, $work | Out-Null
$utf8 = New-Object Text.UTF8Encoding $false

# The names to show; only the test package changes them.
function Edit-Strings([string] $layout) {
    foreach ($file in Get-ChildItem (Join-Path $layout 'Strings') -Recurse -Filter *.resw) {
        $xml = New-Object Xml.XmlDocument
        $xml.PreserveWhitespace = $true
        $xml.Load($file.FullName)
        $name = $xml.SelectSingleNode("/root/data[@name='AppName']/value")
        $name.InnerText += ' (Test)'
        [IO.File]::WriteAllText($file.FullName, $xml.OuterXml, $utf8)
    }
}

function New-Layout([string] $arch, [string] $program, [string] $layout) {
    if (Test-Path $layout) { Remove-Item -Recurse -Force $layout }
    Copy-Item -Recurse $source $layout
    Copy-Item $program (Join-Path $layout "$App.exe")

    $path = Join-Path $layout 'AppxManifest.xml'
    $xml = New-Object Xml.XmlDocument
    $xml.PreserveWhitespace = $true
    $xml.Load($path)
    $identity = $xml.Package.Identity
    $identity.Version = $full
    $identity.ProcessorArchitecture = $arch
    if ($Test) {
        $identity.Name += '.Test'
        Edit-Strings $layout
    } elseif ($identity.Name -match 'RESERVE') {
        throw "$App has no identity from Partner Center yet: see AppxManifest.xml"
    }
    [IO.File]::WriteAllText($path, $xml.OuterXml, $utf8)

    # The names and the icons for each language and scale. The strings are inside it afterwards.
    $config = Join-Path $work "priconfig-$arch.xml"
    Invoke-Tool $makepri @('createconfig', '/cf', $config, '/dq', 'en-US', '/pv', '10.0.0', '/o')
    Invoke-Tool $makepri @('new', '/pr', $layout, '/cf', $config, '/mn', $path,
        '/of', (Join-Path $layout 'resources.pri'), '/o')
    Remove-Item -Recurse (Join-Path $layout 'Strings')
}

try {
    if ($Test) {
        foreach ($arch in $Exe.Keys) {
            New-Layout $arch $Exe[$arch] (Join-Path $Out "$App-$Version-$arch-test")
        }
    } else {
        $packages = Join-Path $work 'packages'
        New-Item -ItemType Directory $packages | Out-Null
        foreach ($arch in $Exe.Keys) {
            $layout = Join-Path $work $arch
            New-Layout $arch $Exe[$arch] $layout
            Invoke-Tool $makeappx @('pack', '/d', $layout,
                '/p', (Join-Path $packages "$App-$Version-$arch.msix"), '/o')
        }
        Invoke-Tool $makeappx @('bundle', '/d', $packages, '/bv', $full,
            '/p', (Join-Path $Out "$App-$Version.msixbundle"), '/o')
    }
} finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
