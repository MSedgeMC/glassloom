import SwiftUI

// Inspect the actual NSToolbar that SwiftUI installs in the window. The
// content has no minimum width other than the test's smallest window.
@main
struct AdaptiveToolbar: App {
    @State private var actions = [String]()
    @State private var running = false

    init() {
        alarm(24)
        NSLog("Starting SwiftUI toolbar")
        NSApplication.shared.setActivationPolicy(.regular)
        NSApp.appearance = NSAppearance(named: ProcessInfo.processInfo.environment["STUDY_THEME"] == "dark" ? .darkAqua : .aqua)
    }

    var body: some Scene {
        WindowGroup("Places", id: "tools") {
            Text(actions.last ?? "Places")
                .frame(minWidth: 100, maxWidth: .infinity, minHeight: 180, maxHeight: .infinity)
                .toolbar {
                    ToolbarItem(placement: .primaryAction) {
                        ControlGroup {
                            Button("Previous", systemImage: "chevron.left") { actions.append("Previous") }
                            Button("Next", systemImage: "chevron.right") { actions.append("Next") }
                        } label: { Label("Navigate", systemImage: "arrow.left.arrow.right") }
                    }
                    ToolbarSpacer(.flexible, placement: .primaryAction)
                    ToolbarItem(placement: .primaryAction) {
                        ControlGroup {
                            Button("Pin", systemImage: "pin") { actions.append("Pin") }
                            Button("Copy", systemImage: "doc.on.doc") { actions.append("Copy") }.disabled(true)
                            Button("Share", systemImage: "square.and.arrow.up") { actions.append("Share") }
                        } label: { Label("Organize", systemImage: "folder") }
                    }
                    ToolbarSpacer(.fixed, placement: .primaryAction)
                    ToolbarItem(placement: .primaryAction) {
                        Button("Add", systemImage: "plus") { actions.append("Add") }
                    }
                }
                .onAppear {
                    NSLog("Toolbar appeared")
                    if running { return }
                    running = true
                    NSApp.activate(ignoringOtherApps: true)
                    Task { @MainActor in
                        do { try await run() } catch { print(error); exit(1) }
                        exit(0)
                    }
                }
        }
        .defaultSize(width: 640, height: 260)
        .restorationBehavior(.disabled)
    }

    @MainActor
    func run() async throws {
        NSLog("Preparing measurement")
        try await Task.sleep(for: .milliseconds(650))
        guard let window = NSApp.keyWindow, let bar = window.toolbar else {
            throw ReplayError(message: "Missing SwiftUI toolbar")
        }
        let folder = URL(fileURLWithPath: ProcessInfo.processInfo.environment["STUDY_DIR"]!)
        var result = [[String: Any]]()
        for (step, width) in [640, 520, 440, 400, 360, 320, 280, 240, 200, 640].enumerated() {
            NSLog("Toolbar window at %d", width)
            var rect = window.frame
            rect.size.width = CGFloat(width)
            window.setFrame(rect, display: true)
            try await Task.sleep(for: .milliseconds(420))
            let capture = try await ControlRecording(windowID: window.windowNumber, scale: window.backingScaleFactor)
            try await capture.capture(to: folder.appendingPathComponent("frame-\(step).png"))
            let items: [[String: Any]] = bar.items.map { item in
                var details: [String: Any] = [
                    "id": item.itemIdentifier.rawValue, "label": item.label,
                    "menu": item.menuFormRepresentation?.title ?? "",
                    "visible": bar.visibleItems?.contains(item) == true,
                    "enabled": item.isEnabled
                ]
                if let view = item.view, view.window == window {
                    let b = view.convert(view.bounds, to: nil)
                    details["frame"] = [b.minX, window.frame.height - b.maxY, b.width, b.height]
                }
                if let group = item as? NSToolbarItemGroup {
                    details["members"] = group.subitems.map { [$0.label, $0.isEnabled ? "on" : "off"] }
                }
                return details
            }
            result.append(["width": window.frame.width, "items": items, "actions": actions,
                           "active": window.isKeyWindow, "scale": window.backingScaleFactor,
                           "appearance": window.effectiveAppearance.name.rawValue,
                           "reduceMotion": NSWorkspace.shared.accessibilityDisplayShouldReduceMotion,
                           "reduceTransparency": NSWorkspace.shared.accessibilityDisplayShouldReduceTransparency])
            try JSONSerialization.data(withJSONObject: result, options: [.prettyPrinted, .sortedKeys])
                .write(to: folder.appendingPathComponent("toolbar.json"))
        }
    }
}
