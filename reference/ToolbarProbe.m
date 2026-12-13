#import "ToolbarProbe.h"

// Inspect concrete accessibility elements, without consulting renderer IDs,
// dispatch paths or application model state. AppKit can use segmented groups
// in place of the individual buttons that SwiftUI declares.
static void collect(id node, NSMutableArray *controls, NSUInteger depth) {
    if (!node || depth > 12 || ![node respondsToSelector:@selector(accessibilityRole)]) return;
    NSString *role = [node accessibilityRole];
    if ([role isEqual:NSAccessibilityButtonRole] || [role isEqual:NSAccessibilityMenuButtonRole] ||
        [role isEqual:NSAccessibilityMenuItemRole] || [role isEqual:NSAccessibilityRadioButtonRole]) {
        [controls addObject:node];
    }
    if ([node respondsToSelector:@selector(accessibilityChildren)])
        for (id child in [node accessibilityChildren]) collect(child, controls, depth + 1);
}

static NSString *label(id node) {
    NSString *name = [node accessibilityLabel];
    if (!name.length && [node respondsToSelector:@selector(accessibilityTitle)]) name = [node accessibilityTitle];
    return name ?: @"";
}

void probe_native_focus(NSWindow *window, NSString *name) {
    NSMutableArray *controls = [NSMutableArray array];
    collect(window, controls, 0);
    for (id node in controls) {
        if ([label(node) isEqual:name] && [node respondsToSelector:@selector(setAccessibilityFocused:)]) {
            [node setAccessibilityFocused:YES];
            return;
        }
    }
}

bool probe_toolbar_record(void *view, const char *directory, const char *step) {
    id host = (__bridge id)view;
    NSWindow *window = [host isKindOfClass:NSWindow.class] ? host : [host window];
    NSMutableArray *controls = [NSMutableArray array], *rows = [NSMutableArray array];
    collect(host, controls, 0);
    for (id node in controls) {
        [rows addObject:@{@"role": [node accessibilityRole], @"label": label(node),
                          @"enabled": @([node isAccessibilityEnabled]), @"focused": @([node isAccessibilityFocused])}];
    }
    NSString *path = [[NSString stringWithUTF8String:directory] stringByAppendingPathComponent:@"tree.json"];
    NSData *old = [NSData dataWithContentsOfFile:path];
    NSMutableArray *result = old ? [NSJSONSerialization JSONObjectWithData:old options:NSJSONReadingMutableContainers error:nil] : [NSMutableArray array];
    [result addObject:@{@"step": [NSString stringWithUTF8String:step], @"controls": rows,
                        @"key": @(window.isKeyWindow), @"keyboardNavigation": @(NSApp.isFullKeyboardAccessEnabled),
                        @"responder": NSStringFromClass(window.firstResponder.class) ?: @""}];
    NSData *data = [NSJSONSerialization dataWithJSONObject:result options:NSJSONWritingPrettyPrinted | NSJSONWritingSortedKeys error:nil];
    return [data writeToFile:path atomically:YES];
}
