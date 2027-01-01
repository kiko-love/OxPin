// Real AppKit window in a second process, not part of the OxPin test binary.
#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>
static void label(NSView *v, NSString *text, CGFloat y, CGFloat font){
    NSTextField *field=[NSTextField labelWithString:text];
    field.font=[NSFont systemFontOfSize:font weight:font>20?NSFontWeightSemibold:NSFontWeightRegular];
    field.frame=NSMakeRect(25,y,480,32);
    field.textColor=[NSColor colorWithSRGBRed:0.10 green:0.18 blue:0.30 alpha:1];
    [v addSubview:field];
}
extern CGRect attachDisplay(void);
int main(int argc, const char **argv) {
    @autoreleasepool {
        NSApplication *app=[NSApplication sharedApplication];
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        NSRect frame=NSMakeRect(175,190,670,380);
        if(argc==2 && !strcmp(argv[1],"--retina")) {
            CGRect screen=attachDisplay();
            frame.origin=NSMakePoint(screen.origin.x+175,CGDisplayBounds(CGMainDisplayID()).size.height-screen.origin.y-525);
        }
        NSWindow *window=[[NSWindow alloc] initWithContentRect:frame
            styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable backing:NSBackingStoreBuffered defer:NO];
        window.title=@"Harbor   /   Weekly report";
        window.backgroundColor=[NSColor colorWithSRGBRed:0.93 green:0.95 blue:0.98 alpha:1];
        NSBox *box=[[NSBox alloc] initWithFrame:NSMakeRect(32,30,606,272)];
        box.boxType=NSBoxCustom; box.cornerRadius=12; box.borderWidth=0; box.fillColor=NSColor.whiteColor;
        [window.contentView addSubview:box];
        label(window.contentView,@"Reports    /    Operations    /    Weekly report",314,16);
        label(box.contentView,@"Weekly shipments",198,25);
        label(box.contentView,@"January 2027    •    48 deliveries    •    CSV",153,16);
        label(box.contentView,@"North depot    /    Flight 285",110,16);
        label(box.contentView,@"Ready to download",30,15);
        NSButton *button=[NSButton buttonWithTitle:@"Export report" target:nil action:nil];
        button.frame=NSMakeRect(368,25,184,48);
        button.bordered=NO;
        button.wantsLayer=YES;
        button.layer.backgroundColor=[NSColor colorWithSRGBRed:0.12 green:0.37 blue:0.76 alpha:1].CGColor;
        button.layer.cornerRadius=7;
        button.attributedTitle=[[NSAttributedString alloc] initWithString:@"Export report"
            attributes:@{ NSForegroundColorAttributeName:NSColor.whiteColor,NSFontAttributeName:[NSFont boldSystemFontOfSize:15] }];
        [box.contentView addSubview:button];
        [window makeKeyAndOrderFront:nil];
        [app activateIgnoringOtherApps:YES];
        if(argc==2) {
            // AppKit may constrain the initial content rect to the launch
            // screen. Position again after the window has a backing store.
            [window setFrameOrigin:frame.origin];
            [window display];
            [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.4]];
            NSLog(@"Document %@, backing %.1fx",NSStringFromRect(window.frame),window.backingScaleFactor);
            if(NSMaxX(window.frame)>0 || window.backingScaleFactor!=2)exit(27);
        }
        NSRect r=[window convertRectToScreen:[button convertRect:button.bounds toView:nil]];
        printf("%.0f %.0f %.0f %.0f\n", NSMinX(r),NSHeight(NSScreen.screens.firstObject.frame)-NSMaxY(r),NSWidth(r),NSHeight(r));
        fflush(stdout);
        [app run];
        [window close];
    }
}
