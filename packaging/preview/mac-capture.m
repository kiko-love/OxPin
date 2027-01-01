// Run on an isolated GitHub-hosted macOS VM with a visible OxPin window.
// Exercise the same capture adapter without requesting or changing TCC permissions.
#import <AppKit/AppKit.h>
#import "host.h"
#import "mac-geometry.h"
#import <ApplicationServices/ApplicationServices.h>
#import <unistd.h>

static void key(CGKeyCode code, CGEventFlags flags) {
    for (int down=1; down>=0; down--) {
        CGEventRef e = CGEventCreateKeyboardEvent(NULL,code,down);
        CGEventSetFlags(e,flags);
        CGEventPost(kCGHIDEventTap,e);
        CFRelease(e);
        usleep(80000);
    }
}
static void mouse(CGEventType type, int x, int y) {
    CGEventRef e = CGEventCreateMouseEvent(NULL,type,CGPointMake(x,y),kCGMouseButtonLeft);
    CGEventPost(kCGHIDEventTap,e);
    CFRelease(e);
    usleep(150000);
}
static int selection(pid_t pid, bool secondary, bool crossing) {
    if (!CGPreflightPostEventAccess()) {
        puts("Selection not tested: guest lacks input permission");
        return 19;
    }
    NSInteger before=NSPasteboard.generalPasteboard.changeCount;
    int left=95,top=118;
    CGDirectDisplayID target=CGMainDisplayID();
    if(secondary) {
        CGDirectDisplayID ids[16];
        uint32_t count;
        if(CGGetActiveDisplayList(16,ids,&count)!=kCGErrorSuccess)return 17;
        for (uint32_t i=0;i<count;i++)if(CGDisplayBounds(ids[i]).origin.x<0)target=ids[i];
        if(target==CGMainDisplayID())return 17;
        left=CGDisplayBounds(target).origin.x+192;
        top=CGDisplayBounds(target).origin.y+184;
    }
    CGRect screen=CGDisplayBounds(target);
    if(crossing){left=-350;top=212;}
    int dx=crossing?680:420,dy=crossing?226:280;
    bool reverse=crossing && !secondary;
    int startX=reverse?left+dx:left,endX=reverse?left:left+dx;
    mouse(kCGEventMouseMoved,startX,top);
    usleep(300000);
    ox_begin_capture();
    int display[4];
    if (!ox_display(display)) return 7;
    double scale = ox_density();
    if(scale!=(secondary?2:1))return 18;
    CGRect panel=CGRectMake(display[0]/scale,display[1]/scale,display[2]/scale,display[3]/scale);
    if(!CGRectContainsRect(panel,screen))return 18;
    int regions[64];
    int n=ox_monitors(regions,16);
    printf("Capture display: %d,%d %dx%d @ %.2fx monitors=%d\n",display[0],display[1],display[2],display[3],scale,n);
    if(secondary && (scale!=2 || n<2 || display[0]>=0))return 18;
    const int width = (int)round(dx*scale)+1, height = (int)round(dy*scale)+1;
    NSMutableData *expected = [NSMutableData dataWithLength:(size_t)width*height*4];
    if (!ox_capture(lround(left*scale),lround(top*scale),width,height,expected.mutableBytes)) return 7;
    if(crossing) {
        if(n!=2 || display[0]>=0)return 30;
        int seam=lround(-left*scale);
        const uint8_t *p=expected.bytes;
        const uint8_t *a=p+((height/2)*width+seam-1)*4,*b=a+4;
        printf("Cross-screen %.0fx seam at %d BGRA %d,%d,%d to %d,%d,%d\n",scale,seam,a[0],a[1],a[2],b[0],b[1],b[2]);
        // Take two separate display crops and require *every* byte across
        // the seam, including boundary pixels, to agree with the unified crop.
        for(int side=0;side<=1;side++){
            int start=side?seam:0, columns=side?width-seam:seam;
            NSMutableData *reference=[NSMutableData dataWithLength:(size_t)columns*height*4];
            if(!ox_capture(lround(left*scale)+start,lround(top*scale),columns,height,reference.mutableBytes))return 34;
            const uint8_t *raw=reference.bytes;
            for(int y=0;y<height;y++){
                if(memcmp(p+4*(y*width+start),raw+4*y*columns,4*columns))return 35;
            }
            // Confirm that the document really is visible on this output.
            size_t tint=0;
            for(int i=0;i<columns*height;i++){
                const uint8_t *pixel=raw+i*4;
                if(pixel[side?2:0]>pixel[side?0:2]+12 && pixel[1]>180)tint++;
            }
            printf("Cross-screen side %d document area %zu/%d pixels\n",side,tint,columns*height);
            if(tint*2<(size_t)columns*height)return 31;
        }
    } else if(secondary){
        const uint8_t *p=expected.bytes;
        size_t paper=0,ink=0;
        for(size_t i=0;i<expected.length;i+=4){
            if(p[i]>235 && p[i+1]>235 && p[i+2]>235)paper++;
            if(p[i+2]<100 && p[i]>p[i+2]+15)ink++;
        }
        printf("Retina document content: %zu paper and %zu ink pixels\n",paper,ink);
        if(paper<50000 || ink<1200)return 28;
    }
    key(122, kCGEventFlagMaskSecondaryFn); // F1
    bool overlay=false;
    for (int i=0;i<40 && !overlay;i++) {
        usleep(200000);
        NSArray *windows=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly,kCGNullWindowID));
        for (NSDictionary *w in windows) {
            if ([w[(__bridge id)kCGWindowOwnerPID] intValue]!=pid)continue;
            CGRect rect;
            if(CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)w[(__bridge id)kCGWindowBounds],&rect)
                && rect.size.width>=screen.size.width &&
                rect.size.height>=screen.size.height) {
                printf("Overlay origin: %.0f,%.0f\n",rect.origin.x,rect.origin.y);
                // Each display must have a visible viewport even when AppKit
                // constrains the spanning key window to a single Space.
                if(!CGRectEqualToRect(n>1?screen:panel,rect))continue;
                overlay=true;
            }
        }
    }
    if (!overlay) {
        puts("No OxPin overlay after F1. Check the application log and guest permissions.");
        return 4;
    }
    sleep(1);
    mouse(kCGEventLeftMouseDown,startX,top);
    for(int step=1;step<=4;step++)
        mouse(kCGEventLeftMouseDragged,startX+(endX-startX)*step/4,top+dy*step/4);
    mouse(kCGEventLeftMouseUp,endX,top+dy);
    sleep(1);
    NSTask *picture=[NSTask new];
    picture.executableURL=[NSURL fileURLWithPath:@"/usr/sbin/screencapture"];
    picture.arguments=secondary ? @[@"-x",@"-D",@"2",@"dist/macos-retina.png"] : @[@"-x",@"-m",@"dist/macos-selection.png"];
    if(crossing)picture.arguments=@[@"-x",@"-D",secondary?@"2":@"1",secondary?@"dist/macos-left.png":@"dist/macos-right.png"];
    if ([picture launchAndReturnError:nil]) [picture waitUntilExit];
    key(8,kCGEventFlagMaskCommand);
    for(int i=0;i<40;i++) {
        usleep(200000);
        NSPasteboard *board=NSPasteboard.generalPasteboard;
        if(board.changeCount==before)continue;
        NSData *png=[board dataForType:NSPasteboardTypePNG] ?: [board dataForType:NSPasteboardTypeTIFF];
        if (!png)continue;
        NSBitmapImageRep *image=[NSBitmapImageRep imageRepWithData:png];
        printf("F1 drag and Cmd+C clipboard: %ld x %ld\n",(long)image.pixelsWide,(long)image.pixelsHigh);
        if (image.pixelsWide!=width || image.pixelsHigh!=height) return 5;
        if(crossing){
            NSString *name=secondary?@"dist/macos-cross-2x.png":@"dist/macos-cross-1x.png";
            if(![[image representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:name atomically:YES])return 32;
        }
        CGImageRef cg=image.CGImage;
        if(!cg) return 5;
        size_t w=CGImageGetWidth(cg),h=CGImageGetHeight(cg);
        if (w<(size_t)width || h<(size_t)height) return 5;
        NSMutableData *actual=[NSMutableData dataWithLength:w*h*4];
        CGColorSpaceRef space=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef context=CGBitmapContextCreate(actual.mutableBytes,w,h,8,w*4,space,
            kCGBitmapByteOrder32Little|kCGImageAlphaPremultipliedFirst);
        CGColorSpaceRelease(space);
        if (!context) return 5;
        CGContextDrawImage(context,CGRectMake(0,0,w,h),cg);
        CGContextRelease(context);
        const uint8_t *a=expected.bytes,*b=actual.bytes;
        size_t changed=0;
        for (int y=0;y<height;y++) for(int x=0;x<width;x++) {
            if (memcmp(a+4*(y*width+x),b+4*(y*w+x),3))changed++;
        }
        printf("Clipboard vs source: %zu of %d RGB pixels differ\n",changed,width*height);
        if(crossing)return changed==0?0:33;
        // Ignore tiny antialiasing fluctuations, but reject shifted windows or tinted crops.
        return changed*100 <= (size_t)width*height ? 0 : 10;
    }
    puts("No PNG or TIFF clipboard result");
    return 6;
}

static int control(const char **argv) {
    if (!CGPreflightPostEventAccess())return 11;
    int x=atoi(argv[2]),y=atoi(argv[3]),w=atoi(argv[4]),h=atoi(argv[5]);
    int mx=x+w/2,my=y+h/2;
    printf("AppKit button %d %d %d %d, AX trusted=%d\n",x,y,w,h,AXIsProcessTrusted());
    NSInteger before=NSPasteboard.generalPasteboard.changeCount;
    mouse(kCGEventMouseMoved,mx,my);
    ox_begin_capture();
    int display[4];
    if(!ox_display(display))return 11;
    const int density=(x<0) ? 2 : 1;
    if(density==2 && display[0]>=0)return 11;
    key(122,kCGEventFlagMaskSecondaryFn);
    sleep(1);
    // Move under the visible overlay to exercise the owning application's tree.
    mouse(kCGEventMouseMoved,mx-12,my);
    mouse(kCGEventMouseMoved,mx,my);
    usleep(400000);
    NSTask *picture=[NSTask new];
    picture.executableURL=[NSURL fileURLWithPath:@"/usr/sbin/screencapture"];
    picture.arguments=density==2 ? @[@"-x",@"-D",@"2",@"dist/macos-retina-controls.png"] :
        @[@"-x",@"-m",@"dist/macos-controls.png"];
    if ([picture launchAndReturnError:nil]) [picture waitUntilExit];
    mouse(kCGEventLeftMouseDown,mx,my);
    mouse(kCGEventLeftMouseUp,mx,my);
    usleep(400000);
    key(8,kCGEventFlagMaskCommand);
    for(int i=0;i<30;i++){
        usleep(100000);
        NSPasteboard *board=NSPasteboard.generalPasteboard;
        if(board.changeCount==before)continue;
        NSData *png=[board dataForType:NSPasteboardTypePNG] ?: [board dataForType:NSPasteboardTypeTIFF];
        if (!png)continue;
        NSBitmapImageRep *image=[NSBitmapImageRep imageRepWithData:png];
        printf("AppKit click clipboard: %ld x %ld\n",(long)image.pixelsWide,(long)image.pixelsHigh);
        if(image.pixelsWide!=w*density || image.pixelsHigh!=h*density)return 12;
        // Check actual focus after closing; don't let the probe raise the fixture.
        for(int j=0;j<24;j++){
            usleep(100000);
            if(NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier!=atoi(argv[1]))break;
        }
        if(NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier==atoi(argv[1])){
            puts("Focus did not return to the document");return 17;
        }
        puts("Restored focus to the source application");
        before=board.changeCount;
        mouse(kCGEventMouseMoved,x-350,y-78);
        CGKeyCode codes[]={59,58,17,17,58,59};
        CGEventFlags ctrl=kCGEventFlagMaskControl,both=ctrl|kCGEventFlagMaskAlternate;
        CGEventFlags flags[]={ctrl,both,both,both,ctrl,0};
        for (int k=0;k<6;k++) {
            CGEventRef e=CGEventCreateKeyboardEvent(NULL,codes[k],k<3);
            CGEventSetFlags(e,flags[k]); CGEventPost(kCGHIDEventTap,e); CFRelease(e);
            usleep(70000);
        }
        sleep(1);
        mouse(kCGEventLeftMouseDown,x-350,y-78);
        mouse(kCGEventLeftMouseDragged,x-220,y-60);
        mouse(kCGEventLeftMouseDragged,x-98,y-41);
        mouse(kCGEventLeftMouseUp,x-98,y-41);
        for(int j=0;j<160;j++){
            usleep(100000);
            if(board.changeCount==before)continue;
            NSString *text=[board stringForType:NSPasteboardTypeString];
            if(text.length && ![text containsString:@"285"]){
                printf("Vision clipboard contained %lu characters without the expected number\n",(unsigned long)text.length);
                break;
            }
            if([text containsString:@"285"]){
                puts("Vision shortcut recognized Flight number 285");
                // A clipboard update alone does not prove that the editor
                // and its secondary surfaces have all been dismissed.
                for(int wait=0;wait<30;wait++){
                    usleep(100000);
                    bool remaining=false;
                    NSArray *windows=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly,kCGNullWindowID));
                    for(NSDictionary *info in windows){
                        if([info[(__bridge id)kCGWindowOwnerPID] intValue]==atoi(argv[1]) &&
                           [info[(__bridge id)kCGWindowLayer] intValue]>=NSScreenSaverWindowLevel)remaining=true;
                    }
                    if(!remaining){puts("All capture surfaces closed after OCR");return 0;}
                }
                puts("Stale capture surface after OCR");return 36;
            }
        }
        NSTask *failure=[NSTask new];
        failure.executableURL=[NSURL fileURLWithPath:@"/usr/sbin/screencapture"];
        failure.arguments=@[@"-x",@"-m",@"dist/macos-ocr-error.png"];
        if ([failure launchAndReturnError:nil]) [failure waitUntilExit];
        return 16;
    }
    return 13;
}

static int probe(void) {
    @autoreleasepool {
        int r[4];
        if (!ox_display(r)) return 1;
        size_t bytes = (size_t)r[2] * r[3] * 4;
        NSMutableData *buffer = [NSMutableData dataWithLength:bytes];
        if (!ox_capture(0, 0, r[2], r[3], buffer.mutableBytes)) return 2;
        const uint8_t *p = buffer.bytes;
        size_t white = 0, orange = 0;
        for (size_t i = 0; i < bytes; i += 4) {
            if (p[i+2] > 245 && p[i+1] > 245 && p[i] > 245) white++;
            if (p[i+2] > 230 && p[i+1] >= 100 && p[i+1] < 190 && p[i] < 95) orange++;
        }
        printf("ScreenCaptureKit BGRA %d x %d: %zu light, %zu orange pixels\n", r[2], r[3], white, orange);
        // Reject a black desktop or a capture missing the OxPin button and icon.
        return white > 15000 && orange > 500 ? 0 : 3;
    }
}

int main(int argc, const char **argv) {
    if((argc!=2 && argc!=3 && argc!=6) || atoi(argv[1])<=1 || !getenv("LAB_RUNNER") ||
       strcmp(getenv("LAB_RUNNER"),"github-hosted") || !getenv("GITHUB_REPOSITORY") ||
       strcmp(getenv("GITHUB_REPOSITORY"),"kiko-love/OxPin")) return 9;
    @autoreleasepool {
        const CGRect layouts[]={CGRectMake(-1440,125,1440,900),CGRectMake(12,-1080,1920,1080),
                                CGRectMake(1728,-244,1512,982),CGRectMake(-250,1117,1280,720)};
        for(int i=0;i<4;i++)for(int factor=1;factor<=2;factor++){
            int r[4]; ox_pixels(layouts[i],factor,r);
            NSRect panel=ox_appkit_rect(r,factor,1117);
            if(!CGRectEqualToRect(ox_quartz_rect(panel,1117),layouts[i]))return 14;
            if(r[2]!=factor*layouts[i].size.width || r[1]!=factor*layouts[i].origin.y)return 15;
        }
        puts("AppKit geometry passed: 8 simulated positions and scales");
        if (!CGPreflightScreenCaptureAccess()) {
            puts("ScreenCaptureKit not tested: guest lacks recording permission");
            return 19;
        }
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
            @autoreleasepool {
                if(argc==6)exit(control(argv));
                if(argc==3) {
                    bool reverse=!strcmp(argv[2],"--right");
                    exit(selection(atoi(argv[1]),!reverse,reverse || !strcmp(argv[2],"--left")));
                }
                int result=probe();
                exit(result ? result : selection(atoi(argv[1]),false,false));
            }
        });
        dispatch_main();
    }
}
