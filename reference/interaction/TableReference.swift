import AppKit
import SwiftUI

private struct Entry: Identifiable {
    let id: Int
    let title: String
    let genre: String
    let tracks: Int
}

private final class Catalog: ObservableObject {
    @Published var selection: Int?
    @Published var order = [KeyPathComparator(\Entry.title)]
    @Published var albums = [
        Entry(id: 1, title: "Albums", genre: "Folder", tracks: 18),
        Entry(id: 2, title: "Cascade", genre: "Ambient", tracks: 12),
        Entry(id: 3, title: "Dawn", genre: "Jazz", tracks: 8),
        Entry(id: 4, title: "Fields", genre: "Acoustic", tracks: 15),
        Entry(id: 5, title: "Glass", genre: "Ambient", tracks: 4),
        Entry(id: 6, title: "Harbor", genre: "Folk", tracks: 11),
        Entry(id: 7, title: "Moss", genre: "Acoustic", tracks: 7),
        Entry(id: 8, title: "North", genre: "Jazz", tracks: 10),
        Entry(id: 9, title: "Orbit", genre: "Electronic", tracks: 14),
        Entry(id: 10, title: "Pine", genre: "Folk", tracks: 3),
        Entry(id: 11, title: "Rain", genre: "Ambient", tracks: 9),
        Entry(id: 12, title: "Surf", genre: "Electronic", tracks: 6),
        Entry(id: 13, title: "Wind", genre: "Jazz", tracks: 5),
    ]
    private(set) var commands = [String]()
    func move(_ index: Int, by delta: Int) {
        commands.append(delta > 0 ? "Move down" : "Move up")
        albums.swapAt(index, index + delta)
    }

    @Published var children = [
        Entry(id: 14, title: "Blue Hour", genre: "Jazz", tracks: 11),
        Entry(id: 15, title: "Echo", genre: "Ambient", tracks: 7),
    ]
}

private struct Music: View {
    @ObservedObject var model: Catalog
    var body: some View {
        VStack(spacing: 0) {
            ZStack {
                Color(red: 56/255, green: 143/255, blue: 163/255)
                Color.orange.frame(width: 18).offset(x: 125)
                HStack {
                    Text("Library").fontWeight(.semibold)
                    Spacer()
                    Text("13 releases")
                }.padding(.horizontal, 18).frame(width: 520, height: 40)
                    .glassEffect(.regular, in: .capsule)
            }.frame(height: 64)
            Table(of: Entry.self, selection: $model.selection, sortOrder: $model.order) {
                TableColumn("Title", value: \.title) { entry in
                    HStack(spacing: 8) {
                        Color(.sRGB, red: 0.95, green: 0.18, blue: Double(entry.id) / 16)
                            .frame(width: 12, height: 12).cornerRadius(3)
                        Text(entry.title)
                    }
                }.width(min: 140, ideal: 232, max: 320)
                TableColumn("Genre", value: \.genre).width(min: 100, ideal: 160, max: 230)
                TableColumn("Tracks", value: \.tracks) { entry in
                    Text(String(entry.tracks)).monospacedDigit()
                }.width(min: 70, ideal: 100, max: 180)
            } rows: {
                ForEach(model.albums.sorted(using: model.order)) { entry in
                    if entry.id == 1 {
                        DisclosureTableRow(entry) {
                            ForEach(model.children.sorted(using: model.order)) { child in
                                TableRow(child)
                            }
                        }
                    } else {
                        TableRow(entry)
                    }
                }
            }
            .contextMenu(forSelectionType: Int.self) { ids in
                if model.order.isEmpty, ids.count == 1, let id = ids.first,
                   let index = model.albums.firstIndex(where: { $0.id == id }) {
                    Button("Move up") { model.move(index, by: -1) }.disabled(index == 0)
                    Button("Move down") { model.move(index, by: 1) }.disabled(index == model.albums.count - 1)
                }
            }
        }.frame(width: 560, height: 328)
    }
}

private final class StudyWindow: NSWindow {
    override var canBecomeKey: Bool { true }
}

private func table(in view: NSView) -> NSTableView? {
    if let result = view as? NSTableView { return result }
    for child in view.subviews {
        if let result = table(in: child) { return result }
    }
    return nil
}

@main private enum TableReference {
    @MainActor static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.regular)
        let window = StudyWindow(contentRect: CGRect(x: 0, y: 0, width: 560, height: 328),
                                 styleMask: [.borderless], backing: .buffered, defer: false)
        window.appearance = NSAppearance(named: CommandLine.arguments[2] == "dark" ? .darkAqua : .aqua)
        let model = Catalog()
        let view = NSHostingView(rootView: Music(model: model))
        window.contentView = view
        window.center()
        window.makeKeyAndOrderFront(nil)
        app.activate(ignoringOtherApps: true)
        Task { @MainActor in
            do {
                let out = URL(fileURLWithPath: CommandLine.arguments[1])
                try await Task.sleep(for: .milliseconds(600))
                let recorder = try await ControlRecording(windowID: window.windowNumber, scale: window.backingScaleFactor)
                guard let grid = table(in: view) else { throw ReplayError(message: "Missing native table") }
                let steps = try String(contentsOfFile: CommandLine.arguments[3], encoding: .utf8)
                var states = [[String: Any]]()
                for line in steps.split(separator: "\n") {
                    let parts = line.split(separator: ":").map(String.init)
                    let name = parts[0]
                    if parts.count == 3 || parts.count == 5 {
                        let x = CGFloat(Int(parts[1])!), y = CGFloat(Int(parts[2])!)
                        let toX = parts.count == 5 ? CGFloat(Int(parts[3])!) : x
                        let toY = parts.count == 5 ? CGFloat(Int(parts[4])!) : y
                        recorder.mouse(.leftMouseDown, x, y)
                        try await Task.sleep(for: .milliseconds(65))
                        if parts.count == 5 {
                            recorder.mouse(.leftMouseDragged, toX, toY)
                            try await Task.sleep(for: .milliseconds(90))
                        }
                        recorder.mouse(.leftMouseUp, toX, toY)
                    } else if parts.count == 2 {
                        let code: UInt16 = ["left": 123, "right": 124, "up": 126, "down": 125][parts[1]]!
                        let c = String(UnicodeScalar([123: 0xf702, 124: 0xf703, 125: 0xf701, 126: 0xf700][code]!)!)
                        recorder.key(true, c, code, modifiers: [.function, .numericPad])
                        recorder.key(false, c, code, modifiers: [.function, .numericPad])
                    }
                    try await Task.sleep(for: .milliseconds(380))
                    guard window.isKeyWindow && app.isActive else { throw ReplayError(message: "Inactive table") }
                    try await recorder.capture(to: out.appendingPathComponent(name + ".png"))
                    let order = model.order[0]
                    let key = order.keyPath == \Entry.title ? "title" : order.keyPath == \Entry.tracks ? "tracks" : "genre"
                    let row = grid.convert(grid.rect(ofRow: 0), to: nil)
                    let columns = grid.tableColumns.indices.map { index -> CGFloat in
                        grid.convert(grid.rect(ofColumn: index), to: nil).maxX
                    }
                    let state: [String: Any] = ["state": name, "selection": model.selection ?? 0,
                        "rows": grid.numberOfRows, "column": key, "descending": order.order == .reverse,
                        "firstCenter": 328 - row.midY, "pitch": row.height, "columns": columns,
                        "scale": window.backingScaleFactor, "active": window.isKeyWindow,
                        "appearance": window.effectiveAppearance.name.rawValue,
                        "outline": grid is NSOutlineView]
                    states.append(state)
                    print(state)
                    try JSONSerialization.data(withJSONObject: states, options: [.prettyPrinted, .sortedKeys])
                        .write(to: out.appendingPathComponent("states.json"))
                }
                // Measure host edits separately from commands invoked through
                // the SwiftUI selection menu. The edge drops use host updates.
                var edits = [[String: Any]]()
                var moves = [[String: Any]]()
                @MainActor func snapshot(_ name: String, move: Bool = false) async throws {
                    try await Task.sleep(for: .milliseconds(460))
                    guard app.isActive && window.isKeyWindow else {
                        throw ReplayError(message: "Inactive table after edit")
                    }
                    try await recorder.capture(to: out.appendingPathComponent(name + ".png"))
                    let row = grid.convert(grid.rect(ofRow: 0), to: nil)
                    let columns = grid.tableColumns.indices.compactMap { index -> CGFloat? in
                        if grid.tableColumns[index].isHidden { return nil }
                        return grid.convert(grid.rect(ofColumn: index), to: nil).maxX
                    }
                    let state: [String: Any] = ["state": name, "selection": model.selection ?? 0,
                        "rows": grid.numberOfRows, "columns": columns, "firstCenter": 328 - row.midY,
                        "pitch": row.height, "active": window.isKeyWindow,
                        "scale": window.backingScaleFactor, "appearance": window.effectiveAppearance.name.rawValue]
                    print(state)
                    if move {
                        moves.append(state.merging(["commands": model.commands]) { _, new in new })
                    } else {
                        edits.append(state)
                    }
                    try JSONSerialization.data(withJSONObject: move ? moves : edits, options: [.prettyPrinted, .sortedKeys])
                        .write(to: out.appendingPathComponent(move ? "moves.json" : "edits.json"))
                }
                grid.scrollRowToVisible(0)
                model.selection = 2
                try await snapshot("selected")
                let genre = grid.tableColumns[1]
                genre.isHidden = true
                try await snapshot("hidden")
                genre.isHidden = false
                try await snapshot("shown")
                model.order = []
                model.albums.move(fromOffsets: IndexSet(integer: 1), toOffset: 0)
                try await snapshot("manual")
                // Ask the actual outline for the SwiftUI selection menu at
                // the row. Invoke its enabled NSMenuItem, never the model.
                for (index, command) in ["Move down", "Move up"].enumerated() {
                    let position = NSPoint(x: 100, y: 328 - 109 - CGFloat(index * 24))
                    guard let event = NSEvent.mouseEvent(with: .rightMouseDown, location: position,
                        modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                        windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1),
                        let menu = grid.menu(for: event) else {
                        throw ReplayError(message: "Missing context menu on \(type(of: grid))")
                    }
                    menu.update()
                    let items = menu.items.map { "\($0.title) \($0.isEnabled)" }
                    print("SwiftUI selection menu", items)
                    let item = menu.indexOfItem(withTitle: command)
                    guard item >= 0 && menu.items[item].isEnabled else {
                        throw ReplayError(message: "Missing \(command) in \(items)")
                    }
                    menu.performActionForItem(at: item)
                    try await Task.sleep(for: .milliseconds(250))
                    guard model.commands.count == index + 1 && model.commands.last == command else {
                        throw ReplayError(message: "Expected \(command), received \(model.commands)")
                    }
                    try await snapshot(index == 0 ? "menu-down" : "menu-up", move: true)
                }
                model.albums.move(fromOffsets: IndexSet(integer: 0), toOffset: model.albums.count)
                try await Task.sleep(for: .milliseconds(250))
                grid.scrollRowToVisible(grid.numberOfRows - 1)
                try await snapshot("edge-drop", move: true)
                model.albums.move(fromOffsets: IndexSet(integer: model.albums.count - 1), toOffset: 0)
                try await Task.sleep(for: .milliseconds(250))
                grid.scrollRowToVisible(0)
                try await snapshot("edge-return", move: true)
                model.albums.move(fromOffsets: IndexSet(integer: 0), toOffset: 3)
                try await snapshot("drag")
                model.albums.move(fromOffsets: IndexSet(integer: 2), toOffset: 1)
                try await snapshot("key-up")
                model.albums.move(fromOffsets: IndexSet(integer: 1), toOffset: 3)
                try await snapshot("key-down")
                guard let outline = grid as? NSOutlineView else { throw ReplayError(message: "Missing outline") }
                outline.expandItem(outline.item(atRow: 0))
                try await snapshot("open")
                model.selection = 14
                model.children.swapAt(0, 1)
                try await snapshot("nested")
                model.selection = 1
                model.albums.move(fromOffsets: IndexSet(integer: 0), toOffset: 3)
                try await snapshot("branch")
                model.order = [KeyPathComparator(\Entry.title)]
                try await snapshot("sorted")
                exit(0)
            } catch { print(error); exit(1) }
        }
        app.run()
    }
}
