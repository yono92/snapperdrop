// Exercise the native capture callback with a real Core Media sample on a
// hosted Mac. This path never opens a screen, a device, or an input monitor.
#define SD_TEST_SAMPLE 1
#import "../src/platform/native/macos/recording.m"
#include <assert.h>

int main(void) {
    @autoreleasepool {
        if (@available(macOS 13.0, *)) {
            float signal[]={0.5f,-0.5f,1,-1};
            AudioBufferList stereo={.mNumberBuffers=1,.mBuffers={{2,sizeof(signal),signal}}};
            int16_t pcm[4]={0};
            assert(sd_stereo(&stereo,2,pcm));
            assert(pcm[0]>16000 && pcm[1]<-16000 && pcm[2]==32767 && pcm[3]==-32767);
            assert(!sd_stereo(&stereo,3,pcm));
            const size_t width = 13, height = 5;
            CVPixelBufferRef pixels = NULL;
            NSDictionary *attrs = @{(__bridge NSString *)kCVPixelBufferBytesPerRowAlignmentKey: @64};
            assert(CVPixelBufferCreate(NULL, width, height, kCVPixelFormatType_32BGRA,
                                       (__bridge CFDictionaryRef)attrs, &pixels) == kCVReturnSuccess);
            assert(CVPixelBufferLockBaseAddress(pixels, 0) == kCVReturnSuccess);
            size_t stride = CVPixelBufferGetBytesPerRow(pixels);
            assert(stride > width * 4);
            uint8_t *base = CVPixelBufferGetBaseAddress(pixels);
            for (size_t y = 0; y < height; ++y) {
                for (size_t x = 0; x < width; ++x) {
                    uint8_t *p = base + y * stride + x * 4;
                    p[0] = 12 + x;
                    p[1] = 20 + y;
                    p[2] = 98;
                    p[3] = 0;
                }
            }
            CVPixelBufferUnlockBaseAddress(pixels, 0);
            CMVideoFormatDescriptionRef format = NULL;
            assert(CMVideoFormatDescriptionCreateForImageBuffer(NULL, pixels, &format) == noErr);
            CMSampleTimingInfo timing = {CMTimeMake(1, 30), kCMTimeZero, kCMTimeInvalid};
            CMSampleBufferRef sample = NULL;
            assert(CMSampleBufferCreateReadyWithImageBuffer(NULL, pixels, format, &timing, &sample) == noErr);
            SDRecorder *rec = [SDRecorder new];
            rec.config = [SCStreamConfiguration new];
            rec.config.width = width;
            rec.config.height = height;
            // Feed timestamped PCM through Core Media without accessing any device.
            void *handle = (__bridge void *)rec;
            assert(!rec.config.capturesAudio);
            assert(sd_enable_audio(handle) && rec.config.capturesAudio && rec.config.excludesCurrentProcessAudio);
            AudioStreamBasicDescription asbd = {
                .mSampleRate = 48000, .mFormatID = kAudioFormatLinearPCM,
                .mFormatFlags = kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
                .mBytesPerPacket = 8, .mFramesPerPacket = 1, .mBytesPerFrame = 8,
                .mChannelsPerFrame = 2, .mBitsPerChannel = 32
            };
            CMAudioFormatDescriptionRef description = NULL;
            CMBlockBufferRef data = NULL;
            CMSampleBufferRef audio = NULL;
            assert(CMAudioFormatDescriptionCreate(NULL, &asbd, 0, NULL, 0, NULL, NULL, &description) == noErr);
            assert(CMBlockBufferCreateWithMemoryBlock(NULL, signal, sizeof(signal), kCFAllocatorNull, NULL,
                0, sizeof(signal), 0, &data) == noErr);
            CMTime stamp = CMClockGetTime(CMClockGetHostTimeClock());
            assert(CMAudioSampleBufferCreateReadyWithPacketDescriptions(NULL, data, description, 2,
                stamp, NULL, &audio) == noErr);
            [rec acceptAudio:audio];
            uint64_t age = 0;
            int16_t result[4] = {0};
            assert(CMSampleBufferGetNumSamples(audio) == 2);
            assert(!rec.failed);
            assert(rec.pcm.length == sizeof(result));
            assert(fabs(rec.firstAudioTime - CMTimeGetSeconds(stamp)) < 0.001);
            assert(sd_audio(handle, result, 4, &age) == 4);
            assert(!memcmp(result, pcm, sizeof(result)));
            assert(sd_audio(handle, result, 4, &age) == 0);
            [rec acceptAudio:audio];
            [rec stop];
            assert(sd_audio(handle, result, 4, &age) == 0);
            CFRelease(audio);
            CFRelease(data);
            CFRelease(description);
            puts("Verified synthetic timestamped stereo PCM and discarded paused audio");
            // Invoke the delegate directly without starting a capture stream.
            [rec stream:nil didOutputSampleBuffer:sample ofType:SCStreamOutputTypeAudio];
            assert(!rec.frame);
            [rec stream:nil didOutputSampleBuffer:sample ofType:SCStreamOutputTypeScreen];
            assert(rec.frame.length == width * height * 4);
            const uint8_t *rgba = rec.frame.bytes;
            for (size_t y = 0; y < height; ++y) {
                for (size_t x = 0; x < width; ++x) {
                    const uint8_t *p = rgba + (y * width + x) * 4;
                    assert(p[0] == 98 && p[1] == 20 + y && p[2] == 12 + x && p[3] == 255);
                }
            }
            assert(sd_frame((__bridge void *)rec, NULL, 0) == 0 && !rec.frame);
            rec.config.width = width + 1;
            [rec stream:nil didOutputSampleBuffer:sample ofType:SCStreamOutputTypeScreen];
            assert(!rec.frame);
            rec.config.width = width;
            CMSampleBufferInvalidate(sample);
            [rec stream:nil didOutputSampleBuffer:sample ofType:SCStreamOutputTypeScreen];
            assert(!rec.frame);
            CFRelease(sample);
            CFRelease(format);
            CVPixelBufferRelease(pixels);
            puts("Passed native BGRA conversion, row padding, pause and invalid sample checks");
            return 0;
        }
        return 1;
    }
}
