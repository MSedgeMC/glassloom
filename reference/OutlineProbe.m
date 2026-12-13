#import <AppKit/AppKit.h>

// Use AppKit's public accessibility interface, independently of Glassloom's
// view classes and IDs. A weak map detects replacement of a retained row.
static NSNumber *identity(id element) {
    static NSMapTable *identities;
    static NSUInteger next;
    if (!identities) identities = [NSMapTable weakToStrongObjectsMapTable];
    NSNumber *token = [identities objectForKey:element];
    if (!token) {
        token = @(++next);
        [identities setObject:token forKey:element];
    }
    return token;
}

static NSArray *children(NSView *host, NSString *role) {
    NSMutableArray *matches = [NSMutableArray array];
    for (id child in host.accessibilityChildren)
        if ([[child accessibilityRole] isEqual:role]) [matches addObject:child];
    return matches;
}

static NSString *label(id element) { return [element accessibilityLabel] ?: @""; }

// The probe runs on the main thread inside GPUI's update. Invoke the
// accessibility selector on a subsequent AppKit turn, like an external client.
bool probe_outline_action(void *view, uint8_t action, const char *name) {
    NSView *host = (__bridge NSView *)view;
    NSView *tree = children(host, NSAccessibilityOutlineRole).firstObject;
    NSArray *targets = action == 3 ? tree.accessibilityColumns :
                       action == 4 ? children(host, NSAccessibilityMenuItemRole) : tree.accessibilityRows;
    for (NSView *node in targets) {
        if (![label(node) isEqual:[NSString stringWithUTF8String:name]]) continue;
        if (!node.isAccessibilityEnabled) {
            NSLog(@"Disabled AppKit target %s (%@)", name, node.accessibilityRole);
            return false;
        }
        SEL selector = action == 1 || action == 2 ? @selector(setAccessibilityDisclosed:) :
                       action == 5 ? @selector(accessibilityPerformShowMenu) : @selector(accessibilityPerformPress);
        if (![node isAccessibilitySelectorAllowed:selector]) {
            NSLog(@"Unavailable AppKit action %@ on %s", NSStringFromSelector(selector), name);
            return false;
        }
        dispatch_async(dispatch_get_main_queue(), ^{
            if (action == 1 || action == 2) {
                [node setAccessibilityDisclosed:action == 1];
            } else if (action == 5) {
                if (![node accessibilityPerformShowMenu]) abort();
            } else if (![node accessibilityPerformPress]) abort();
        });
        return true;
    }
    NSLog(@"No accessible target for %s among %@", name, targets);
    return false;
}

bool probe_outline_record(void *view, const char *file, const char *step, const char *input) {
    NSView *host = (__bridge NSView *)view;
    NSArray *outlines = children(host, NSAccessibilityOutlineRole);
    if (outlines.count != 1) {
        NSLog(@"Expected one outline, found %@ in %@", outlines, host.accessibilityChildren);
        return false;
    }
    NSView *tree = outlines.firstObject;
    NSRect frame = tree.accessibilityFrame;
    NSMutableArray *rows = [NSMutableArray array], *headers = [NSMutableArray array],
                   *menu = [NSMutableArray array], *headings = [NSMutableArray array];
    for (NSView *column in tree.accessibilityColumns) {
        [headers addObject:@[label(column), @(column.accessibilityIndex), @(NSWidth(column.accessibilityFrame))]];
    }
    for (NSView *node in tree.accessibilityChildren)
        if ([node.accessibilityRole isEqual:@"AXHeading"]) [headings addObject:label(node)];
    for (NSView *row in tree.accessibilityVisibleRows) {
        NSRect rect = row.accessibilityFrame;
        NSMutableArray *cells = [NSMutableArray array];
        for (NSView *cell in row.accessibilityChildren) {
            if (![cell.accessibilityRole isEqual:NSAccessibilityCellRole]) return false;
            [cells addObject:label(cell)];
        }
        if (![row.accessibilityRole isEqual:NSAccessibilityRowRole] || !row.isAccessibilityEnabled) return false;
        [rows addObject:@{@"name":label(row), @"token":identity(row), @"index":@(row.accessibilityIndex),
            @"level":@(row.accessibilityDisclosureLevel), @"selected":@(row.isAccessibilitySelected),
            @"focused":@(row.isAccessibilityFocused), @"cells":cells,
            @"expanded":[row isAccessibilitySelectorAllowed:@selector(setAccessibilityDisclosed:)] ?
                @(row.isAccessibilityDisclosed) : NSNull.null,
            @"y":@(NSMaxY(frame)-NSMaxY(rect)), @"height":@(NSHeight(rect))}];
    }
    for (NSView *item in children(host, NSAccessibilityMenuItemRole)) {
        [menu addObject:@[label(item), @(item.isAccessibilityEnabled), @(item.isAccessibilityFocused)]];
    }
    NSDictionary *state = @{@"step":[NSString stringWithUTF8String:step],
        @"action":[NSString stringWithUTF8String:input], @"name":label(tree), @"token":identity(tree),
        @"count":@(tree.accessibilityRowCount), @"focused":@(tree.isAccessibilityFocused),
        @"selected":[tree.accessibilitySelectedRows valueForKey:@"accessibilityLabel"],
        @"headers":headers, @"headings":headings, @"rows":rows, @"menu":menu};
    NSData *data = [NSJSONSerialization dataWithJSONObject:state options:NSJSONWritingSortedKeys error:NULL];
    if (!data) return false;
    FILE *out = fopen(file, "a");
    if (!out) return false;
    bool ok = fwrite(data.bytes, 1, data.length, out) == data.length && fputc('\n', out) != EOF;
    return fclose(out) == 0 && ok;
}
