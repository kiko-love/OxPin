#import <AppKit/AppKit.h>
#import <Vision/Vision.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <Security/Security.h>
#include "host.h"

// GPUI must create its own NSApplication subclass before any AppKit services.
void ox_start(void){}
static double scale(void){
    CGDirectDisplayID main=CGMainDisplayID();
    CGDisplayModeRef mode=CGDisplayCopyDisplayMode(main);
    if(!mode)return 1;
    double factor=(double)CGDisplayModeGetPixelWidth(mode)/MAX(1,CGDisplayModeGetWidth(mode));
    CGDisplayModeRelease(mode);
    return factor;
}
bool ox_display(int *r){
    CGRect rect=CGDisplayBounds(CGMainDisplayID()); double s=scale();
    r[0]=r[1]=0;r[2]=lround(rect.size.width*s);r[3]=lround(rect.size.height*s);
    return r[2]>0 && r[3]>0;
}
bool ox_capture(int x,int y,int w,int h,uint8_t *out){
    @autoreleasepool {
        if(!CGPreflightScreenCaptureAccess()&&!CGRequestScreenCaptureAccess())return false;
        int bounds[4]; if(!ox_display(bounds)||x<0||y<0||w>bounds[2]-x||h>bounds[3]-y)return false;
        // ScreenCaptureKit replies on a system queue. Only wait on the capture
        // worker, and retain no caller memory in case a callback arrives late.
        const int width=bounds[2],height=bounds[3];
        __block id snapshot=nil;
        dispatch_semaphore_t done=dispatch_semaphore_create(0);
        [SCShareableContent getShareableContentExcludingDesktopWindows:NO onScreenWindowsOnly:YES
            completionHandler:^(SCShareableContent *content,NSError *failure){
                SCDisplay *screen=nil;
                for(SCDisplay *candidate in content.displays){
                    if(candidate.displayID==CGMainDisplayID()){screen=candidate;break;}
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
        if(dispatch_semaphore_wait(done,dispatch_time(DISPATCH_TIME_NOW,5*NSEC_PER_SEC)))return false;
        CGImageRef image=(__bridge CGImageRef)snapshot;
        if(!image)return false;
        CGColorSpaceRef color=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef ctx=CGBitmapContextCreate(out,w,h,8,w*4,color,kCGImageAlphaPremultipliedFirst|kCGBitmapByteOrder32Little);
        CGColorSpaceRelease(color);
        if(ctx){
            CGContextSetBlendMode(ctx,kCGBlendModeCopy);
            CGContextDrawImage(ctx,CGRectMake(-x,h+y-bounds[3],bounds[2],bounds[3]),image);
            CGContextRelease(ctx);
        }
        return ctx!=NULL;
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
Id ox_target(int x,int y,int *r){
    @autoreleasepool {
        double s=scale();CGPoint point=CGPointMake(x/s,y/s);
        NSArray *list=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly|kCGWindowListExcludeDesktopElements,kCGNullWindowID));
        for(NSDictionary *info in list){
            if([info[(__bridge id)kCGWindowOwnerPID] intValue]==NSProcessInfo.processInfo.processIdentifier ||
               [info[(__bridge id)kCGWindowLayer] integerValue]!=0)continue;
            CGRect b;
            if(!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(__bridge id)kCGWindowBounds],&b) || !CGRectContainsPoint(b,point))continue;
            r[0]=lround(b.origin.x*s);r[1]=lround(b.origin.y*s);
            r[2]=lround(b.size.width*s);r[3]=lround(b.size.height*s);
            return [info[(__bridge id)kCGWindowNumber] integerValue];
        }
        return 0;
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
    double s=scale();NSRect b=win.frame;
    r[0]=lround(b.origin.x*s);r[1]=lround((CGDisplayBounds(CGMainDisplayID()).size.height-NSMaxY(b))*s);
    r[2]=lround(b.size.width*s);r[3]=lround(b.size.height*s);return true;
}
void ox_show(Id id,bool visible){
    NSWindow *win=window(id);
    if(visible){[NSApp activateIgnoringOtherApps:YES];[win makeKeyAndOrderFront:nil];}
    else [win orderOut:nil];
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
    [win setFrame:NSMakeRect(r[0]/s,CGDisplayBounds(CGMainDisplayID()).size.height-(r[1]+r[3])/s,r[2]/s,r[3]/s) display:YES];
    if(overlay)ox_show(id,true);else [win orderFront:nil];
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
bool ox_ocr(const uint8_t *rgba,int w,int h,Word callback,void *ctx){
    @autoreleasepool {
        CGDataProviderRef provider=CGDataProviderCreateWithData(NULL,rgba,w*h*4,NULL);
        CGColorSpaceRef space=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGImageRef im=CGImageCreate(w,h,8,32,w*4,space,kCGImageAlphaLast|kCGBitmapByteOrder32Big,provider,NULL,false,kCGRenderingIntentDefault);
        CGDataProviderRelease(provider);CGColorSpaceRelease(space);
        if(!im)return false;
        VNRecognizeTextRequest *req=[[VNRecognizeTextRequest alloc] init];
        req.recognitionLevel=VNRequestTextRecognitionLevelAccurate;
        req.recognitionLanguages=@[@"zh-Hans",@"en-US"];
        VNImageRequestHandler *handler=[[VNImageRequestHandler alloc] initWithCGImage:im options:@{}];
        BOOL ok=[handler performRequests:@[req] error:nil];CGImageRelease(im);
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
