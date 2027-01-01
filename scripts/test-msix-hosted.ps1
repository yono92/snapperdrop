# Only for a disposable GitHub-hosted Windows runner. No Store identity or signing secrets.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:GITHUB_EVENT_NAME -ne 'workflow_dispatch' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'Requires a manually dispatched GitHub-hosted Windows runner'
}
$name = 'SnapperDrop.LocalTest'
$subject = 'CN=SnapperDrop Local Test'
if (Get-AppxPackage -Name $name) { throw 'Expected a fresh VM' }
$work = New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ('msix-' + [guid]::NewGuid()))
$inputFiles = @(Get-ChildItem 'artifacts/candidates/*/windows-localtest-x64/SnapperDrop-LocalTest-x64.msix')
if ($inputFiles.Count -ne 1) { throw 'Build one LocalTest candidate first' }
$first = Join-Path $work 'first.msix'
$next = Join-Path $work 'next.msix'
$payload = Join-Path $work 'payload'
Copy-Item -LiteralPath $inputFiles[0].FullName -Destination $first
& makeappx.exe unpack /p $first /d $payload /o
if ($LASTEXITCODE) { throw 'Unpack failed' }
$manifest = Join-Path $payload 'AppxManifest.xml'
[xml]$xml = Get-Content -LiteralPath $manifest -Raw -Encoding UTF8
$id = $xml.Package.Identity
if ($id.Name -cne $name -or $id.Publisher -cne $subject -or $id.Version -cne '1.0.0.0' -or
    $xml.Package.Applications.Application.Executable -cne 'SnapperDrop.exe') {
    throw 'Unexpected package identity, version or executable'
}
# Both revisions contain the same tested binary. Change only the package version.
$id.Version = '1.0.1.0'
$xml.Save($manifest)
& makeappx.exe pack /d $payload /p $next /o
if ($LASTEXITCODE) { throw 'Repack failed' }

function Confirm-InstalledPackage([string]$version) {
    $package = Get-AppxPackage -Name $name
    if (!$package -or $package.Publisher -cne $subject -or $package.Version -ne $version -or
        $package.Status -ne 'Ok') { throw "Wrong installed version or status at $version" }
    $installed = Join-Path $package.InstallLocation 'SnapperDrop.exe'
    if ((Get-FileHash $installed).Hash -ne (Get-FileHash "$payload\SnapperDrop.exe").Hash) {
        throw 'Installed executable differs'
    }
    Write-Host "Verified installed LocalTest $version and executable digest"
    return $package
}

$cert = $null
try {
    $cert = New-SelfSignedCertificate -Type Custom -Subject $subject -KeyUsage DigitalSignature -KeyExportPolicy NonExportable -CertStoreLocation 'Cert:\CurrentUser\My' -NotAfter (Get-Date).AddHours(2) -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3','2.5.29.19={text}')
    $pin = $cert.Thumbprint
    $cer = Join-Path $work 'test.cer'
    Export-Certificate -Cert $cert -FilePath $cer | Out-Null
    Import-Certificate -FilePath $cer -CertStoreLocation 'Cert:\LocalMachine\TrustedPeople' | Out-Null
    foreach ($file in $first,$next) {
        & signtool.exe sign /fd SHA256 /s My /sha1 $pin $file
        if ($LASTEXITCODE) { throw 'Test signing failed' }
        & signtool.exe verify /pa $file
        if ($LASTEXITCODE) { throw 'Package signature failed' }
    }
    Add-AppxPackage -Path $first
    $old = Confirm-InstalledPackage '1.0.0.0'
    $state = Join-Path $env:LOCALAPPDATA "Packages\$($old.PackageFamilyName)\LocalState"
    New-Item -ItemType Directory -Force -Path $state | Out-Null
    $marker = Join-Path $state 'upgrade-test.txt'
    $token = [guid]::NewGuid().ToString()
    Set-Content -LiteralPath $marker -Value $token
    $bad = Join-Path $work 'incomplete.msix'
    [IO.File]::WriteAllBytes($bad, [byte[]](80,75,3,4))
    $rejected = $false
    try { Add-AppxPackage -Path $bad -ErrorAction Stop } catch { $rejected = $true }
    if (!$rejected) { throw 'Invalid package accepted' }
    Confirm-InstalledPackage '1.0.0.0' | Out-Null
    Add-AppxPackage -Path $next
    $new = Confirm-InstalledPackage '1.0.1.0'
    if ($old.PackageFamilyName -ne $new.PackageFamilyName -or (Get-Content -LiteralPath $marker) -ne $token) {
        throw 'Upgrade lost the LocalState marker'
    }
    Remove-AppxPackage -Package $new.PackageFullName
    if (Get-AppxPackage -Name $name) { throw 'Package still installed' }
    Add-AppxPackage -Path $next
    Confirm-InstalledPackage '1.0.1.0' | Out-Null
    Write-Host 'Verified failed install recovery, upgrade, LocalState, removal and clean reinstall'
} finally {
    try {
        Get-AppxPackage -Name $name | Where-Object Publisher -CEQ $subject | Remove-AppxPackage
    } finally {
        if ($cert) {
            $peer = "Cert:\LocalMachine\TrustedPeople\$($cert.Thumbprint)"
            if (Test-Path $peer) { Remove-Item -LiteralPath $peer }
            Remove-Item -LiteralPath "Cert:\CurrentUser\My\$($cert.Thumbprint)" -DeleteKey
            Write-Host 'Removed the ephemeral test certificate and private key'
        }
    }
}
