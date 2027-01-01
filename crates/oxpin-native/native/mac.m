#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#include <stdatomic.h>
#import <Vision/Vision.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <Security/Security.h>
#include "host.h"
#include "mac-geometry.h"

// GPUI must create its own NSApplication subclass before any AppKit services.
void ox_start(void){}
// Use a single pixel grid for one capture session. AppKit positions are points;
// reselect the display and its own backing scale on each global invocation.
typedef struct { CGDirectDisplayID display; float density; } CaptureGrid;
static _Atomic(CaptureGrid) active;
static double display_scale(CGDirectDisplayID id) {
    CGDisplayModeRef mode=CGDisplayCopyDisplayMode(id);
    if(!mode)return 1;
    double factor=(double)CGDisplayModeGetPixelWidth(mode)/MAX(1,CGDisplayModeGetWidth(mode));
    CGDisplayModeRelease(mode);
    return factor>0 ? factor : 1;
}
// Publish the display and density together. When a display goes offline,
// never apply the old Retina density to the fallback display.
static CaptureGrid current_grid(void) {
    CaptureGrid grid=atomic_load(&active);
    if(grid.display && CGDisplayIsActive(grid.display))return grid;
    CGDirectDisplayID primary=CGMainDisplayID();
    return (CaptureGrid){primary,display_scale(primary)};
}
static double scale(void) {return current_grid().density;}
float ox_density(void) {return atomic_load(&active).density;}
void ox_begin_capture(void) {
    CGDirectDisplayID id=CGMainDisplayID();
    CGEventRef event=CGEventCreate(NULL);
    if(event){
        uint32_t count=0;CGDirectDisplayID under;
        if(CGGetDisplaysWithPoint(CGEventGetLocation(event),1,&under,&count)==kCGErrorSuccess && count)id=under;
        CFRelease(event);
    }
    CaptureGrid grid={id,display_scale(id)};
    atomic_store(&active,grid);
}
static void pixel_rect(CGRect b,int *r) {
    ox_pixels(b,scale(),r);
}
bool ox_display(int *r){
    CaptureGrid grid=current_grid();
    CGRect bounds=CGDisplayBounds(grid.display);
    CGDirectDisplayID ids[32]; uint32_t count=0;
    if(CGGetActiveDisplayList(32,ids,&count)==kCGErrorSuccess){
        for(uint32_t i=0;i<count;i++){
            if(!CGDisplayMirrorsDisplay(ids[i]))bounds=CGRectUnion(bounds,CGDisplayBounds(ids[i]));
        }
    }
    ox_pixels(bounds,grid.density,r);
    // A sparse arrangement can exceed the renderer's texture/buffer limit.
    // Preserve capture of the active screen instead of allocating a giant gap.
    if(r[2]>16384 || r[3]>16384 || (int64_t)r[2]*r[3]>100000000)
        ox_pixels(CGDisplayBounds(grid.display),grid.density,r);
    return r[2]>0 && r[3]>0;
}
int ox_monitors(int *rects,int capacity) {
    CGDirectDisplayID ids[32];uint32_t count=0;
    if(CGGetActiveDisplayList(32,ids,&count)!=kCGErrorSuccess)return 0;
    int n=0;
    for (uint32_t i=0; i<count && n<capacity; ++i){
        if(!CGDisplayIsInMirrorSet(ids[i]) || CGDisplayMirrorsDisplay(ids[i])==kCGNullDirectDisplay)
            pixel_rect(CGDisplayBounds(ids[i]),rects+4*n++);
    }
    return n;
}
// Request each display at native resolution. ScreenCaptureKit callbacks own
// their results and never touch the caller's destination on timeout.
static id display_image(CGDirectDisplayID displayID,CGRect logical,int width,int height){
        __block id snapshot=nil;
        dispatch_semaphore_t done=dispatch_semaphore_create(0);
        void (^fallback)(void)=^{
          [SCShareableContent getShareableContentExcludingDesktopWindows:NO onScreenWindowsOnly:YES
            completionHandler:^(SCShareableContent *content,NSError *failure){
                SCDisplay *screen=nil;
                for(SCDisplay *candidate in content.displays){
                    if(candidate.displayID==displayID){screen=candidate;break;}
                }
                if(!screen||failure){dispatch_semaphore_signal(done);return;}
                SCContentFilter *filter=[[SCContentFilter alloc] initWithDisplay:screen excludingWindows:@[]];
                SCStreamConfiguration *config=[[SCStreamConfiguration alloc] init];
                config.width=width;config.height=height;config.showsCursor=NO;
                [SCScreenshotManager captureImageWithFilter:filter configuration:config
                    completionHandler:^(CGImageRef image,NSError *error){
                        if(!error && image)snapshot=(__bridge id)image;
                        dispatch_semaphore_signal(done);
                    }];
            }];
        };
        // The rect API needs no window enumeration. Older systems and mixed
        // Retina layouts that produce a different raster use the display filter.
        if (@available(macOS 15.2, *)) {
            [SCScreenshotManager captureImageInRect:logical
                completionHandler:^(CGImageRef image,NSError *error){
                    if(error || !image || CGImageGetWidth(image)!=(size_t)width || CGImageGetHeight(image)!=(size_t)height){
                        fallback(); return;
                    }
                    snapshot=(__bridge id)image;
                    dispatch_semaphore_signal(done);
                }];
        } else {fallback();}
        if(dispatch_semaphore_wait(done,dispatch_time(DISPATCH_TIME_NOW,5*NSEC_PER_SEC)))return nil;
        return snapshot;
}
typedef struct {CGDirectDisplayID id; CGRect logical, pixels;} Tile;
bool ox_capture(int x,int y,int w,int h,uint8_t *out){
    @autoreleasepool {
        if(!CGPreflightScreenCaptureAccess()&&!CGRequestScreenCaptureAccess())return false;
        double density=scale();
        CGDirectDisplayID ids[32];uint32_t count=0;
        if(CGGetActiveDisplayList(32,ids,&count)!=kCGErrorSuccess)return false;
        CGRect crop=CGRectMake(x,y,w,h);
        Tile tiles[32];size_t used=0;
        for(uint32_t i=0;i<count;i++){
            if(CGDisplayMirrorsDisplay(ids[i]))continue;
            CGRect logical=CGDisplayBounds(ids[i]);
            int r[4];ox_pixels(logical,density,r);
            CGRect pixels=CGRectMake(r[0],r[1],r[2],r[3]);
            if(!CGRectIntersectsRect(pixels,crop))continue;
            tiles[used++]=(Tile){ids[i],logical,pixels};
        }
        if(!used)return false;
        // dispatch_apply joins before the stack arrays leave scope. Draw the
        // retained images on one worker to keep the bitmap context serial.
        __strong id images[32]={nil};
        id __strong *results=images;
        const Tile *parts=tiles;
        void (^read)(size_t)=^(size_t i){
            @autoreleasepool {
                Tile tile=parts[i];
                int native[4];ox_pixels(tile.logical,display_scale(tile.id),native);
                results[i]=display_image(tile.id,tile.logical,native[2],native[3]);
            }
        };
        if(used==1)read(0);
        else dispatch_apply(used,dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0),read);
        for(size_t i=0;i<used;i++)if(!images[i])return false;
        CGColorSpaceRef color=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef ctx=CGBitmapContextCreate(out,w,h,8,w*4,color,kCGImageAlphaPremultipliedFirst|kCGBitmapByteOrder32Little);
        CGColorSpaceRelease(color);
        if(!ctx)return false;
        CGContextSetBlendMode(ctx,kCGBlendModeCopy);
        CGContextClearRect(ctx,CGRectMake(0,0,w,h));
        for(size_t i=0;i<used;i++){
            CGRect b=tiles[i].pixels;
            CGImageRef image=(__bridge CGImageRef)images[i];
            // Preserve exact samples when replicating 1x pixels on a 2x grid.
            // Downsample only the peer when the gesture starts on a 1x screen.
            CGContextSetInterpolationQuality(ctx,CGImageGetWidth(image)>b.size.width?kCGInterpolationHigh:kCGInterpolationNone);
            CGContextDrawImage(ctx,CGRectMake(b.origin.x-x,h+y-CGRectGetMaxY(b),b.size.width,b.size.height),image);
        }
        CGContextRelease(ctx);
        return true;
    }
}
bool ox_cursor(int *pt){
    CGEventRef event=CGEventCreate(NULL);if(!event)return false;
    CGPoint pos=CGEventGetLocation(event);CFRelease(event);
    double s=scale();pt[0]=floor(pos.x*s);pt[1]=floor(pos.y*s);return true;
}
uint32_t ox_epoch(void){@autoreleasepool{return (uint32_t)NSPasteboard.generalPasteboard.changeCount;}}
bool ox_foreground(char *name,int capacity){
    @autoreleasepool {
        NSString *path=NSWorkspace.sharedWorkspace.frontmostApplication.executableURL.lastPathComponent;
        return path && [path getCString:name maxLength:capacity encoding:NSUTF8StringEncoding];
    }
}
static _Thread_local pid_t lastOwner;
Id ox_target(int x,int y,int *r){
    lastOwner=0;
    @autoreleasepool {
        double s=scale();CGPoint point=CGPointMake(x/s,y/s);
        NSArray *list=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly|kCGWindowListExcludeDesktopElements,kCGNullWindowID));
        for(NSDictionary *info in list){
            if([info[(__bridge id)kCGWindowOwnerPID] intValue]==NSProcessInfo.processInfo.processIdentifier ||
               [info[(__bridge id)kCGWindowLayer] integerValue]!=0)continue;
            CGRect b;
            if(!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(__bridge id)kCGWindowBounds],&b) || !CGRectContainsPoint(b,point))continue;
            ox_pixels(b,s,r);
            lastOwner=[info[(__bridge id)kCGWindowOwnerPID] intValue];
            return [info[(__bridge id)kCGWindowNumber] integerValue];
        }
        return 0;
    }
}
// Query the owning application rather than the system-wide AX hit target:
// the transparent OxPin panel can otherwise obscure every subsequent hit.
int ox_controls(int x,int y,Id windowID,int *rects,int capacity) {
    @autoreleasepool {
        if(!windowID || !lastOwner || !AXIsProcessTrusted())return 0;
        AXUIElementRef app=AXUIElementCreateApplication(lastOwner);
        if(!app)return 0;
        AXUIElementSetMessagingTimeout(app,0.05);
        double s=scale();
        AXUIElementRef node=NULL;
        AXUIElementCopyElementAtPosition(app,x/s,y/s,&node);
        CFRelease(app);
        int count=0;
        NSArray *keys=@[(__bridge NSString *)kAXPositionAttribute,(__bridge NSString *)kAXSizeAttribute,
                        (__bridge NSString *)kAXParentAttribute];
        CFAbsoluteTime limit=CFAbsoluteTimeGetCurrent()+0.08;
        for(int i=0;node && count<capacity && i<24 && CFAbsoluteTimeGetCurrent()<limit;++i){
            AXUIElementSetMessagingTimeout(node,0.03);
            // One IPC per ancestor. AX returns error values for missing attributes.
            CFArrayRef attrs=NULL;
            AXError status=AXUIElementCopyMultipleAttributeValues(node,(__bridge CFArrayRef)keys,0,&attrs);
            if(status!=kAXErrorSuccess || !attrs || CFArrayGetCount(attrs)!=3){
                if(attrs)CFRelease(attrs);
                break;
            }
            CFTypeRef origin=CFArrayGetValueAtIndex(attrs,0);
            CFTypeRef size=CFArrayGetValueAtIndex(attrs,1);
            CFTypeRef parent=CFArrayGetValueAtIndex(attrs,2);
            CGRect b;
            if(origin && size && CFGetTypeID(origin)==AXValueGetTypeID() &&
               CFGetTypeID(size)==AXValueGetTypeID() &&
               AXValueGetValue((AXValueRef)origin,kAXValueCGPointType,&b.origin) &&
               AXValueGetValue((AXValueRef)size,kAXValueCGSizeType,&b.size) &&
               CGRectContainsPoint(b,CGPointMake(x/s,y/s)) &&
               b.size.width<65536 && b.size.height<65536)
                pixel_rect(b,rects+4*count++);
            AXUIElementRef next=parent && CFGetTypeID(parent)==AXUIElementGetTypeID()
                ? (AXUIElementRef)CFRetain(parent) : NULL;
            CFRelease(attrs);
            CFRelease(node);
            node=next;
        }
        if(node) CFRelease(node);
        return count;
    }
}
bool ox_advance(Id id,int x,int y,bool horizontal){
    int r[4];if(!CGPreflightPostEventAccess() || ox_target(x,y,r)!=id)return false;
    CGEventRef event=CGEventCreateScrollWheelEvent(NULL,kCGScrollEventUnitLine,2,horizontal?0:-3,horizontal?-3:0);
    if(!event)return false;
    double s=scale();CGEventSetLocation(event,CGPointMake(x/s,y/s));CGEventPost(kCGHIDEventTap,event);
    CFRelease(event);return true;
}
// Map a borrowed NSView to its stable window number while GPUI still owns it.
Id ox_handle(void *view){
    NSView *v=(__bridge NSView*)view;return v.window.windowNumber;
}
static NSWindow *window(Id id){return [NSApp windowWithWindowNumber:id];}
bool ox_bounds(Id id,int *r){
    NSWindow *win=window(id);if(!win)return false;
    pixel_rect(ox_quartz_rect(win.frame, CGDisplayBounds(CGMainDisplayID()).size.height),r);
    return true;
}
// With per-display Spaces the window server clips a spanning window to
// one display. Extra GPUI surfaces paint the other portions. Route only
// mouse input to our own key panel, in its continuous AppKit coordinate
// space, including the mouse-up when a drag crosses the screen boundary.
static NSMapTable<NSWindow *,NSWindow *> *peers;
static NSMapTable<NSWindow *,NSValue *> *grids;
// A display hot-unplug can also change the *primary* resolution. Keep
// ordinary document/settings windows usable after AppKit has settled.
static void fit_after_display_change(void) {
    for(NSWindow *win in NSApp.windows){
        if(!win.visible || win.miniaturized || win.level!=NSNormalWindowLevel ||
            (win.styleMask&NSWindowStyleMaskFullScreen))continue;
        NSScreen *screen=win.screen ?: NSScreen.screens.firstObject;
        if(!screen)continue;
        NSRect frame=win.frame, area=screen.visibleFrame;
        if(NSContainsRect(area,frame))continue;
        if(win.styleMask&NSWindowStyleMaskResizable){
            frame.size.width=MIN(frame.size.width,area.size.width);
            frame.size.height=MIN(frame.size.height,area.size.height);
        }
        frame.origin.x=MIN(MAX(frame.origin.x,NSMinX(area)),NSMaxX(area)-NSWidth(frame));
        frame.origin.y=MIN(MAX(frame.origin.y,NSMinY(area)),NSMaxY(area)-NSHeight(frame));
        [win setFrame:frame display:YES];
    }
}
static void show_peers(NSWindow *owner,BOOL visible){
    for(NSWindow *panel in peers.keyEnumerator){
        if([peers objectForKey:panel]!=owner)continue;
        if(visible)[panel orderFront:nil];else [panel orderOut:nil];
    }
}
static NSEvent *relay(NSEvent *event) {
    NSWindow *source=event.window;
    NSWindow *dest=source?[peers objectForKey:source]:nil;
    if(!dest || !dest.visible)return event;
    // Match the frozen editor even during display reconfiguration. No
    // monitor enumeration or AX calls in the pointer event path.
    NSRect bounds=[grids objectForKey:source].rectValue;
    NSPoint absolute=[source convertPointToScreen:event.locationInWindow];
    NSPoint point=NSMakePoint(absolute.x-NSMinX(bounds),absolute.y-NSMinY(bounds));
    NSView *target=[dest.contentView hitTest:point];
    if(!target || target==dest.contentView)target=dest.contentView.subviews.lastObject;
    if(!target)return event;
    if(getenv("OXPIN_METRICS") && event.type==NSEventTypeLeftMouseDown)
        NSLog(@"Overlay press %@ view %@",NSStringFromPoint(point),NSStringFromClass(target.class));
    if(event.type==NSEventTypeScrollWheel){[target scrollWheel:event];return nil;}
    NSEvent *local=[NSEvent mouseEventWithType:event.type location:point modifierFlags:event.modifierFlags
        timestamp:event.timestamp windowNumber:dest.windowNumber context:nil eventNumber:event.eventNumber
        clickCount:event.type==NSEventTypeMouseMoved?0:event.clickCount pressure:event.pressure];
    switch(event.type){
        case NSEventTypeLeftMouseDown: [target mouseDown:local];break;
        case NSEventTypeLeftMouseDragged: [target mouseDragged:local];break;
        case NSEventTypeLeftMouseUp: [target mouseUp:local];break;
        case NSEventTypeRightMouseDown: [target rightMouseDown:local];break;
        case NSEventTypeRightMouseUp: [target rightMouseUp:local];break;
        case NSEventTypeMouseMoved: [target mouseMoved:local];break;
        default: return event;
    }
    return nil;
}
void ox_peer(Id owner,Id surface,const int *rect) {
    NSWindow *win=window(owner),*peer=window(surface);
    if(!win || !peer || peer==win)return;
    static id monitor;
    if(!monitor){
        peers=[NSMapTable weakToWeakObjectsMapTable];
        grids=[NSMapTable weakToStrongObjectsMapTable];
        NSNotificationCenter *center=NSNotificationCenter.defaultCenter;
        [center addObserverForName:NSWindowWillCloseNotification object:nil queue:nil
            usingBlock:^(NSNotification *note){show_peers(note.object,NO);}];
        [center addObserverForName:NSApplicationDidChangeScreenParametersNotification object:nil queue:nil
            usingBlock:^(NSNotification *note){
                dispatch_after(dispatch_time(DISPATCH_TIME_NOW,150*NSEC_PER_MSEC),
                    dispatch_get_main_queue(),^{fit_after_display_change();});
            }];
        monitor=[NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskLeftMouseDown|NSEventMaskLeftMouseDragged|
           NSEventMaskLeftMouseUp|NSEventMaskRightMouseDown|NSEventMaskRightMouseUp|NSEventMaskMouseMoved|
           NSEventMaskScrollWheel handler:^NSEvent *(NSEvent *event){return relay(event);}];
    }
    int desktop[4];
    if(!ox_display(desktop))return;
    double primary=CGDisplayBounds(CGMainDisplayID()).size.height;
    NSRect frame=ox_appkit_rect(rect,scale(),primary);
    NSRect grid=ox_appkit_rect(desktop,scale(),primary);
    dispatch_async(dispatch_get_main_queue(), ^{
        if(window(owner)!=win||window(surface)!=peer)return;
        peer.styleMask=NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel;
        peer.level=NSScreenSaverWindowLevel+1;
        peer.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary;
        peer.hasShadow=NO;
        peer.acceptsMouseMovedEvents=YES;
        [peers setObject:win forKey:peer];
        [grids setObject:[NSValue valueWithRect:grid] forKey:peer];
        [peer setFrame:frame display:YES];
        [peer orderFront:nil];
        [win makeKeyWindow];
        if(getenv("OXPIN_METRICS"))NSLog(@"Overlay tile %@ owner %@",NSStringFromRect(peer.frame),NSStringFromRect(win.frame));
    });
}
void ox_show(Id id,bool visible){
    NSWindow *win=window(id);
    if(visible){[NSApp activateIgnoringOtherApps:YES];[win makeKeyAndOrderFront:nil];}
    else [win orderOut:nil];
    show_peers(win,visible);
}
// Activating a screenshot window must not bring the settings window in
// front of the user's document once the overlay is dismissed.
static void return_focus_on_close(NSWindow *panel) {
    NSRunningApplication *source=NSWorkspace.sharedWorkspace.frontmostApplication;
    if(!source || source.processIdentifier==NSProcessInfo.processInfo.processIdentifier)return;
    NSNotificationCenter *center=NSNotificationCenter.defaultCenter;
    __block id token=nil;
    token=[center addObserverForName:NSWindowWillCloseNotification object:panel queue:nil
        usingBlock:^(NSNotification *note){
            [NSNotificationCenter.defaultCenter removeObserver:token];
            token=nil;
            if(!source.terminated && NSApp.active && (!NSApp.keyWindow || note.object==NSApp.keyWindow)){
                [NSApp yieldActivationToApplication:source];
                [source activateWithOptions:0];
            }
        }];
}
void ox_place(Id id,const int *r,bool overlay){
    NSWindow *win=window(id);if(!win)return;
    double s=scale();
    // A titled panel is constrained below the system menu even when its
    // title is transparent. The frame and desktop pixels must share an origin.
    if (win.styleMask & NSWindowStyleMaskTitled) {
        win.styleMask = NSWindowStyleMaskBorderless | (win.styleMask & NSWindowStyleMaskNonactivatingPanel);
    }
    win.level=overlay?NSScreenSaverWindowLevel:NSFloatingWindowLevel;
    win.hasShadow=!overlay;
    if(overlay)win.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary;
    NSRect frame=ox_appkit_rect(r,s,CGDisplayBounds(CGMainDisplayID()).size.height);
    if(!overlay) {
        [win setFrame:frame display:YES];
        [win orderFront:nil];
        return;
    }
    // Changing screens sends synchronous backing-scale callbacks. Moving the
    // hidden panel inside GPUI's update can discard those callbacks, leaving
    // a 1x pointer mapping on a 2x screen. Finish the update before placement.
    dispatch_async(dispatch_get_main_queue(), ^{
        if(window(id)!=win)return;
        return_focus_on_close(win);
        [win setFrame:frame display:YES];
        ox_show(id,true);
    });
}
void ox_style(Id id,uint8_t alpha,bool pass){
    NSWindow *win=window(id);win.alphaValue=alpha/255.0;win.ignoresMouseEvents=pass;
}
bool ox_mask(const char *text,int size,int weight,uint8_t **out,int *w,int *h){
    @autoreleasepool {
        NSString *str=[NSString stringWithUTF8String:text];
        NSDictionary *attrs=@{NSFontAttributeName:[NSFont systemFontOfSize:size weight:weight>=600?NSFontWeightSemibold:NSFontWeightRegular],NSForegroundColorAttributeName:NSColor.whiteColor};
        NSSize rect=[str sizeWithAttributes:attrs];*w=ceil(rect.width)+2;*h=ceil(rect.height)+2;
        if(!str.length||*w>8192||*h>2048)return false;
        NSBitmapImageRep *rep=[[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:*w pixelsHigh:*h bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:4*(*w) bitsPerPixel:32];
        if(!rep)return false;
        memset(rep.bitmapData,0,rep.bytesPerRow*(*h));
        [NSGraphicsContext saveGraphicsState];
        NSGraphicsContext.currentContext=[NSGraphicsContext graphicsContextWithBitmapImageRep:rep];
        [str drawAtPoint:NSMakePoint(1,1) withAttributes:attrs];
        [NSGraphicsContext restoreGraphicsState];
        *out=malloc(*w * *h);if(!*out)return false;
        for(int i=0;i<*w * *h;i++)(*out)[i]=rep.bitmapData[i*4+3];
        return true;
    }
}
bool ox_ocr(const uint8_t *rgba,int w,int h,bool table,Word callback,void *ctx){
    @autoreleasepool {
        CGDataProviderRef provider=CGDataProviderCreateWithData(NULL,rgba,w*h*4,NULL);
        CGColorSpaceRef space=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGImageRef im=CGImageCreate(w,h,8,32,w*4,space,kCGImageAlphaLast|kCGBitmapByteOrder32Big,provider,NULL,false,kCGRenderingIntentDefault);
        CGDataProviderRelease(provider);CGColorSpaceRelease(space);
        if(!im)return false;
        // A single line at 1x may be just a few dozen pixels high. Enlarge
        // only the OCR input. Vision's normalized boxes still map to the crop.
        if((h<96 || w<96) && MAX(w,h)<=3000){
            size_t factor=MAX(w,h)<=1300 ? 3:2;
            CGColorSpaceRef rgb=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            CGContextRef scaled=CGBitmapContextCreate(NULL,w*factor,h*factor,8,0,rgb,(CGBitmapInfo)kCGImageAlphaPremultipliedLast);
            CGColorSpaceRelease(rgb);
            if(scaled){
                CGContextSetInterpolationQuality(scaled,kCGInterpolationHigh);
                CGContextDrawImage(scaled,CGRectMake(0,0,w*factor,h*factor),im);
                CGImageRef enlarged=CGBitmapContextCreateImage(scaled);
                if(enlarged){CGImageRelease(im);im=enlarged;}
                CGContextRelease(scaled);
            }
        }
        BOOL ok=NO;
        VNRecognizeTextRequest *req=nil;
        for (int attempt=0;attempt<2;attempt++){
            req=[[VNRecognizeTextRequest alloc] init];
            req.recognitionLevel=VNRequestTextRecognitionLevelAccurate;
            req.recognitionLanguages=attempt ? @[@"en-US",@"zh-Hans"] : @[@"zh-Hans",@"en-US"];
            req.usesLanguageCorrection=attempt==0;
            if(attempt){
                // Virtual displays and machines with no usable GPU still have a CPU.
                NSDictionary *devices=[req supportedComputeStageDevicesAndReturnError:NULL];
                for (NSString *stage in devices){
                    for(id device in devices[stage]){
                        if([device isKindOfClass:NSClassFromString(@"MLCPUComputeDevice")]){
                            [req setComputeDevice:device forComputeStage:stage]; break;
                        }
                    }
                }
            }
            VNImageRequestHandler *handler=[[VNImageRequestHandler alloc] initWithCGImage:im options:@{}];
            NSError *error=nil;
            ok=[handler performRequests:@[req] error:&error];
            if(getenv("OXPIN_METRICS"))fprintf(stderr,"[oxpin] Vision %dx%d pass=%d regions=%lu status=%ld\n",
                w,h,attempt+1,(unsigned long)req.results.count,(long)error.code);
            if(ok && req.results.count>0)break;
        }
        CGImageRelease(im);
        for(VNRecognizedTextObservation *obs in req.results){
            VNRecognizedText *item=[obs topCandidates:1].firstObject;
            if(!item.string.length)continue;
            CGRect b=obs.boundingBox;
            callback(ctx,item.string.UTF8String,floor(b.origin.x*w),floor((1-CGRectGetMaxY(b))*h),ceil(b.size.width*w),ceil(b.size.height*h));
        }
        return ok;
    }
}
int ox_secret(const char *profile,const char *value,uint8_t *out,int capacity){
    @autoreleasepool {
        NSMutableDictionary *key=[@{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,(__bridge id)kSecAttrService:@"io.github.kiko-love.OxPin",(__bridge id)kSecAttrAccount:[NSString stringWithUTF8String:profile]} mutableCopy];
        OSStatus status;
        if(value){
            NSDictionary *data=@{(__bridge id)kSecValueData:[NSData dataWithBytes:value length:strlen(value)]};
            status=SecItemUpdate((__bridge CFDictionaryRef)key,(__bridge CFDictionaryRef)data);
            if(status==errSecItemNotFound){
                [key addEntriesFromDictionary:data];
                status=SecItemAdd((__bridge CFDictionaryRef)key,NULL);
            }
        }else if(out){
            key[(__bridge id)kSecReturnData]=@YES;CFTypeRef data=NULL;
            status=SecItemCopyMatching((__bridge CFDictionaryRef)key,&data);
            if(status==errSecSuccess){
                NSData *v=CFBridgingRelease(data);
                if(v.length>=(NSUInteger)capacity)return -1;
                memcpy(out,v.bytes,v.length);return (int)v.length;
            }
        }else status=SecItemDelete((__bridge CFDictionaryRef)key);
        return status==errSecSuccess||(!value&&status==errSecItemNotFound)?0:-1;
    }
}
