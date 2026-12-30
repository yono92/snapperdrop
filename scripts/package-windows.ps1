# Run at the repository root with the reviewed third-party notices for this dependency set.
param([Parameter(Mandatory=$true)][string]$Notices)
$ErrorActionPreference = 'Stop'
$hostLine = rustc -vV | Where-Object { $_ -match '^host:' }
if ($hostLine -ne 'host: x86_64-pc-windows-gnu') { throw 'Expected Windows x64 GNU toolchain.' }
$meta = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'Cannot read Cargo metadata.' }
$version = $meta.packages[0].version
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
Copy-Item -LiteralPath "$(rustc --print sysroot)\share\doc\rust\COPYRIGHT-library.html" -Destination $stage
Copy-Item -LiteralPath docs\START.txt -Destination $stage
$lines[0] = "SnapperDrop $version / Windows x64"
$lines | Set-Content -LiteralPath "$stage\THIRD-PARTY-NOTICES.txt" -Encoding UTF8
$zip = Join-Path $out 'SnapperDrop-Windows-x64.zip'
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip)
$check = Join-Path $out 'extracted'
[IO.Compression.ZipFile]::ExtractToDirectory($zip, $check)
if (@(Get-ChildItem -LiteralPath $check).Count -ne 4) { throw 'Unexpected ZIP contents.' }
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
