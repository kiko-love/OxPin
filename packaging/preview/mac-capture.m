// Run on an isolated GitHub-hosted macOS VM with a visible OxPin window.
// Exercise the same capture adapter without requesting or changing TCC permissions.
#import <AppKit/AppKit.h>
#import "host.h"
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
static int selection(pid_t pid) {
    if (!CGPreflightPostEventAccess()) {
        puts("Selection not tested: guest lacks input permission");
        return 0;
    }
    NSInteger before=NSPasteboard.generalPasteboard.changeCount;
    mouse(kCGEventMouseMoved,95,118);
    key(122, kCGEventFlagMaskSecondaryFn); // F1
    bool overlay=false;
    for (int i=0;i<40 && !overlay;i++) {
        usleep(200000);
        NSArray *windows=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly,kCGNullWindowID));
        for (NSDictionary *w in windows) {
            if ([w[(__bridge id)kCGWindowOwnerPID] intValue]!=pid)continue;
            CGRect rect;
            if(CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)w[(__bridge id)kCGWindowBounds],&rect)
                && rect.size.width>=CGDisplayBounds(CGMainDisplayID()).size.width &&
                rect.size.height>=CGDisplayBounds(CGMainDisplayID()).size.height) overlay=true;
        }
    }
    if (!overlay) {
        puts("No OxPin overlay after F1. Check the application log and guest permissions.");
        return 4;
    }
    sleep(1);
    mouse(kCGEventLeftMouseDown,95,118);
    mouse(kCGEventLeftMouseDragged,285,240);
    mouse(kCGEventLeftMouseDragged,515,398);
    mouse(kCGEventLeftMouseUp,515,398);
    sleep(1);
    NSTask *picture=[NSTask new];
    picture.executableURL=[NSURL fileURLWithPath:@"/usr/sbin/screencapture"];
    picture.arguments=@[@"-x",@"-m",@"dist/macos-selection.png"];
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
        double scale=(double)CGDisplayPixelsWide(CGMainDisplayID())/CGDisplayBounds(CGMainDisplayID()).size.width;
        return fabs(image.pixelsWide - 420*scale)<=2 && fabs(image.pixelsHigh - 280*scale)<=2 ? 0 : 5;
    }
    puts("No PNG or TIFF clipboard result");
    return 6;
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
    if(argc!=2 || atoi(argv[1])<=1 || !getenv("LAB_RUNNER") ||
       strcmp(getenv("LAB_RUNNER"),"github-hosted") || !getenv("GITHUB_REPOSITORY") ||
       strcmp(getenv("GITHUB_REPOSITORY"),"kiko-love/OxPin")) return 9;
    @autoreleasepool {
        if (!CGPreflightScreenCaptureAccess()) {
            puts("ScreenCaptureKit not tested: guest lacks recording permission");
            return 0;
        }
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
            @autoreleasepool {
                int result=probe();
                exit(result ? result : selection(atoi(argv[1])));
            }
        });
        dispatch_main();
    }
}
