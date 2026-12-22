import SwiftUI
import HuefletchCore

struct CompositionPanel: View {
    let store: CommandStore
    let layoutID: UUID
    let matches: Bool
    let sample: Bool
    @State private var step = 5

    private static let symbols = ["arrow.up.left", "arrow.up", "arrow.up.right",
                                  "arrow.left", "scope", "arrow.right",
                                  "arrow.down.left", "arrow.down", "arrow.down.right"]
    private static let labels = ["Move up and left", "Move up", "Move up and right",
                                 "Move left", "Center crop", "Move right",
                                 "Move down and left", "Move down", "Move down and right"]

    static func ratio(_ command: LightroomCommandName) -> String? {
        switch command {
        case .cropOriginal: "Original"
        case .cropReset: "Reset"
        case .crop1by1: "1:1"
        case .crop4by5: "4:5"
        case .crop4by3: "4:3"
        case .crop5by7: "5:7"
        case .crop2by3: "2:3"
        case .crop16by9: "16:9"
        default: nil
        }
    }

    private func move(_ handle: String, x: Int = 0, y: Int = 0) {
        guard !sample, matches, store.layouts.current.id == layoutID,
              PanelWorkspace.resolve(store.context) == .crop else { return }
        store.basic.frame(handle, x: Double(x * step), y: Double(y * step))
    }

    var body: some View {
        VStack(spacing: 8) {
            HStack(spacing: 16) {
                Grid(horizontalSpacing: 4, verticalSpacing: 4) {
                    ForEach(0..<3, id: \.self) { row in
                        GridRow {
                            ForEach(0..<3, id: \.self) { col in
                                let index = row * 3 + col
                                Button {
                                    move(index == 4 ? "Center" : "Pan", x: col - 1, y: row - 1)
                                } label: {
                                    Image(systemName: Self.symbols[index]).frame(width: 20, height: 20)
                                }
                                .accessibilityLabel(Self.labels[index]).help(Self.labels[index])
                            }
                        }
                    }
                }
                VStack(spacing: 6) {
                    Picker("Step", selection: $step) {
                        ForEach([1, 5, 10], id: \.self) { value in Text("\(value)%").tag(value) }
                    }.labelsHidden().pickerStyle(.segmented).controlSize(.small)
                    Button { move("Zoom", y: 1) } label: {
                        Label("Zoom in", systemImage: "plus.magnifyingglass").frame(maxWidth: .infinity)
                    }
                    Button { move("Zoom", y: -1) } label: {
                        Label("Zoom out", systemImage: "minus.magnifyingglass").frame(maxWidth: .infinity)
                    }
                }
            }.disabled(!sample && (!matches || !store.basic.canRunTool))
            Text(sample ? "Crop 75.0% × 75.0%" : store.basic.frameResult ?? "Use an unrotated crop. The middle button centers it.")
                .font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}
