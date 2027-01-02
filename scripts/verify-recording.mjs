// Run with Node and a local FFmpeg/ffprobe pair. No network access is needed.
import assert from 'node:assert/strict'
import { spawn, execFileSync } from 'node:child_process'
import { statSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
const ffmpeg = process.env.SNAPPERDROP_FFMPEG || 'ffmpeg'
const ffprobe = process.env.SNAPPERDROP_FFPROBE || (process.env.SNAPPERDROP_FFMPEG
  ? join(dirname(ffmpeg), process.platform === 'win32' ? 'ffprobe.exe' : 'ffprobe') : 'ffprobe')

async function inspect(file) {
  const name = basename(file)
  const matrix = /^matrix-(15|30|60)-(17|23|30)\.mp4$/.exec(name)
  assert(matrix || ['pause-1080p.mp4','endurance.mp4'].includes(name), 'Choose a numbered synthetic sample')
  const [fps, seconds, bits] = matrix ? [+matrix[1],60,12] :
    name === 'endurance.mp4' ? [30,1800,16] : [30,20,10]
  const [stream,extra] = JSON.parse(execFileSync(ffprobe,['-v','error','-show_streams','-of','json',file])).streams
  assert(!extra && stream.codec_name === 'h264')
  assert.equal(stream.width, matrix ? 640 : 1920)
  assert.equal(stream.height, matrix ? 360 : 1080)
  assert.equal(stream.avg_frame_rate, fps + '/1')
  assert(Math.abs(+stream.duration - seconds) <= .25)
  // Each 16x16 square holds a single counter bit. Downscale to one byte per bit.
  const decoder = spawn(ffmpeg, ['-nostdin','-v','error','-xerror','-i',file,'-vf',
    `crop=${bits * 16}:16:0:32,scale=${bits}:1:flags=area,format=gray`,
    '-f','rawvideo','-'],{stdio:['ignore','pipe','inherit'],windowsHide:true})
  const done = new Promise((resolve,reject) => {
    decoder.on('error',reject)
    decoder.on('close',resolve)
  })
  const chunks = []
  for await (const chunk of decoder.stdout) chunks.push(chunk)
  assert.equal(await done,0)
  const pixels = Buffer.concat(chunks)
  const frames = +stream.nb_frames
  assert.equal(pixels.length,frames * bits)
  let previous = 0, distinct = 0, longest = 0, repeated = 0
  let firstRepeatFrame = null, skippedCounters = 0
  // Inspect the transition separately from scheduling delays at startup.
  const resume = name === 'pause-1080p.mp4'
    ? {frame: 10 * fps, duplicates: 0, skippedCounters: 0} : null
  for(let i=0;i<pixels.length;i+=bits){
    let n=0
    for(let j=0;j<bits;j++) n |= Number(pixels[i+j]>127)<<j
    assert(n>0 && n>=previous, `${name} invalid counter at frame ${i/bits}`)
    const atResume = resume && Math.abs(i / bits - resume.frame) <= 1
    if (n !== previous) {
      if (previous) skippedCounters += n - previous - 1
      if (atResume) resume.skippedCounters += n - previous - 1
      distinct++
      repeated = 0
    } else {
      if (atResume) resume.duplicates++
      firstRepeatFrame ??= i / bits
      repeated++
    }
    longest=Math.max(longest,repeated)
    previous=n
  }
  const effective=distinct / +stream.duration
  console.log(JSON.stringify({name,seconds:+stream.duration,frames,distinct,duplicates:frames-distinct,
    longestRepeat:longest,firstRepeatFrame,skippedCounters,resume,effectiveFPS:+effective.toFixed(3),bytes:statSync(file).size}))
  if (Math.abs(effective - fps) > .05*fps) process.exitCode=1
}

assert(process.argv.length>2,'Pass one or more numbered samples')
for(const file of process.argv.slice(2)) await inspect(file)
