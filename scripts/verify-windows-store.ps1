# Validate a locally built unsigned Store MSIX before opening Partner Center.
# The expected hash and local identity are supplied by the release operator.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $PackagePath,
    [Parameter(Mandatory)][string] $IdentityPath,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string] $Sha256
)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$package=(Get-Item -LiteralPath $PackagePath).FullName
if ((Get-FileHash -LiteralPath $package -Algorithm SHA256).Hash -ne $Sha256) { throw 'MSIX digest' }
$expected=Get-Content -Encoding UTF8 -Raw -LiteralPath $IdentityPath | ConvertFrom-Json
if (!$expected.Name -or !$expected.Publisher -or !$expected.PublisherDisplayName -or
    $expected.Name -like '*LocalTest*' -or $expected.IncludeStartupTask -or
    $expected.Version -notmatch '^[1-9][0-9]*\.[0-9]+\.[0-9]+\.0$') { throw 'Expected Store identity without startup task' }

function Read-SnapperPart($archive, [string]$name) {
    $entry=$archive.GetEntry($name)
    if(!$entry -or $entry.Length -gt 40MB){throw "Unexpected part $name"}
    $stream=$entry.Open()
    $memory=New-Object System.IO.MemoryStream
    try {
        $stream.CopyTo($memory)
        if($memory.Length -ne $entry.Length){throw "Length $name"}
        return ,$memory.ToArray()
    } finally {$stream.Dispose(); $memory.Dispose()}
}
$sha=[Security.Cryptography.SHA256]::Create()
$ms=[IO.Compression.ZipFile]::OpenRead($package)
try {
    $payload=@('SnapperDrop.exe','THIRD-PARTY-NOTICES.txt','COPYRIGHT-library.html','Assets/Logo44.png','Assets/Logo50.png','Assets/Logo150.png','AppxManifest.xml')
    if(Compare-Object -CaseSensitive ($payload+@('[Content_Types].xml','AppxBlockMap.xml')) @($ms.Entries.FullName)){throw 'Payload'}
    [xml]$bm=[Text.Encoding]::UTF8.GetString((Read-SnapperPart $ms 'AppxBlockMap.xml'))
    if($bm.BlockMap.HashMethod -ne 'http://www.w3.org/2001/04/xmlenc#sha256'){throw 'Algorithm'}
    if(Compare-Object -CaseSensitive $payload @($bm.BlockMap.File | ForEach-Object {$_.Name.Replace('\','/')})){throw 'Block map entries'}
    $count=0
    foreach($part in $bm.BlockMap.File) {
        $name=$part.Name.Replace('\','/')
        $bytes=Read-SnapperPart $ms $name
        if($bytes.Length -ne [int]$part.Size){throw "Size $name"}
        $offset=0
        foreach($b in $part.Block) {
            $n=[Math]::Min(65536,$bytes.Length-$offset)
            if($n -le 0 -or [Convert]::ToBase64String($sha.ComputeHash($bytes,$offset,$n)) -cne $b.Hash){throw "Block $name at $offset"}
            $offset+=$n
            $count++
        }
        if($offset -ne $bytes.Length){throw "Coverage $name"}
        if($name -match '^Assets/Logo(\d+)\.png$') {
            $width=[int]$Matches[1]
            if([BitConverter]::ToString($bytes,0,8) -cne '89-50-4E-47-0D-0A-1A-0A'){throw 'PNG'}
            foreach($axis in @(16,20)){
                if([Net.IPAddress]::NetworkToHostOrder([BitConverter]::ToInt32($bytes,$axis)) -ne $width){throw "Logo dimension $name"}
            }
        } elseif($name -eq 'AppxManifest.xml') {
            [xml]$xml=[Text.Encoding]::UTF8.GetString($bytes)
            $id=$xml.Package.Identity
            if($id.Name -cne $expected.Name -or $id.Publisher -cne $expected.Publisher -or
                $xml.Package.Properties.PublisherDisplayName -cne $expected.PublisherDisplayName -or
                $id.ProcessorArchitecture -cne 'x64' -or $id.Version -cne $expected.Version){throw 'Identity'}
            if($xml.Package.Applications.Application.Executable -cne 'SnapperDrop.exe' -or $xml.SelectSingleNode("//*[local-name()='StartupTask']")){throw 'App'}
            if(Compare-Object -CaseSensitive @('ko-KR','en-US') @($xml.Package.Resources.Resource.Language)){throw 'Languages'}
            if($xml.Package.Capabilities.ChildNodes.Count -ne 1 -or $xml.Package.Capabilities.Capability.Name -cne 'runFullTrust'){throw 'Capability'}
        } elseif ($name -eq 'SnapperDrop.exe') {
            $pe=[BitConverter]::ToInt32($bytes,60)
            if ($pe -lt 64 -or [BitConverter]::ToUInt32($bytes,$pe) -ne 0x4550 -or
                [BitConverter]::ToUInt16($bytes,$pe+4) -ne 0x8664) { throw 'Machine' }
        }
    }
    Write-Output "Verified $count SHA-256 blocks across 7 payloads. Three PNG dimensions, locales, x64, runFullTrust, Store identity and no startup task passed."
} finally {$ms.Dispose();$sha.Dispose()}
