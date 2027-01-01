#pragma once
#import <AppKit/AppKit.h>

// Quartz is top-left and AppKit is bottom-left. Use the *active* screen's
// pixel grid for every coordinate (including negative origins), and the
// primary display's height in points for the flip.
static inline void ox_pixels(CGRect b, double scale, int *r) {
    r[0]=lround(CGRectGetMinX(b)*scale);
    r[1]=lround(CGRectGetMinY(b)*scale);
    r[2]=lround(CGRectGetMaxX(b)*scale)-r[0];
    r[3]=lround(CGRectGetMaxY(b)*scale)-r[1];
}
static inline NSRect ox_appkit_rect(const int *r, double s, double primaryHeight) {
    return NSMakeRect(r[0]/s,primaryHeight-(r[1]+(double)r[3])/s,r[2]/s,r[3]/s);
}
static inline CGRect ox_quartz_rect(NSRect b, double primaryHeight) {
    return CGRectMake(NSMinX(b),primaryHeight-NSMaxY(b),NSWidth(b),NSHeight(b));
}
