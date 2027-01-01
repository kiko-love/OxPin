// Test process only. Attach a temporary Retina display to WindowServer in
// the disposable guest. No virtual-display API is linked into the product.
#import <AppKit/AppKit.h>

@interface LabScreen : NSObject
- (instancetype)initWithDescriptor:(id)descriptor;
- (BOOL)applySettings:(id)settings;
@property(readonly) CGDirectDisplayID displayID;
@end
@interface LabMode : NSObject
- (instancetype)initWithWidth:(unsigned)w height:(unsigned)h refreshRate:(double)rate;
@end

static LabScreen *monitor;
static void settle(void) {
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:1.5]];
}

static CGRect attachDisplay(void) {
    NSDictionary *env=NSProcessInfo.processInfo.environment;
    if(![env[@"LAB_RUNNER"] isEqual:@"github-hosted"] ||
       ![env[@"GITHUB_REPOSITORY"] isEqual:@"kiko-love/OxPin"] ||
       ![env[@"GITHUB_REF"] isEqual:@"refs/heads/preview/desktop-platforms"])exit(20);
    id description=[NSClassFromString(@"CGVirtualDisplayDescriptor") new];
    [description setValuesForKeysWithDictionary:@{
        @"vendorID":@1317, @"productID":@603, @"serialNum":@8129,
        @"name":@"Harbor Retina", @"maxPixelsWide":@2560, @"maxPixelsHigh":@1600,
        @"sizeInMillimeters":[NSValue valueWithSize:NSMakeSize(310,194)],
        @"redPrimary":[NSValue valueWithPoint:NSMakePoint(.64,.33)],
        @"greenPrimary":[NSValue valueWithPoint:NSMakePoint(.30,.60)],
        @"bluePrimary":[NSValue valueWithPoint:NSMakePoint(.15,.06)],
        @"whitePoint":[NSValue valueWithPoint:NSMakePoint(.3127,.329)],
        @"queue":dispatch_get_main_queue()
    }];
    monitor=[[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:description];
    id settings=[NSClassFromString(@"CGVirtualDisplaySettings") new];
    id mode=[[NSClassFromString(@"CGVirtualDisplayMode") alloc] initWithWidth:1280 height:800 refreshRate:60.0];
    if(!monitor || !mode || !settings)exit(21);
    [settings setValue:@1 forKey:@"hiDPI"];
    [settings setValue:@[mode] forKey:@"modes"];
    if(![monitor applySettings:settings])exit(22);
    settle();
    CGDirectDisplayID display=monitor.displayID;
    CGDisplayConfigRef config;
    if(CGBeginDisplayConfiguration(&config)!=kCGErrorSuccess)exit(23);
    if(CGDisplayIsInMirrorSet(display) &&
       CGConfigureDisplayMirrorOfDisplay(config,display,kCGNullDirectDisplay)!=kCGErrorSuccess)exit(24);
    if(CGConfigureDisplayOrigin(config,display,-1280,56)!=kCGErrorSuccess ||
       CGCompleteDisplayConfiguration(config,kCGConfigureForSession)!=kCGErrorSuccess)exit(25);
    settle();
    CGRect bounds=CGDisplayBounds(display);
    NSLog(@"Virtual monitor %u %@, screens %lu",display,NSStringFromRect(bounds),(unsigned long)NSScreen.screens.count);
    if(NSScreen.screens.count<2 || bounds.origin.x>=0 || !CGDisplayIsActive(display))exit(26);
    return bounds;
}
