// A standalone CI harness. Only the window created by this process can be
// selected. No permission request, audio capture, or input monitoring.
#import "../src/platform/native/macos/recording.m"
#include <assert.h>

@interface SDTestView : NSView
@property BOOL blue;
@property int counter;
@end
@implementation SDTestView
- (void)drawRect:(NSRect)rect {
    [(self.blue ? NSColor.blueColor : NSColor.greenColor) setFill];
    NSRectFill(self.bounds);
    for (int bit=0; bit<6; bit++) {
        [(self.counter & (1<<bit) ? NSColor.whiteColor : NSColor.blackColor) setFill];
        NSRectFill(NSMakeRect(24 + bit*24, 74, 20, 32));
    }
}
@end

static void pump(void) {
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.02]];
}

// When the host already has permission, test the real start, stop and restart
// path. Never open a display stream or fall back to a different window.
API_AVAILABLE(macos(13.0))
static SDRecorder *windowRecorder(NSWindow *window) {
    if (!CGPreflightScreenCaptureAccess()) {
        fprintf(stderr, "No ScreenCaptureKit permission. Using only the AppKit view fixture.\n");
        return nil;
    }
    __block SCShareableContent *content = nil;
    [SCShareableContent getShareableContentExcludingDesktopWindows:YES onScreenWindowsOnly:YES
        completionHandler:^(SCShareableContent *value, NSError *error) {
            dispatch_async(dispatch_get_main_queue(), ^{ content = value; });
        }];
    for (int i=0; i<300 && !content; ++i) pump();
    assert(content);
    for (SCWindow *w in content.windows) {
        if (w.windowID != window.windowNumber ||
            w.owningApplication.processID != NSProcessInfo.processInfo.processIdentifier) continue;
        SDRecorder *rec = [SDRecorder new];
        rec.owner = w.owningApplication.processID;
        rec.windowID = w.windowID;
        rec.windowBounds = w.frame;
        rec.filter = [[SCContentFilter alloc] initWithDesktopIndependentWindow:w];
        rec.config = [SCStreamConfiguration new];
        rec.config.width = 320;
        rec.config.height = 180;
        rec.config.pixelFormat = kCVPixelFormatType_32BGRA;
        rec.config.showsCursor = NO;
        rec.config.capturesAudio = NO;
        return rec;
    }
    assert(0 && "Missing our synthetic window");
    return nil;
}

int main(void) {
    @autoreleasepool {
        if (@available(macOS 13.0, *)) {
            [NSApplication sharedApplication];
            [NSApp finishLaunching];
            NSRect r = NSMakeRect(0, 0, 320, 180);
            NSWindow *win = [[NSWindow alloc] initWithContentRect:r styleMask:NSWindowStyleMaskBorderless
                backing:NSBackingStoreBuffered defer:NO];
            win.releasedWhenClosed = NO;
            win.hasShadow = NO;
            SDTestView *view = [[SDTestView alloc] initWithFrame:r];
            win.contentView = view;
            [win center];
            [win orderFrontRegardless];
            pump();
            SDRecorder *rec = windowRecorder(win);
            NSMutableData *rgba = [NSMutableData dataWithLength:320*180*4];
            for (int frame=0; frame<60; ++frame) {
                int phase = frame / 30;
                view.counter = frame;
                view.blue = phase == 1;
                [view setNeedsDisplay:YES];
                [win display];
                pump();
                if (rec) {
                    BOOL received = NO;
                    for (int i=0; i<250; ++i) {
                        int result = sd_frame((__bridge void *)rec, rgba.mutableBytes, rgba.length);
                        assert(result >= 0);
                        if (result == 1) {
                            const uint8_t *line = (const uint8_t *)rgba.bytes + 90*320*4;
                            const uint8_t *p = line + 240*4;
                            int seen = 0;
                            for (int bit=0; bit<6; bit++)
                                if (line[(34+bit*24)*4] > 127) seen |= 1<<bit;
                            if (p[phase+1] > 200 && p[2-phase] < 60 && seen == frame) { received = YES; break; }
                        }
                        pump();
                    }
                    assert(received);
                    if (frame == 29 || frame == 59)
                        assert(sd_frame((__bridge void *)rec, NULL, 0) == 0 && !rec.frame);
                } else {
                    NSBitmapImageRep *bitmap = [view bitmapImageRepForCachingDisplayInRect:view.bounds];
                    assert(bitmap);
                    [view cacheDisplayInRect:view.bounds toBitmapImageRep:bitmap];
                    CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
                    CGContextRef ctx = CGBitmapContextCreate(rgba.mutableBytes, 320, 180, 8, 320*4, space,
                        kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
                    assert(ctx);
                    CGContextDrawImage(ctx, NSRectToCGRect(r), bitmap.CGImage);
                    CGContextRelease(ctx);
                    CGColorSpaceRelease(space);
                }
                assert(fwrite(rgba.bytes, 1, rgba.length, stdout) == rgba.length);
            }
            [win orderOut:nil];
            fprintf(stderr, "Tested window source: %s\n", rec ? "ScreenCaptureKit" : "AppKit");
            return 0;
        }
        return 1;
    }
}
