import SwiftUI
import HuefletchCore

/// Each button performs an explicit action on Lightroom's current selection.
/// Simply showing or switching the workspace never invokes a command.
struct WorkspaceButtons: View {
    let store: CommandStore
    let group: String
    let layoutID: UUID
    let enabled: Bool

    private struct Action: Identifiable {
        var id: String { title }
        let title: String
        let command: LightroomCommandName
        let argument: String?
        init(_ title: String, _ command: LightroomCommandName, _ argument: String? = nil) {
            self.title = title
            self.command = command
            self.argument = argument
        }
    }

    private var buttons: [Action] {
        switch group {
        case "@Navigation": return [.init("Previous", .previousPhoto), .init("Next", .nextPhoto)]
        case "@Flags": return [.init("Pick", .flagPick), .init("Unflag", .flagRemove), .init("Reject", .flagReject)]
        case "@Rating": return (0...5).map { Action($0 == 0 ? "Clear" : "\($0)★", .rating, String($0)) }
        case "@Labels": return ["red","yellow","green","blue","purple","none"].map {
            Action($0.capitalized, .colorLabel, $0)
        }
        case "@Views": return [.init("Grid", .viewGrid), .init("Loupe", .viewLoupe), .init("Compare", .viewCompare)]
        case "@Ratios": return [.init("1:1", .crop1by1), .init("4:5", .crop4by5), .init("4:3", .crop4by3),
                                .init("5:7", .crop5by7), .init("2:3", .crop2by3), .init("16:9", .crop16by9)]
        case "@Framing": return [.init("Original ratio", .cropOriginal), .init("Reset crop", .cropReset)]
        case "@Modes": return [.init("Heal", .removeModeHeal), .init("Clone", .removeModeClone), .init("Remove", .removeModeRemove)]
        case "@Assisted": return [.init("Detect objects", .removeModeObjects), .init("Generative AI", .removeModeGenerative)]
        case "@Zoom": return [.init("Zoom out", .viewZoomOut), .init("1:1", .viewZoomToOneToOne), .init("Zoom in", .viewZoomIn)]
        default: return []
        }
    }

    var body: some View {
        let actions = buttons
        let columns = min(3, actions.count)
        let linkedCrop = store.layouts.current.id == layoutID && store.layouts.current.panelTool == "compose"
        Grid(horizontalSpacing: 6, verticalSpacing: 6) {
            ForEach(0..<(columns == 0 ? 0 : (actions.count + columns - 1) / columns), id: \.self) { index in
                GridRow {
                    ForEach(Array(actions.dropFirst(index * columns).prefix(columns))) { entry in
                        Button {
                            guard store.isConnected, store.layouts.current.id == layoutID,
                                  PanelWorkspace.resolve(store.context) == store.layouts.workspace else { return }
                            if linkedCrop, let handle = CompositionPanel.ratio(entry.command) {
                                store.basic.frame(handle)
                            } else {
                                store.performPanelAction(entry.command, argument: entry.argument)
                            }
                        } label: {
                            Text(entry.title).frame(maxWidth: .infinity)
                        }
                        .disabled(!enabled || (linkedCrop && !store.basic.canRunTool))
                    }
                }
            }
        }
    }
}
