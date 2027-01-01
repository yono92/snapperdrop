// Validate the four ten-minute lab recordings. Audio is generated entirely
// inside a private PulseAudio server. Positive offsets mean sound came later.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { dirname, join } from 'node:path'

const ffmpeg = process.env.SNAPPERDROP_FFMPEG || 'ffmpeg'
const ffprobe = process.env.SNAPPERDROP_FFPROBE || (process.env.SNAPPERDROP_FFMPEG
  ? join(dirname(ffmpeg), process.platform === 'win32' ? 'ffprobe.exe' : 'ffprobe') : 'ffprobe')
const directory = process.argv[2]
assert(directory, 'Pass the directory containing sync-*.mp4')

function inspect(file, start, args) {
  return execFileSync(ffmpeg, ['-nostdin', '-v', 'error', '-xerror', '-ss', String(start),
    '-i', file, '-t', '14', ...args, '-'], { maxBuffer: 4 * 1024 * 1024, windowsHide: true })
}

// The visual source flashes for 200 ms each second. Sound consists of a
// single 2 ms impulse per second. Ignore codec ringing near the same onset.
function onsets(count, rate, active) {
  const found = []
  let last = -rate
  for (let i = 0; i < count; i++) {
    if (!active(i)) continue
    if (i - last > rate / 4) found.push(1000 * i / rate)
    last = i
  }
  return found
}

for (const name of ['silent', 'mic', 'output', 'mix']) {
  const file = join(directory, 'sync-' + name + '.mp4')
  const streams = JSON.parse(execFileSync(ffprobe, ['-v', 'error', '-show_streams', '-of', 'json', file])).streams
  const [video, audio] = streams
  assert.equal(streams.length, name === 'silent' ? 1 : 2)
  assert.equal(video.codec_name, 'h264')
  assert.equal(video.avg_frame_rate, '30/1')
  assert(Math.abs(+video.duration - 600) < 0.15)
  if (audio) {
    assert.equal(audio.codec_name, 'aac')
    assert.equal(audio.channels, 2)
    assert(Math.abs(+audio.duration - +video.duration) < 0.1)
  }
  for (const start of [3, 280, 303, 580]) {
    const frames = inspect(file, start, ['-an', '-vf', 'scale=1:1,format=gray', '-f', 'rawvideo'])
    const flashes = onsets(frames.length, 30, i => frames[i] > 125).filter(t => t > 500 && t < 13500)
    assert(flashes.length >= 12, name + ' missing flashes')
    if (!audio) continue
    const pcm = inspect(file, start, ['-vn', '-ac', '2', '-ar', '48000', '-f', 's16le'])
    for (const [channel, expected] of [[0, name !== 'output'], [1, name !== 'mic']]) {
      const pulses = onsets(pcm.length / 4, 48000, i => Math.abs(pcm.readInt16LE(i * 4 + 2 * channel)) > 300)
      if (!expected) {
        assert.equal(pulses.length, 0, name + ' unexpected signal on channel ' + channel)
        continue
      }
      assert(pulses.length >= 12, name + ' missing audio pulses')
      const offsets = flashes.map(t => pulses.map(p => p - t).sort((a, b) => Math.abs(a) - Math.abs(b))[0])
      const worst = Math.max(...offsets.map(Math.abs))
      console.log(JSON.stringify({ name, start, channel, events: offsets.length,
        minMs: +Math.min(...offsets).toFixed(1), maxMs: +Math.max(...offsets).toFixed(1) }))
      if (worst > 100) process.exitCode = 1
    }
  }
  console.log(name, 'duration', video.duration, 'audio streams', streams.length - 1)
}
