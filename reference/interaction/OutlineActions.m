// Compare the AX server's replies for a view and a virtual element without GPUI.
// The child records whether the named action actually reached its handler.
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
static NSString *scroll(void) { return NSAccessibilityScrollToVisibleAction; }
static BOOL run(id sender, NSString *action) {
    NSLog(@"received %@ %@", [sender accessibilityLabel], action);
    return YES;
}
@interface LegacyRow: NSView @end
@implementation LegacyRow
- (BOOL)isAccessibilityElement { return YES; }
- (NSString *)accessibilityRole { return NSAccessibilityRowRole; }
- (NSArray *)accessibilityActionNames { return @[scroll(), @"AXExample", NSAccessibilityPressAction]; }
- (void)accessibilityPerformAction:(NSString *)name { run(self,name); }
- (BOOL)accessibilityPerformPress { return run(self,@"press selector"); }
@end
@interface NamedRow: LegacyRow @end
@implementation NamedRow
- (NSString *)accessibilityActionDescription:(NSString *)name { return @"Reveal the row"; }
@end
@interface CustomRow: NSView @end
@implementation CustomRow
- (BOOL)isAccessibilityElement { return YES; }
- (NSString *)accessibilityRole { return NSAccessibilityRowRole; }
- (NSArray *)accessibilityCustomActions {
    return @[[[NSAccessibilityCustomAction alloc] initWithName:scroll() handler:^BOOL(NSAccessibilityCustomAction *action) {
        return run(self,@"custom handler");
    }]];
}
@end
@interface VirtualRow: NSAccessibilityElement @end
@implementation VirtualRow
- (NSArray *)accessibilityActionNames { return @[scroll(), @"AXExample"]; }
- (void)accessibilityPerformAction:(NSString *)name { run(self,name); }
@end
@interface Container: NSView
@property(nonatomic,copy) NSArray *rows;
@end
@implementation Container
- (BOOL)isAccessibilityElement { return YES; }
- (NSString *)accessibilityRole { return NSAccessibilityOutlineRole; }
- (NSArray *)accessibilityRows { return self.rows; }
@end
static id readValue(AXUIElementRef node, CFStringRef attr) {
    CFTypeRef result=NULL;
    AXUIElementCopyAttributeValue(node,attr,&result);
    return CFBridgingRelease(result);
}
static void inspect(AXUIElementRef node, int depth) {
    if (depth>6) return;
    if ([readValue(node,kAXRoleAttribute) isEqual:@"AXOutline"]) {
        for (id row in readValue(node, CFSTR("AXRows"))) {
            AXUIElementRef ref=(__bridge AXUIElementRef)row;
            CFArrayRef names=NULL;
            AXUIElementCopyActionNames(ref,&names);
            NSArray *actions=CFBridgingRelease(names);
            NSLog(@"%@ actions %@",readValue(ref,kAXDescriptionAttribute),actions);
            for (NSString *name in [NSOrderedSet orderedSetWithArray:[actions arrayByAddingObject:scroll()]]) {
                NSLog(@"%@ = %d",name,AXUIElementPerformAction(ref,(__bridge CFStringRef)name));
            }
        }
        return;
    }
    for (id child in readValue(node,kAXChildrenAttribute)) inspect((__bridge AXUIElementRef)child,depth+1);
}
int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc>1) {
            if (AXIsProcessTrusted()) {
                AXUIElementRef app=AXUIElementCreateApplication(atoi(argv[1]));
                inspect(app,0);
                CFRelease(app);
            }
            return 0;
        }
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        NSRect rect=NSMakeRect(0,0,340,250);
        NSWindow *w=[[NSWindow alloc] initWithContentRect:rect styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        Container *tree=[[Container alloc] initWithFrame:rect];
        [w.contentView addSubview:tree];
        NSMutableArray *rows=[NSMutableArray new];
        for (Class cls in @[LegacyRow.class,NamedRow.class,CustomRow.class,LegacyRow.class]) {
            NSView *r=[[cls alloc] initWithFrame:NSMakeRect(0,32*rows.count,300,30)];
            r.accessibilityLabel=rows.count==3?@"Detached":NSStringFromClass(cls);
            if (rows.count<3) [tree addSubview:r]; else r.accessibilityParent=tree;
            [rows addObject:r];
        }
        VirtualRow *v=[VirtualRow new];
        v.accessibilityRole=NSAccessibilityRowRole;
        v.accessibilityLabel=@"Virtual";
        v.accessibilityParent=tree;
        [rows addObject:v];
        tree.rows=rows;
        [w center];
        [w makeKeyAndOrderFront:nil];
        [NSApp activateIgnoringOtherApps:YES];
        [NSApp run];
    }
}
