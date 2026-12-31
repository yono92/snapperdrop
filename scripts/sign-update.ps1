# Sign the portable Windows feed with the per-user Windows CNG signing key.
[CmdletBinding(DefaultParameterSetName='Sign')]
param(
    [Parameter(Mandatory,ParameterSetName='Init')][switch]$Initialize,
    [Parameter(Mandatory,ParameterSetName='Sign')][string]$PackageDirectory
)
$ErrorActionPreference = 'Stop'
$keyName = 'SnapperDrop.Windows.Update.v1'
$pin = Join-Path $PSScriptRoot '..\src\updates\public-key.hex'
function ConvertTo-SnapperHex([byte[]]$Bytes) {
    [BitConverter]::ToString($Bytes).Replace('-', '').ToLowerInvariant()
}
if ($Initialize -and ![Security.Cryptography.CngKey]::Exists($keyName)) {
    if (Test-Path -LiteralPath $pin) { throw 'Key already pinned. Use the original Windows account.' }
    $options = [Security.Cryptography.CngKeyCreationParameters]::new()
    $options.KeyUsage = [Security.Cryptography.CngKeyUsages]::Signing
    $options.ExportPolicy = [Security.Cryptography.CngExportPolicies]::None
    $key = [Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::ECDsaP256, $keyName, $options)
} else {
    $key = [Security.Cryptography.CngKey]::Open($keyName)
}
try {
    $pub = ConvertTo-SnapperHex $key.Export([Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
    if ($Initialize -and !(Test-Path -LiteralPath $pin)) {
        Set-Content -LiteralPath $pin -Encoding ASCII -Value $pub
    }
    if ((Get-Content -LiteralPath $pin -Raw).Trim() -cne $pub) { throw 'Wrong update signing key.' }
    if ($Initialize) { Write-Output 'Windows update public key pinned.'; return }

    $dir = (Resolve-Path -LiteralPath $PackageDirectory).Path
    $zip = Get-Item -LiteralPath (Join-Path $dir 'SnapperDrop-Windows-x64.zip')
    $exe = Get-Item -LiteralPath (Join-Path $dir 'extracted\SnapperDrop.exe')
    $version = $exe.VersionInfo.ProductVersion
    if ($exe.VersionInfo.ProductName -ne 'SnapperDrop' -or $version -cnotmatch '^\d+\.\d+\.\d+(-preview\.\d+)?$') {
        throw 'Invalid product or version.'
    }
    $sum = (Get-FileHash -LiteralPath $zip.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    if ((Get-Content -LiteralPath "$dir\SHA256SUMS.txt" -Raw).Trim() -cne "$sum  $($zip.Name)") {
        throw 'ZIP checksum mismatch.'
    }
    $binary = (Get-FileHash -LiteralPath $exe.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $message = @('SnapperDrop-Windows-x64-v1', $version, $zip.Length, $sum, $binary) -join [char]10
    $signer = [Security.Cryptography.ECDsaCng]::new($key)
    try {
        $signer.HashAlgorithm = [Security.Cryptography.CngAlgorithm]::Sha256
        $signature = $signer.SignData([Text.Encoding]::ASCII.GetBytes($message))
        if (!$signer.VerifyData([Text.Encoding]::ASCII.GetBytes($message), $signature)) { throw 'Bad signature.' }
    } finally { $signer.Dispose() }
    $feed = [ordered]@{
        version = $version
        size = $zip.Length
        sha256 = $sum
        exe_sha256 = $binary
        signature = ConvertTo-SnapperHex $signature
    }
    $feed | ConvertTo-Json | Set-Content -LiteralPath "$dir\windows-x64.json" -Encoding ASCII
    Write-Output "$dir\windows-x64.json"
} finally { $key.Dispose() }
