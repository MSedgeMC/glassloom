#import <AppKit/AppKit.h>

typedef struct {
    double x, y, width, height;
    size_t start, end;
    uint8_t kind;
    bool selected, focused;
} SearchState;

typedef void (*SearchAction)(void *, uint8_t, const uint8_t *, size_t, size_t);

@interface GlassSearchPeer : NSView
@property(nonatomic) void *context;
@property(nonatomic) SearchAction action;
@property(nonatomic) SearchState snapshot;
@property(nonatomic, copy) NSString *name;
@property(nonatomic, copy) NSString *text;
@end

@implementation GlassSearchPeer
- (NSView *)hitTest:(NSPoint)point { return nil; }
- (BOOL)isAccessibilityElement { return !self.hidden; }
- (NSString *)accessibilityRole {
    switch (self.snapshot.kind) {
        case 1: return NSAccessibilityRadioButtonRole;
        case 2: return NSAccessibilityRowRole;
        default: return NSAccessibilityTextFieldRole;
    }
}
- (NSString *)accessibilitySubrole { return self.snapshot.kind == 0 ? NSAccessibilitySearchFieldSubrole : nil; }
- (NSString *)accessibilityLabel { return self.name; }
- (BOOL)isAccessibilityEnabled { return YES; }
- (BOOL)isAccessibilityFocused { return self.snapshot.focused; }
- (BOOL)isAccessibilitySelected { return self.snapshot.selected; }
- (id)accessibilityValue {
    if (self.snapshot.kind == 0) return self.text;
    return self.snapshot.kind == 1 ? @(self.snapshot.selected) : nil;
}
- (NSInteger)accessibilityNumberOfCharacters { return self.text.length; }
- (NSRange)accessibilitySelectedTextRange {
    return NSMakeRange(self.snapshot.start, self.snapshot.end - self.snapshot.start);
}
- (NSString *)accessibilitySelectedText {
    return self.snapshot.kind == 0 ? [self.text substringWithRange:self.accessibilitySelectedTextRange] : nil;
}
- (void)setAccessibilityFocused:(BOOL)focused {
    if (focused && self.action && !self.hidden) self.action(self.context, 0, NULL, 0, 0);
}
- (BOOL)accessibilityPerformPress {
    if (!self.action || self.hidden) return NO;
    self.action(self.context, 1, NULL, 0, 0);
    return YES;
}
- (void)setAccessibilityValue:(id)value {
    if (self.snapshot.kind || !self.action || self.hidden || ![value isKindOfClass:NSString.class]) return;
    self.action(self.context, 2, (const uint8_t *)[value UTF8String],
                [value lengthOfBytesUsingEncoding:NSUTF8StringEncoding], 0);
}
- (void)setAccessibilitySelectedTextRange:(NSRange)range {
    if (self.snapshot.kind || !self.action || self.hidden ||
        range.location > self.text.length || range.length > self.text.length - range.location) return;
    self.action(self.context, 3, NULL, range.location, NSMaxRange(range));
}
@end

void *glass_search_new(void *host, void *context, SearchAction action) {
    GlassSearchPeer *view = [[GlassSearchPeer alloc] initWithFrame:NSZeroRect];
    view.context = context;
    view.action = action;
    [(__bridge NSView *)host addSubview:view];
    return (__bridge_retained void *)view;
}

void glass_search_update(void *handle, const SearchState *state,
                         const uint8_t *name, size_t length, const uint8_t *text, size_t bytes) {
    GlassSearchPeer *view = (__bridge GlassSearchPeer *)handle;
    SearchState old = view.snapshot;
    NSString *value = [[NSString alloc] initWithBytes:text length:bytes encoding:NSUTF8StringEncoding];
    BOOL changed = ![view.text isEqualToString:value] || old.selected != state->selected;
    view.name = [[NSString alloc] initWithBytes:name length:length encoding:NSUTF8StringEncoding];
    view.snapshot = *state;
    view.text = value;
    NSView *host = view.superview;
    NSRect frame = NSMakeRect(state->x, state->y, MAX(state->width, 0), MAX(state->height, 0));
    if (!host.isFlipped) frame.origin.y = NSHeight(host.bounds) - NSMaxY(frame);
    view.hidden = NSIsEmptyRect(frame);
    if (!NSEqualRects(frame, view.frame)) view.frame = frame;
    if (view.hidden) return;
    if (changed) NSAccessibilityPostNotification(view, NSAccessibilityValueChangedNotification);
    if (!state->kind && (old.start != state->start || old.end != state->end))
        NSAccessibilityPostNotification(view, NSAccessibilitySelectedTextChangedNotification);
    if (!old.focused && state->focused)
        NSAccessibilityPostNotification(view, NSAccessibilityFocusedUIElementChangedNotification);
}

void glass_search_drop(void *handle) {
    GlassSearchPeer *view = (__bridge_transfer GlassSearchPeer *)handle;
    view.action = NULL;
    [view removeFromSuperview];
}
