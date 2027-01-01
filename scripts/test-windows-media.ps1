# Offline Windows smoke test for locally built, trusted candidate archives only.
# Use the release-mode Rust library test executable compiled from the same source.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Candidates,
    [Parameter(Mandatory)][string] $LibraryTests
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$makeappx = (Get-Command makeappx.exe -CommandType Application).Source
$tests = (Get-Item -LiteralPath $LibraryTests).FullName
$root = (Get-Item -LiteralPath $Candidates).FullName

function Confirm-LocalArchive([string]$channel, [string]$name) {
    $dir = Join-Path $root $channel
    $path = Join-Path $dir $name
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ((Get-Content -LiteralPath (Join-Path $dir 'SHA256SUMS.txt') -Raw).TrimEnd() -cne "$hash  $name") {
        throw "Archive digest failed for $channel"
    }
    return $path
}

# Decode the impulses from Audio::synthetic_pair. The two input tracks have
# independent markers at sample offsets 1000 and 18000 in both channels.
function Confirm-Audio([string]$dir) {
    $encoder = Join-Path $dir 'ffmpeg.exe'
    $sound = Join-Path $dir 'audio-test.mp4'
    $muted = Join-Path $dir 'muted-review.mp4'
    $decoded = Join-Path $dir 'audio-test.pcm'
    & $encoder -nostdin -v error -xerror -i $sound -map 0:a:0 -ar 48000 -ac 2 -f s16le $decoded
    if ($LASTEXITCODE) { throw 'Synthetic AAC decoding failed' }
    $pcm = [IO.File]::ReadAllBytes($decoded)
    if ($pcm.Length -lt 48000 * 4) { throw 'Short synthetic PCM' }
    foreach ($offset in 1000,18000) {
        foreach ($channel in 0,1) {
            $peak = 0
            for ($i = $offset-8; $i -le $offset+8; $i++) {
                $value = [Math]::Abs([int][BitConverter]::ToInt16($pcm, 4 * $i + 2 * $channel))
                if ($value -gt $peak) { $peak = $value }
            }
            if ($peak -lt 500) { throw "Missing pulse $offset on channel $channel" }
        }
    }
    $frames = & $encoder -nostdin -v error -xerror -i $muted -map 0 -c copy -f framehash -
    if ($LASTEXITCODE -or !($frames -match '^#media_type \d+: video') -or
        ($frames -match '^#media_type \d+: audio')) { throw 'Expected video only in the muted export' }
    Write-Output 'Decoded both stereo impulses and verified a video-only review'
}

$base = Confirm-LocalArchive 'windows-x64' 'SnapperDrop-Windows-x64.zip'
$zip = Confirm-LocalArchive 'windows-media-x64' 'SnapperDrop-Media-Windows-x64.zip'
$msix = Confirm-LocalArchive 'windows-media-localtest-x64' 'SnapperDrop-Media-LocalTest-x64.msix'
$parent = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$work = Join-Path $parent ('snapper-media-' + [guid]::NewGuid().ToString('N'))
$original = @{}
foreach ($key in 'Path','SNAPPERDROP_FFMPEG','SNAPPERDROP_VIDEO_SAMPLE') {
    $original[$key] = [Environment]::GetEnvironmentVariable($key, 'Process')
}
New-Item -ItemType Directory -Path $work | Out-Null
try {
    Expand-Archive -LiteralPath $base -DestinationPath "$work\base"
    Expand-Archive -LiteralPath $zip -DestinationPath "$work\zip"
    & $makeappx unpack /p $msix /d "$work\msix" /o | Out-Null
    if ($LASTEXITCODE) { throw 'MakeAppx failed' }
    $app = (Get-FileHash -LiteralPath "$work\base\SnapperDrop.exe").Hash
    $env:Path = "$env:WINDIR\System32;$env:WINDIR"
    Remove-Item Env:SNAPPERDROP_FFMPEG,Env:SNAPPERDROP_VIDEO_SAMPLE -ErrorAction SilentlyContinue
    if (Get-Command ffmpeg.exe -ErrorAction SilentlyContinue) { throw 'Unexpected FFmpeg in PATH' }
    foreach ($format in 'zip','msix') {
        $dir = Join-Path $work $format
        if ((Get-FileHash -LiteralPath "$dir\SnapperDrop.exe").Hash -ne $app) { throw 'App mismatch' }
        if ((Get-FileHash -LiteralPath "$dir\ffmpeg.exe").Hash -ne
            'ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07') {
            throw 'Encoder mismatch'
        }
        foreach ($file in 'MEDIA.txt','FFmpeg-GPLv3.txt','FFmpeg-README.txt','THIRD-PARTY-NOTICES.txt') {
            if ((Get-Item -LiteralPath "$dir\$file").Length -eq 0) { throw "Empty $file" }
        }
        $env:SNAPPERDROP_VIDEO_SAMPLE = $dir
        Copy-Item -LiteralPath $tests -Destination "$dir\library-tests.exe"
        foreach ($case in 'recording_pipeline','mute_by_default_and_mux_only_selected_audio',
                 'static_audio_review_includes_the_last_second','webm_record_export_and_safe_share',
                 'webm_trim_has_no_frames_from_outside_the_range','encoder_auto_probe_and_record') {
            $result = & "$dir\library-tests.exe" --exact "storage::video::tests::$case" --ignored
            if ($LASTEXITCODE -or !($result -match 'test result: ok\. 1 passed; 0 failed')) {
                $result | Out-Host
                throw "$format failed $case"
            }
            Write-Output "$format passed $case"
            if ($case -eq 'mute_by_default_and_mux_only_selected_audio') { Confirm-Audio $dir }
        }
    }
} finally {
    foreach ($key in $original.Keys) {
        [Environment]::SetEnvironmentVariable($key, $original[$key], 'Process')
    }
    $resolved = (Resolve-Path -LiteralPath $work).ProviderPath
    if ($resolved -eq $work -and (Split-Path -Parent $resolved) -eq $parent.TrimEnd('\')) {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
