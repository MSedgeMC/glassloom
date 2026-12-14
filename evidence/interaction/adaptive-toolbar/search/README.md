# Editing search through toolbar overflow

Select the final two letters in `lake`, shrink the toolbar and widen it again. Typing `g` tells us whether the original selection survived.

| Observation | SwiftUI navigation item | Glassloom content toolbar |
| --- | --- | --- |
| 520 pt | [Field editor selects ke](swiftui/middle.png) | [Selection retained](mac/light/search/middle.png) |
| 360 pt | [Field removed](swiftui/compact.png) | [Editor and More](mac/light/search/compact.png) |
| 240 pt | [Only the title and overflow remain beside the window controls](swiftui/narrow.png) | [172 pt field](mac/light/search/narrow.png) |
| Back to 640 pt | [Query restored without an active editor](swiftui/restored.png) | [Selection retained](mac/light/search/restored.png) |
| Type g | [lake](swiftui/replace.png) | [lag](mac/light/search/replace.png) |

The [SwiftUI fixture](../../../../reference/interaction/AdaptiveToolbar.swift) clicks a custom navigation TextField once. It resizes the window programmatically with Keyboard Navigation enabled. The [binding](swiftui/search.json) retained the text when AppKit removed the field. SwiftUI’s focus binding stayed false even during editing. The checker uses the actual first responder, editor text and selected range. A range of `[2, 2]` represents location 2 and length 2 in UTF-16. The absent editor is recorded as `[-1, -1]`.

The [Glassloom example](../../../../crates/glassloom/examples/adaptive_toolbar/scene.rs) gives initial focus to a retained search entity and resizes a pane inside a fixed 640 × 240 pt client area. Keeping the editor available while commands move to More is a deliberate difference. The two examples use different placements. These recordings do not establish titlebar geometry, live window dragging, composition or screen reader parity.

## Reproduce

Run `python3 scripts/verify-toolbar-search.py` with Pillow and NumPy to check the saved frames, control trees and callbacks. The [hosted comparison](https://github.com/cloakyard/glassloom/actions/runs/49228151809) captures native SwiftUI, macOS and Windows. Run `./scripts/compare-adaptive-toolbar-linux --search` on a prepared Linux desktop to replay the [40 steps](../../../../ports/toolbar_search.steps) on X11 and Wayland.

- macOS and Windows each use light and dark at 1×. X11 runs at 1×, 1.25×, 1.5× and 2×. Wayland uses light and dark at 1× and 2×. The 12 configurations contribute 480 settled observations.
- The checker reads the Mac view’s NSTextInputClient, Windows UI Automation text ranges and Linux AT-SPI text selections. The Mac editor query is separate from the AX toolbar buttons. Windows exposes only its modal menu subtree during the open menu frame. The field is checked before and after the menu.
- The pixel checks look for selection paint, both edges of the focus ring and the highlighted row. The [64 pt editor](linux/wayland/light/1/tiny.png) hides its magnifier and clear control. The [last completion](linux/x11/1/eighth.png) scrolls into view. Its natural center at 263 pt would be below the window.
- Keyboard focus travels to More, into its first item and back. Tab reaches Previous in the wide layout. The example submits Lagoon and Lyon by keyboard, then Lake by pointer under Water. No command should fire while the menu is dismissed.

## Initial focus on Windows

In the [first scoped replay](https://github.com/cloakyard/glassloom/actions/runs/49225983248), the field [painted a ring](before/light/highlight.png) but the initial focus notification was missed. [Return sent the typed prefix](before/light/app.log). Clicking the field later enabled suggestions, which hid the problem in pointer-only testing. The editor now checks the focus handle during presentation. The [same key sequence](windows/light/search/app.log) tests the first edit before any click.

## Shared material

The [sampler](../../../../crates/glassloom/examples/search_toolbar.rs) has one strength value and one opaque flag. The toolbar passes them to the field and the command group. Narrowing the real X11 window to 300 pt moves the group into More. Choosing Next inline changes Sunrise to Tidal pool. Choosing Next through More then changes Tidal pool to Orchard.

Compare [Clear](material/1/clear.png), [Frosted](material/1/frosted.png) and [Opaque](material/1/opaque.png) on the same Sunrise backdrop. The checker requires the exposed stripes to stay fixed. The table reports the mean absolute difference per RGB channel between the two strength endpoints, out of 255. This measures the response to the shared setting. It does not measure distance from a SwiftUI target.

| X11 scale | Field | Arrows | Narrow field | More |
| --- | ---: | ---: | ---: | ---: |
| 1× | 18.5 | 35.6 | 34.8 | 14.3 |
| 1.25× | 18.5 | 35.7 | 34.7 | 14.2 |
| 1.5× | 18.4 | 35.4 | 34.7 | 13.6 |
| 2× | 18.5 | 35.6 | 34.6 | 14.2 |

Use `python3 scripts/verify-toolbar-material.py` to check these recordings. To capture a fresh set on a prepared Linux host, run the following from the repository root.

```sh
cargo build --locked --manifest-path ports/linux/Cargo.toml --example search_toolbar
run=$(mktemp -d)
scripts/run-x11-study ports/linux/target/debug/examples/search_toolbar ports/linux/toolbar_material.py 'Glass sampler' "$run"
python3 scripts/verify-toolbar-material.py "$run"
```
