#import <AppKit/AppKit.h>

// Inspect concrete accessibility elements, without consulting renderer IDs,
// dispatch paths or application model state.
static void collect(id node, NSMutableArray *controls, NSUInteger depth) {
    if (!node || depth > 12 || ![node respondsToSelector:@selector(accessibilityRole)]) return;
    NSString *role = [node accessibilityRole];
    if ([role isEqual:NSAccessibilityStaticTextRole] || [role isEqual:NSAccessibilityButtonRole] || [role isEqual:NSAccessibilityMenuButtonRole] ||
        [role isEqual:NSAccessibilityMenuItemRole] || [role isEqual:NSAccessibilityRadioButtonRole]) {
        [controls addObject:node];
    }
    if ([node respondsToSelector:@selector(accessibilityChildren)])
        for (id child in [node accessibilityChildren]) collect(child, controls, depth + 1);
}

static NSString *label(id node) {
    if ([[node accessibilityRole] isEqual:NSAccessibilityStaticTextRole]) return [node accessibilityValue] ?: @"";
    NSString *name = [node accessibilityLabel];
    if (!name.length && [node respondsToSelector:@selector(accessibilityTitle)]) name = [node accessibilityTitle];
    return name ?: @"";
}

bool probe_toolbar_record(void *view, const char *directory, const char *step, bool search) {
    id host = (__bridge id)view;
    NSWindow *window = [host window];
    NSMutableArray *controls = [NSMutableArray array], *rows = [NSMutableArray array];
    collect(host, controls, 0);
    for (id node in controls) {
        [rows addObject:@{@"role": [node accessibilityRole], @"label": label(node),
                          @"enabled": @([node isAccessibilityEnabled]), @"focused": @([node isAccessibilityFocused])}];
    }
    NSString *path = [[NSString stringWithUTF8String:directory] stringByAppendingPathComponent:@"tree.json"];
    NSData *old = [NSData dataWithContentsOfFile:path];
    NSMutableArray *result = old ? [NSJSONSerialization JSONObjectWithData:old options:NSJSONReadingMutableContainers error:nil] : [NSMutableArray array];
    NSMutableDictionary *row = [@{@"step": [NSString stringWithUTF8String:step], @"controls": rows,
                        @"key": @(window.isKeyWindow), @"keyboardNavigation": @(NSApp.isFullKeyboardAccessEnabled),
                        @"responder": NSStringFromClass(window.firstResponder.class) ?: @""} mutableCopy];
    if (search) {
        // Only the synthetic Find places example requests input data.
        id<NSTextInputClient> client = host;
        NSRange selected = [client selectedRange];
        if (selected.location != NSNotFound && selected.location <= 64) {
            NSRange actual = NSMakeRange(0, 0);
            NSAttributedString *value = [client attributedSubstringForProposedRange:NSMakeRange(0, 64)
                                                                        actualRange:&actual];
            row[@"editor"] = @{@"value": value.string ?: @"", @"start": @(selected.location),
                               @"end": @(NSMaxRange(selected))};
        }
    }
    [result addObject:row];
    NSData *data = [NSJSONSerialization dataWithJSONObject:result options:NSJSONWritingPrettyPrinted | NSJSONWritingSortedKeys error:nil];
    return [data writeToFile:path atomically:YES];
}
