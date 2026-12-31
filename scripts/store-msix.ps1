# Called by package-windows.ps1 after building the Windows x64 executable.
param(
    [Parameter(Mandatory=$true)][string]$Stage,
    [string]$IdentityFile,
    [switch]$TestIdentity
)
$ErrorActionPreference = 'Stop'
$makeAppx = (Get-Command makeappx.exe -CommandType Application -ErrorAction Stop).Source
$template = Join-Path $PSScriptRoot '..\packaging\windows'
[xml]$manifest = Get-Content -LiteralPath "$template\AppxManifest.xml" -Raw -Encoding UTF8
$out = Split-Path -Parent $Stage
$label = 'LocalTest'
if (!$TestIdentity) {
    # Keep sign-in activation in the local test package until real MSIX logon tests pass.
    $tasks = $manifest.SelectSingleNode("//*[local-name()='Extension' and @Category='windows.startupTask']")
    if ($tasks) {
        $extensions = $tasks.ParentNode
        [void]$extensions.RemoveChild($tasks)
        if (!$extensions.HasChildNodes) { [void]$extensions.ParentNode.RemoveChild($extensions) }
    }
    if (!$IdentityFile) { throw 'Partner Center identity is required.' }
    $id = Get-Content -LiteralPath $IdentityFile -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($id.Name -notmatch '^[a-zA-Z0-9.-]{3,50}$' -or $id.Name -eq $manifest.Package.Identity.Name -or
        $id.Publisher -notmatch '^CN=.+' -or $id.Publisher -eq $manifest.Package.Identity.Publisher -or
        [string]::IsNullOrWhiteSpace($id.PublisherDisplayName) -or
        $id.Version -notmatch '^[1-9]\d*\.\d+\.\d+\.0$') {
        throw 'Check the Partner Center identity and four-part Store version ending in .0.'
    }
    $manifest.Package.Identity.Name = $id.Name
    $manifest.Package.Identity.Publisher = $id.Publisher
    $manifest.Package.Identity.Version = $id.Version
    $manifest.Package.Properties.PublisherDisplayName = $id.PublisherDisplayName
    $label = 'Store'
}
$root = Join-Path $out 'msix-content'
New-Item -ItemType Directory -Path "$root\Assets" | Out-Null
foreach ($file in 'SnapperDrop.exe', 'THIRD-PARTY-NOTICES.txt', 'COPYRIGHT-library.html') {
    Copy-Item -LiteralPath "$Stage\$file" -Destination $root
}
foreach ($size in 44, 50, 150) {
    Copy-Item -LiteralPath "$template\Assets\Logo$size.png" -Destination "$root\Assets"
}
$manifest.Save("$root\AppxManifest.xml")
$path = Join-Path $out "SnapperDrop-$label-x64.msix"
& $makeAppx pack /d $root /p $path /o
if ($LASTEXITCODE -ne 0) { throw 'MSIX packaging failed.' }
$check = Join-Path $out 'msix-extracted'
& $makeAppx unpack /p $path /d $check /o
if ($LASTEXITCODE -ne 0) { throw 'MSIX unpack failed.' }
[xml]$packed = Get-Content -LiteralPath "$check\AppxManifest.xml" -Raw -Encoding UTF8
$startup = $packed.SelectNodes("//*[local-name()='StartupTask']")
if ($TestIdentity) {
    if ($startup.Count -ne 1 -or $startup[0].TaskId -cne 'SnapperDrop.Startup' -or $startup[0].Enabled -cne 'false') {
        throw 'Test package must have one disabled startup task.'
    }
} elseif ($startup.Count -ne 0) { throw 'Unexpected production startup task.' }
foreach ($attribute in 'Name','Publisher','Version','ProcessorArchitecture') {
    if ($packed.Package.Identity.GetAttribute($attribute) -cne $manifest.Package.Identity.GetAttribute($attribute)) {
        throw "MSIX identity mismatch: $attribute"
    }
}
foreach ($file in Get-ChildItem -LiteralPath $root -Recurse -File) {
    $relative = $file.FullName.Substring($root.Length + 1)
    if ($relative -eq 'AppxManifest.xml') { continue }
    if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne (Get-FileHash -LiteralPath "$check\$relative").Hash) {
        throw "MSIX payload mismatch: $relative"
    }
}
Write-Output "Unsigned package verified: $path"
if ($TestIdentity) { Write-Warning 'Local test identity only. Do not submit or distribute.' }
