# Run at the repository root with the reviewed third-party notices for this dependency set.
param(
    [Parameter(Mandatory=$true)][string]$Notices,
    [string]$SigningThumbprint,
    [uri]$TimestampUrl,
    [switch]$StoreTest,
    [string]$StoreIdentity
)
$ErrorActionPreference = 'Stop'
$signedBuild = $PSBoundParameters.ContainsKey('SigningThumbprint') -or $PSBoundParameters.ContainsKey('TimestampUrl')
$storeBuild = $StoreTest -or $PSBoundParameters.ContainsKey('StoreIdentity')
if ($storeBuild) {
    if ($signedBuild -or ($StoreTest -and $PSBoundParameters.ContainsKey('StoreIdentity'))) {
        throw 'Choose one of signed ZIP, Store identity or Store test.'
    }
    if (!$StoreTest -and [string]::IsNullOrWhiteSpace($StoreIdentity)) { throw 'Missing Store identity.' }
}
if ($signedBuild) {
    if ($SigningThumbprint -notmatch '^[a-fA-F0-9]{40}$' -or !$TimestampUrl.IsAbsoluteUri -or
        $TimestampUrl.Scheme -notin @('https', 'http') -or $TimestampUrl.UserInfo) {
        throw 'Provide both a signing certificate thumbprint and an RFC 3161 timestamp URL.'
    }
    $cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert | Where-Object Thumbprint -eq $SigningThumbprint
    if (!$cert.HasPrivateKey -or $cert.NotBefore -gt (Get-Date) -or $cert.NotAfter -le (Get-Date)) {
        throw 'No current code signing certificate with a private key matching this thumbprint.'
    }
    $tool = (Get-Command signtool.exe -CommandType Application -ErrorAction Stop).Source
}

function Assert-SnapperSignature([string]$Path) {
    & $tool verify /pa /tw $Path
    if ($LASTEXITCODE -ne 0) { throw 'SignTool verification failed.' }
    $sig = Get-AuthenticodeSignature -LiteralPath $Path
    if ($sig.Status -ne 'Valid' -or $sig.SignatureType -ne 'Authenticode' -or
        $sig.SignerCertificate.Thumbprint -ne $SigningThumbprint -or !$sig.TimeStamperCertificate) {
        throw 'Check the signature, publisher certificate and timestamp.'
    }
}
$hostLine = rustc -vV | Where-Object { $_ -match '^host:' }
if ($hostLine -ne 'host: x86_64-pc-windows-gnu') { throw 'Expected Windows x64 GNU toolchain.' }
$meta = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'Cannot read Cargo metadata.' }
$version = $meta.packages[0].version
if (!$signedBuild -and !$storeBuild -and $version -notmatch '-preview\.\d+$') {
    throw 'Only preview versions may be packaged without a signing certificate.'
}
$lines = Get-Content -LiteralPath $Notices -Encoding UTF8
$tree = cargo tree --locked --prefix none -e normal,build -f '{p}' | Sort-Object -Unique
if ($LASTEXITCODE -ne 0 -or !$tree) { throw 'Cannot read dependency tree.' }
$deps = @($tree | ForEach-Object {
    if ($_ -notmatch '^(\S+) v(\S+)') { throw "Unknown dependency: $_" }
    if ($Matches[1] -ne 'snapperdrop') {
        "https://crates.io/crates/$($Matches[1])/$($Matches[2])"
    }
} | Sort-Object -Unique)
foreach ($url in $deps) {
    if ($lines -notcontains $url) { throw "Missing notice: $url" }
}
Write-Output "Matched $($deps.Count) dependency versions"
$env:RUSTFLAGS = "-Clink-self-contained=yes -Clink-arg=-Wl,--stack,16777216 --remap-path-prefix=$PWD=/snapperdrop"
cargo test --locked --release --quiet
if ($LASTEXITCODE -ne 0) { throw 'Release tests failed.' }
cargo rustc --locked --release --bin snapperdrop -- -Cstrip=symbols
if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
$exe = Join-Path $meta.target_directory 'release\snapperdrop.exe'
$bytes = [IO.File]::ReadAllBytes($exe)
$ascii = [Text.Encoding]::ASCII.GetString($bytes)
if (!$ascii.Contains($version) -or $ascii -match '(?i)[A-Z][:_][\\/_]Users[\\/_]' -or
    [Text.Encoding]::Unicode.GetString($bytes) -match '(?i)[A-Z]:\\Users\\') {
    throw 'Check binary version or exposed build paths.'
}
$out = Join-Path $PWD ("artifacts\windows-{0}-{1}" -f $version, (Get-Date -Format yyyyMMdd-HHmmss))
$stage = Join-Path $out 'stage'
New-Item -ItemType Directory -Path $stage | Out-Null
Copy-Item -LiteralPath $exe -Destination "$stage\SnapperDrop.exe"
if ($signedBuild) {
    # Select only the requested certificate. Its key stays with the Windows provider.
    & $tool sign /s My /sha1 $SigningThumbprint /fd SHA256 /tr $TimestampUrl.AbsoluteUri /td SHA256 "$stage\SnapperDrop.exe"
    if ($LASTEXITCODE -ne 0) { throw 'Signing or timestamping failed.' }
    Assert-SnapperSignature "$stage\SnapperDrop.exe"
}
Copy-Item -LiteralPath "$(rustc --print sysroot)\share\doc\rust\COPYRIGHT-library.html" -Destination $stage
$guide = Get-Content -LiteralPath docs\START.txt -Raw -Encoding UTF8
$status = if ($signedBuild) { 'Signed' } else { 'Unsigned' }
Set-Content -LiteralPath "$stage\START.txt" -Value ("Authenticode: $status" + [Environment]::NewLine + $guide) -NoNewline -Encoding UTF8
$lines[0] = "SnapperDrop $version / Windows x64"
$lines | Set-Content -LiteralPath "$stage\THIRD-PARTY-NOTICES.txt" -Encoding UTF8
if ($storeBuild) {
    & "$PSScriptRoot\store-msix.ps1" -Stage $stage -IdentityFile $StoreIdentity -TestIdentity:$StoreTest
    return
}
$zip = Join-Path $out 'SnapperDrop-Windows-x64.zip'
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip)
$check = Join-Path $out 'extracted'
[IO.Compression.ZipFile]::ExtractToDirectory($zip, $check)
if (@(Get-ChildItem -LiteralPath $check).Count -ne 4) { throw 'Unexpected ZIP contents.' }
$binary = Get-Item -LiteralPath "$check\SnapperDrop.exe"
if ($signedBuild) { Assert-SnapperSignature $binary.FullName }
if ($binary.VersionInfo.ProductName -ne 'SnapperDrop' -or $binary.VersionInfo.ProductVersion -ne $version) {
    throw 'Missing or incorrect Windows product metadata.'
}
Add-Type -AssemblyName System.Drawing
$icon = [Drawing.Icon]::ExtractAssociatedIcon($binary.FullName)
if (!$icon) { throw 'Missing Windows application icon.' }
$bitmap = $icon.ToBitmap()
try {
    # Check both brand colors across the icon, independent of the shell's DPI.
    $mint = 0
    $shell = 0
    for ($y = 0; $y -lt $bitmap.Height; $y++) {
        for ($x = 0; $x -lt $bitmap.Width; $x++) {
            $pixel = $bitmap.GetPixel($x, $y)
            if ($pixel.A -lt 240) { continue }
            if ($pixel.R -eq 115 -and $pixel.G -eq 239 -and $pixel.B -eq 176) { $mint++ }
            if ($pixel.R -eq 4 -and $pixel.G -eq 47 -and $pixel.B -eq 51) { $shell++ }
        }
    }
    $area = $bitmap.Width * $bitmap.Height
    if ($mint -lt $area * 0.25 -or $shell -lt $area * 0.06) {
        throw 'Unexpected SnapperDrop icon. Review the packaged executable.'
    }
} finally {
    $bitmap.Dispose()
    $icon.Dispose()
}
foreach ($file in Get-ChildItem -LiteralPath $stage -File) {
    $extracted = Join-Path $check $file.Name
    if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne (Get-FileHash -LiteralPath $extracted).Hash) {
        throw "ZIP mismatch for $($file.Name)"
    }
}
$hash = (Get-FileHash -LiteralPath $zip).Hash.ToLowerInvariant()
"$hash  SnapperDrop-Windows-x64.zip" | Set-Content -LiteralPath "$out\SHA256SUMS.txt" -Encoding ASCII
Write-Output $zip
Write-Output $hash
