// Native macOS picker. The recording worker never draws UI on its own thread.
#import <AppKit/AppKit.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <ApplicationServices/ApplicationServices.h>
#import <Carbon/Carbon.h>

@interface SDPanel : NSPanel
@end
@implementation SDPanel
- (BOOL)canBecomeKeyWindow { return YES; }
@end

@interface SDSelection : NSView
@property int mode;
@property NSPoint anchor;
@property NSRect highlight;
@property BOOL dragging;
@property(copy) void (^finish)(NSScreen *, NSRect);
@end

@implementation SDSelection
- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)acceptsFirstMouse:(NSEvent *)e { return YES; }
- (void)keyDown:(NSEvent *)e { if (e.keyCode==53) self.finish(nil, NSZeroRect); }
- (void)rightMouseDown:(NSEvent *)e { self.finish(nil,NSZeroRect); }
- (void)mouseDown:(NSEvent *)e {
    self.anchor=e.locationInWindow;
    self.dragging=YES;
}
- (void)mouseDragged:(NSEvent *)e {
    NSPoint a=self.anchor, b=e.locationInWindow;
    self.highlight=NSIntersectionRect(self.bounds,NSMakeRect(MIN(a.x,b.x),MIN(a.y,b.y),fabs(a.x-b.x),fabs(a.y-b.y)));
    self.needsDisplay=YES;
}
- (void)mouseUp:(NSEvent *)e {
    if (!self.dragging) return;
    [self mouseDragged:e];
    NSPoint p=e.locationInWindow;
    if (self.mode != 0 && !NSPointInRect(p, self.bounds)) {
        self.finish(nil, NSZeroRect);
        return;
    }
    self.finish(self.window.screen,self.mode==0 ? self.highlight :
        self.mode==1 ? NSMakeRect(p.x,p.y,1,1) : self.bounds);
}
- (void)drawRect:(NSRect)r {
    [[NSColor colorWithWhite:0 alpha:0.3] setFill];
    NSRectFillUsingOperation(self.bounds,NSCompositingOperationCopy);
    if (self.mode==0 && self.dragging) {
        [[NSColor clearColor] setFill];
        NSRectFillUsingOperation(self.highlight, NSCompositingOperationCopy);
        [[NSColor systemTealColor] setStroke];
        NSFrameRectWithWidth(self.highlight,2);
    }
}
@end

API_AVAILABLE(macos(13.0))
@interface SDRecorder : NSObject<SCStreamOutput,SCStreamDelegate>
@property(strong) SCStream *stream;
@property(strong) SCContentFilter *filter;
@property(strong) SCStreamConfiguration *config;
@property(strong) NSData *frame;
@property BOOL failed;
@property(strong) NSMutableData *pcm;
@property double firstAudioTime;
@property CGWindowID windowID;
@property CGRect windowBounds;
@property CGRect captureBounds;
@property pid_t owner;
@end

// ScreenCaptureKit delivers linear PCM. Accept only the requested stereo
// format and handle both planar and interleaved float buffers.
static bool sd_stereo(const AudioBufferList *list, size_t frames, int16_t *out) {
    if (!frames || frames > 24000 || (list->mNumberBuffers!=1 && list->mNumberBuffers!=2)) return false;
    unsigned step = list->mNumberBuffers==1 ? 2 : 1;
    for(unsigned c=0;c<2;c++){
        const AudioBuffer *buf=&list->mBuffers[step==2 ? 0 : c];
        if(!buf->mData || buf->mNumberChannels!=step || buf->mDataByteSize < frames*step*sizeof(float)) return false;
        const float *samples=buf->mData;
        for(size_t n=0;n<frames;n++){
            float v=samples[n*step+(step==2 ? c : 0)];
            out[2*n+c]=isfinite(v) ? (int16_t)lrintf(fmaxf(-1,fminf(1,v))*32767.f) : 0;
        }
    }
    return true;
}
@implementation SDRecorder
- (void)acceptAudio:(CMSampleBufferRef)sample {
    CMAudioFormatDescriptionRef desc=CMSampleBufferGetFormatDescription(sample);
    const AudioStreamBasicDescription *fmt=desc ? CMAudioFormatDescriptionGetStreamBasicDescription(desc) : NULL;
    CMItemCount count=CMSampleBufferGetNumSamples(sample);
    if(!fmt || fmt->mFormatID!=kAudioFormatLinearPCM || !(fmt->mFormatFlags & kAudioFormatFlagIsFloat)
       || fmt->mBitsPerChannel!=32 || fmt->mChannelsPerFrame!=2 || fmt->mSampleRate!=48000 || count<0 || count>24000){
        self.failed=YES; return;
    }
    if(!count)return;
    // Give Core Media one correctly sized buffer per plane. Some SDKs
    // reject a single oversized AudioBufferList for interleaved stereo.
    const bool planar=(fmt->mFormatFlags & kAudioFormatFlagIsNonInterleaved)!=0;
    const UInt32 planes=planar ? 2 : 1, channels=2/planes;
    const UInt32 bytes=(UInt32)count*channels*sizeof(float);
    if(fmt->mBytesPerFrame!=channels*sizeof(float)){self.failed=YES;return;}
    __attribute__((objc_precise_lifetime)) NSMutableData *layout=[NSMutableData dataWithLength:offsetof(AudioBufferList,mBuffers)+planes*sizeof(AudioBuffer)];
    __attribute__((objc_precise_lifetime)) NSMutableData *samples=[NSMutableData dataWithLength:(NSUInteger)bytes*planes];
    AudioBufferList *list=layout.mutableBytes;
    list->mNumberBuffers=planes;
    for(UInt32 i=0;i<planes;i++){
        list->mBuffers[i]=(AudioBuffer){channels,bytes,(uint8_t *)samples.mutableBytes+i*bytes};
    }
    OSStatus status=CMSampleBufferCopyPCMDataIntoAudioBufferList(sample,0,(int32_t)count,list);
    NSMutableData *pcm=[NSMutableData dataWithLength:(NSUInteger)count*4];
    bool valid=status==noErr && sd_stereo(list,(size_t)count,pcm.mutableBytes);
#ifdef SD_TEST_SAMPLE
    fprintf(stderr,"PCM status %d, planes %u, channels %u, bytes %u, valid %d\n",
        (int)status,planes,channels,bytes,valid);
#endif
    double pts=CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(sample));
    if(!valid || !isfinite(pts)){self.failed=YES; return;}
    if(!self.pcm)self.pcm=[NSMutableData data];
    if(self.pcm.length+pcm.length>96000){self.failed=YES; return;}
    if(!self.pcm.length)self.firstAudioTime=pts;
    [self.pcm appendData:pcm];
}
- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error {
    @synchronized(self) { if (stream==self.stream) self.failed=YES; }
}
- (void)stream:(SCStream *)stream didOutputSampleBuffer:(CMSampleBufferRef)sample ofType:(SCStreamOutputType)type {
    if(type==SCStreamOutputTypeAudio){
        @synchronized(self){
            if(stream && stream==self.stream && self.config.capturesAudio && CMSampleBufferIsValid(sample)
                && CMSampleBufferDataIsReady(sample)) [self acceptAudio:sample];
        }
        return;
    }
    if (type!=SCStreamOutputTypeScreen || !CMSampleBufferIsValid(sample)) return;
    CVPixelBufferRef pixels=CMSampleBufferGetImageBuffer(sample);
    if (!pixels || CVPixelBufferLockBaseAddress(pixels,kCVPixelBufferLock_ReadOnly)!=kCVReturnSuccess) return;
    size_t w=CVPixelBufferGetWidth(pixels),h=CVPixelBufferGetHeight(pixels),stride=CVPixelBufferGetBytesPerRow(pixels);
    uint8_t *base=CVPixelBufferGetBaseAddress(pixels);
    if (w==self.config.width && h==self.config.height && base && stride>=w*4 &&
        CVPixelBufferGetPixelFormatType(pixels)==kCVPixelFormatType_32BGRA) {
        NSMutableData *data=[NSMutableData dataWithLength:w*h*4];
        for(size_t y=0;y<h;y++){
            uint8_t *src=base+y*stride, *dst=(uint8_t *)data.mutableBytes+y*w*4;
            for(size_t x=0;x<w;x++,src+=4,dst+=4){
                dst[0]=src[2];dst[1]=src[1];dst[2]=src[0];dst[3]=255;
            }
        }
        @synchronized(self) { if (stream==self.stream) self.frame=data; }
    }
    CVPixelBufferUnlockBaseAddress(pixels,kCVPixelBufferLock_ReadOnly);
}
- (void)stop {
    SCStream *old;
    @synchronized(self){old=self.stream;self.stream=nil;self.frame=nil;self.pcm=nil;}
    if (old) [old stopCaptureWithCompletionHandler:nil];
}
@end

static NSArray *windowsOnScreen(void){
    return CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,kCGNullWindowID));
}

void *sd_pick(int mode,uint32_t rate,bool ko,bool cursor,uint32_t *width,uint32_t *height) {
    @autoreleasepool {
        if (@available(macOS 13.0,*)){
            dispatch_semaphore_t done=dispatch_semaphore_create(0);
            __block NSScreen *screen=nil;
            __block NSRect rect=NSZeroRect;
            __block CGFloat scale=1;
            __block CGDirectDisplayID display=0;
            __block CGPoint point=CGPointZero;
            dispatch_async(dispatch_get_main_queue(),^{
                NSMutableArray *panels=[NSMutableArray array];
                __block BOOL finished=NO;
                void (^finish)(NSScreen *,NSRect)=^(NSScreen *s,NSRect r){
                    if(finished)return;
                    finished=YES;
                    screen=s;
                    if (s) {
                        scale=s.backingScaleFactor;
                        display=[s.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
                        rect=NSMakeRect(r.origin.x,s.frame.size.height-NSMaxY(r),r.size.width,r.size.height);
                        CGRect b=CGDisplayBounds(display);
                        point=CGPointMake(b.origin.x+rect.origin.x,b.origin.y+rect.origin.y);
                    }
                    for(NSPanel *panel in panels) [panel orderOut:nil];
                    [panels removeAllObjects];
                    dispatch_semaphore_signal(done);
                };
                [NSApp activateIgnoringOtherApps:YES];
                for (NSScreen *s in NSScreen.screens){
                    SDPanel *panel=[[SDPanel alloc] initWithContentRect:s.frame styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
                    panel.level=NSScreenSaverWindowLevel;
                    panel.backgroundColor=NSColor.clearColor;
                    panel.opaque=NO;
                    panel.hidesOnDeactivate=NO;
                    SDSelection *view=[[SDSelection alloc] initWithFrame:NSMakeRect(0,0,s.frame.size.width,s.frame.size.height)];
                    view.mode=mode;
                    view.finish=finish;
                    panel.contentView=view;
                    NSArray *labels=ko ? @[@"영역을 드래그하세요",@"창을 클릭하세요",@"화면을 클릭하세요"] :
                        @[@"Drag a region",@"Click a window",@"Click a display"];
                    NSTextField *label=[NSTextField labelWithString:[labels[mode] stringByAppendingString:@"   ·   Esc"]];
                    label.textColor=NSColor.whiteColor;
                    [label sizeToFit];
                    [label setFrameOrigin:NSMakePoint(30,30)];
                    [view addSubview:label];
                    [panels addObject:panel];
                    [panel makeKeyAndOrderFront:nil];
                    [panel makeFirstResponder:view];
                }
                dispatch_after(dispatch_time(DISPATCH_TIME_NOW,120*NSEC_PER_SEC),dispatch_get_main_queue(),^{finish(nil,NSZeroRect);});
            });
            dispatch_semaphore_wait(done,DISPATCH_TIME_FOREVER);
            if(!screen||NSIsEmptyRect(rect))return NULL;
            CGWindowID selected=0;
            if(mode==1){
                for(NSDictionary *info in windowsOnScreen()){
                    CGRect frame;
                    if([info[(__bridge id)kCGWindowOwnerPID] intValue]==NSProcessInfo.processInfo.processIdentifier)continue;
                    if(CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(__bridge id)kCGWindowBounds],&frame) &&
                        CGRectContainsPoint(frame,point)){
                        selected=[info[(__bridge id)kCGWindowNumber] unsignedIntValue];break;
                    }
                }
                if(!selected)return NULL;
            }
            __block SCShareableContent *content=nil;
            [SCShareableContent getShareableContentExcludingDesktopWindows:YES onScreenWindowsOnly:YES completionHandler:^(SCShareableContent *c,NSError *e){
                content=c;dispatch_semaphore_signal(done);
            }];
            if(dispatch_semaphore_wait(done,dispatch_time(DISPATCH_TIME_NOW,10*NSEC_PER_SEC))||!content)return NULL;
            SDRecorder *rec=[SDRecorder new];
            SCStreamConfiguration *config=[SCStreamConfiguration new];
            if(mode==1){
                for(SCWindow *window in content.windows)if(window.windowID==selected){
                    rec.filter=[[SCContentFilter alloc] initWithDesktopIndependentWindow:window];
                    rec.windowID=selected;
                    rec.windowBounds=window.frame;
                    rec.captureBounds=window.frame;
                    rec.owner=window.owningApplication.processID;
                    rect=window.frame;break;
                }
            }else{
                for(SCDisplay *d in content.displays)if(d.displayID==display){
                    rec.filter=[[SCContentFilter alloc] initWithDisplay:d excludingWindows:@[]];
                    config.sourceRect=rect;
                    rec.captureBounds=CGRectMake(point.x,point.y,rect.size.width,rect.size.height);
                    break;
                }
            }
            if(!rec.filter)return NULL;
            config.width=*width=(uint32_t)floor(rect.size.width*scale);
            config.height=*height=(uint32_t)floor(rect.size.height*scale);
            config.minimumFrameInterval=CMTimeMake(1,rate);
            config.queueDepth=3;
            config.pixelFormat=kCVPixelFormatType_32BGRA;
            config.showsCursor=!cursor;
            rec.config=config;
            return (__bridge_retained void *)rec;
        }
        *width=UINT32_MAX;
        return NULL;
    }
}

int sd_frame(void *handle,uint8_t *dest,size_t len){
    @autoreleasepool {
        if (@available(macOS 13.0,*)){
            SDRecorder *rec=(__bridge SDRecorder *)handle;
            if(rec.failed)return -1;
            if(len==0){[rec stop];return 0;}
            if(rec.windowID){
                BOOL present=NO;
                for(NSDictionary *info in windowsOnScreen())if([info[(__bridge id)kCGWindowNumber] unsignedIntValue]==rec.windowID){
                    CGRect b;
                    present=[info[(__bridge id)kCGWindowOwnerPID] intValue]==rec.owner &&
                        CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(__bridge id)kCGWindowBounds],&b)&&CGSizeEqualToSize(b.size,rec.windowBounds.size);
                    if (present) rec.captureBounds=b;
                    break;
                }
                if(!present)return -1;
            }
            if(!rec.stream){
                SCStream *stream=[[SCStream alloc] initWithFilter:rec.filter configuration:rec.config delegate:rec];
                rec.stream=stream;
                if(![stream addStreamOutput:rec type:SCStreamOutputTypeScreen sampleHandlerQueue:dispatch_queue_create("snapperdrop.recording",DISPATCH_QUEUE_SERIAL) error:nil])return -1;
                if(rec.config.capturesAudio && ![stream addStreamOutput:rec type:SCStreamOutputTypeAudio
                    sampleHandlerQueue:dispatch_queue_create("snapperdrop.audio",DISPATCH_QUEUE_SERIAL) error:nil]){
                    [rec stop];return -1;
                }
                [stream startCaptureWithCompletionHandler:^(NSError *error){if(error && rec.stream==stream)rec.failed=YES;}];
            }
            @synchronized(rec){
                if(!rec.frame)return 0;
                if(len!=rec.frame.length)return -1;
                memcpy(dest,rec.frame.bytes,len);rec.frame=nil;return 1;
            }
        }
        return -1;
    }
}
bool sd_enable_audio(void *handle) {
    if (@available(macOS 13.0,*)) {
        SDRecorder *rec=(__bridge SDRecorder *)handle;
        if(!rec.config || rec.stream)return false;
        rec.config.sampleRate=48000;
        rec.config.channelCount=2;
        rec.config.excludesCurrentProcessAudio=YES;
        rec.config.capturesAudio=YES;
        return true;
    }
    return false;
}
int32_t sd_audio(void *handle,int16_t *dest,size_t capacity,uint64_t *age) {
    if (@available(macOS 13.0,*)) {
        SDRecorder *rec=(__bridge SDRecorder *)handle;
        @synchronized(rec){
            size_t bytes=rec.pcm.length;
            if(rec.failed || bytes>capacity*sizeof(int16_t))return -1;
            if(!bytes)return 0;
            double now=CMTimeGetSeconds(CMClockGetTime(CMClockGetHostTimeClock()));
            double delta=now-rec.firstAudioTime;
            if(!isfinite(delta) || delta>2 || delta < -0.1)return -1;
            *age=(uint64_t)(fmax(0,delta)*1000000);
            memcpy(dest,rec.pcm.bytes,bytes);
            rec.pcm=nil;
            return (int32_t)(bytes/sizeof(int16_t));
        }
    }
    return -1;
}
void sd_release(void *handle){
    if (@available(macOS 13.0,*)){
        SDRecorder *rec=(__bridge_transfer SDRecorder *)handle;
        [rec stop];
    }
}

typedef struct {
    int32_t x,y;
    uint8_t buttons,pointer;
    uint16_t key;
    uint64_t focus;
} SDInput;

bool sd_key_access(void) {
    if (@available(macOS 13.0,*)) {
        return AXIsProcessTrusted() && CGPreflightListenEventAccess();
    }
    return false;
}

static id sd_attr(AXUIElementRef item, CFStringRef key) {
    CFTypeRef value=NULL;
    if (AXUIElementCopyAttributeValue(item,key,&value)!=kAXErrorSuccess) return nil;
    return CFBridgingRelease(value);
}

// Allow only known non-editing controls. Never ask accessibility for values,
// titles, selections or typed characters.
static uint64_t sd_focus(CGRect bounds,pid_t owner) {
    if (IsSecureEventInputEnabled()) return 0;
    AXUIElementRef root=AXUIElementCreateSystemWide();
    if(!root)return 0;
    AXUIElementSetMessagingTimeout(root,0.025);
    id element=sd_attr(root,kAXFocusedUIElementAttribute);
    CFRelease(root);
    if (!element || CFGetTypeID((__bridge CFTypeRef)element)!=AXUIElementGetTypeID()) return 0;
    AXUIElementRef item=(__bridge AXUIElementRef)element;
    AXUIElementSetMessagingTimeout(item,0.025);
    pid_t pid=0;
    if (AXUIElementGetPid(item,&pid)!=kAXErrorSuccess || !pid ||
        (owner && owner!=pid) || pid==NSProcessInfo.processInfo.processIdentifier) return 0;
    NSString *role=sd_attr(item,kAXRoleAttribute);
    if (!role || ![@[@"AXList",@"AXTable",@"AXOutline",@"AXRow",@"AXButton",@"AXCheckBox",@"AXTabGroup"] containsObject:role]) return 0;
    id origin=sd_attr(item,kAXPositionAttribute);
    id size=sd_attr(item,kAXSizeAttribute);
    CGRect r;
    if(!origin || !size || CFGetTypeID((__bridge CFTypeRef)origin)!=AXValueGetTypeID() ||
       CFGetTypeID((__bridge CFTypeRef)size)!=AXValueGetTypeID() ||
       !AXValueGetValue((__bridge AXValueRef)origin,kAXValueCGPointType,&r.origin) ||
       !AXValueGetValue((__bridge AXValueRef)size,kAXValueCGSizeType,&r.size) ||
       CGRectIsEmpty(r) || !CGRectContainsRect(bounds,r)) return 0;
    return ((uint64_t)(uint32_t)pid<<32) | (uint32_t)CFHash(item);
}

static uint16_t sd_gesture(void) {
    const CGEventSourceStateID source=kCGEventSourceStateCombinedSessionState;
    CGEventFlags flags=CGEventSourceFlagsState(source);
    if(flags & (kCGEventFlagMaskControl|kCGEventFlagMaskAlternate))return 0;
    bool command=(flags & kCGEventFlagMaskCommand)!=0;
    if(flags & kCGEventFlagMaskShift)
        return command && CGEventSourceKeyState(source,kVK_ANSI_Z) ? 5 : 0;
    // Tags are shared with Gesture in storage/video/effects.rs.
    static const uint16_t shortcuts[][2]={
        {kVK_ANSI_C,1},{kVK_ANSI_V,2},{kVK_ANSI_Z,3},{kVK_ANSI_X,4},
        {kVK_ANSI_A,6},{kVK_ANSI_S,7},{kVK_ANSI_F,8},{kVK_LeftArrow,16},{kVK_RightArrow,17}
    };
    static const uint16_t navigation[][2]={
        {kVK_Return,9},{kVK_Escape,10},{kVK_Tab,11},{kVK_LeftArrow,12},
        {kVK_RightArrow,13},{kVK_UpArrow,14},{kVK_DownArrow,15}
    };
    const uint16_t (*keys)[2]=command?shortcuts:navigation;
    size_t count=command?sizeof(shortcuts)/sizeof(shortcuts[0]):sizeof(navigation)/sizeof(navigation[0]);
    uint16_t result=0;
    for(size_t i=0;i<count;i++)if(CGEventSourceKeyState(source,keys[i][0])){
        if(result)return 0;
        result=keys[i][1];
    }
    return result;
}

bool sd_sample(void *handle,bool pointer,bool clicks,bool keys,SDInput *out){
    @autoreleasepool {
        if (@available(macOS 13.0,*)){
            SDRecorder *rec=(__bridge SDRecorder *)handle;
            CGRect area=rec.captureBounds;
            if(CGRectIsEmpty(area))return false;
            if(pointer){
                CGEventRef e=CGEventCreate(NULL);
                if(e){
                    CGPoint p=CGEventGetLocation(e);
                    CFRelease(e);
                    bool inside=CGRectContainsPoint(area,p);
                    if(inside && rec.windowID){
                        inside=false;
                        for(NSDictionary *info in windowsOnScreen()){
                            CGRect b;
                            if(CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(__bridge id)kCGWindowBounds],&b) &&
                               CGRectContainsPoint(b,p)){
                                inside=[info[(__bridge id)kCGWindowNumber] unsignedIntValue]==rec.windowID;
                                break;
                            }
                        }
                    }
                    if(inside){
                        out->pointer=1;
                        out->x=(int32_t)((p.x-area.origin.x)*rec.config.width/area.size.width);
                        out->y=(int32_t)((p.y-area.origin.y)*rec.config.height/area.size.height);
                        if(clicks){
                            CGEventSourceStateID state=kCGEventSourceStateCombinedSessionState;
                            if(CGEventSourceButtonState(state,kCGMouseButtonLeft))out->buttons|=1;
                            if(CGEventSourceButtonState(state,kCGMouseButtonRight))out->buttons|=2;
                        }
                    }
                }
            }
            if(keys){
                if(!sd_key_access())return false;
                uint64_t focus=sd_focus(area,rec.owner);
                if(focus){
                    uint16_t gesture=sd_gesture();
                    if(!gesture || sd_focus(area,rec.owner)==focus){
                        out->focus=focus;
                        out->key=gesture;
                    }
                }
            }
            return true;
        }
        return false;
    }
}
