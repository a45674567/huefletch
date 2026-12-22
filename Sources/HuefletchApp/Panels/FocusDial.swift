import SwiftUI
import HuefletchCore

/// Keep the eight radial slots and opener stable in existing profiles.
/// These five additional keys are reserved for keyboard-emulating controllers.
enum FocusKey: Int, CaseIterable, Identifiable {
    case decrease = 9, increase, previous, next, toggleStep
    var id: Int { rawValue }
    var title: String {
        switch self {
        case .decrease: "Decrease"
        case .increase: "Increase"
        case .previous: "Previous slider"
        case .next: "Next slider"
        case .toggleStep: "Switch step size"
        }
    }
    var icon: String {
        switch self {
        case .decrease: "minus"
        case .increase: "plus"
        case .previous: "chevron.up"
        case .next: "chevron.down"
        case .toggleStep: "arrow.left.arrow.right"
        }
    }

    static func supports(_ space: PanelWorkspace) -> Bool {
        space == .develop || space == .masking || space == .crop
    }
}

/// Deliberately ephemeral. Link changes discard both target and step size.
struct FocusDial: Equatable {
    private(set) var parameter: String?
    private(set) var alternate = false

    func step(in map: Keymap) -> Double? {
        guard let parameter else { return nil }
        let key = ParameterKey(scope: .develop, id: parameter)
        guard let pair = map.steps(for: key), let spec = ParameterCatalog.descriptor(for: key) else { return nil }
        let amount = alternate != map.input.swapNormalAndCoarse ? pair.coarse : pair.normal
        guard amount.isFinite, amount > 0 else { return nil }
        return min(amount, spec.maximumDelta)
    }

    /// Capture the parameter with each tick. A later navigation event cannot
    /// redirect a delta already handed to the coordinator.
    mutating func handle(_ key: FocusKey, controls: [String], map: Keymap) -> (String, Double)? {
        guard !controls.isEmpty else { return nil }
        let index = parameter.flatMap { controls.firstIndex(of: $0) }
        switch key {
        case .previous:
            parameter = controls[((index ?? 0) + controls.count - 1) % controls.count]
        case .next:
            parameter = controls[((index ?? -1) + 1) % controls.count]
        case .toggleStep:
            if index != nil { alternate.toggle() }
        case .decrease, .increase:
            guard index != nil, let parameter, let step = step(in: map) else { return nil }
            return (parameter, key == .decrease ? -step : step)
        }
        return nil
    }
}

struct FocusDialBar: View {
    let dial: FocusDial
    let map: Keymap
    let value: Double?
    let act: (FocusKey) -> Void

    var body: some View {
        if let id = dial.parameter, let step = dial.step(in: map) {
            let label = PanelWorkspace.label(id)
            let amount = PrecisionDraft.format(step, locale: .current)
            VStack(spacing: 8) {
                HStack {
                    Label(label, systemImage: "dial.medium").font(.headline)
                        .foregroundStyle(Color.accentColor).lineLimit(1).help(label)
                    Spacer()
                    Text(value.map { PrecisionDraft.format($0, locale: .current) } ?? "—")
                        .monospacedDigit().fontWeight(.medium)
                }
                HStack(spacing: 6) {
                    button(.previous)
                    button(.next)
                    Spacer(minLength: 0)
                    Button { act(.toggleStep) } label: {
                        Label(amount, systemImage: "arrow.left.arrow.right")
                            .monospacedDigit().frame(minWidth: 56)
                    }
                    .help("Switch step size")
                    .accessibilityLabel("Switch step size, currently \(amount)")
                    Spacer(minLength: 0)
                    button(.decrease)
                    button(.increase)
                }
            }
            .padding(10)
            .background(Color.accentColor.opacity(0.10), in: RoundedRectangle(cornerRadius: 10))
        }
    }

    private func button(_ key: FocusKey) -> some View {
        Button { act(key) } label: {
            Image(systemName: key.icon).frame(width: 14, height: 16)
        }.help(key.title).accessibilityLabel(key.title)
    }
}

/// Standalone practice values. No store, socket or catalog access.
@MainActor @Observable
final class FocusPractice {
    private(set) var dial = FocusDial()
    private(set) var values = [0.25, -8, 12, 26]
    var index: Int? { dial.parameter.flatMap { BasicCoordinator.controls.firstIndex(of: $0) } }

    init(map: Keymap) {
        turn(.next, map: map)
    }

    func turn(_ key: FocusKey, map: Keymap) {
        if let (_, delta) = dial.handle(key, controls: BasicCoordinator.controls, map: map), let index {
            let limit = index == 0 ? 5.0 : 100.0
            values[index] = min(limit, max(-limit, values[index] + delta))
        }
    }
}

struct FocusDialPractice: View {
    let map: Keymap
    @State private var local: FocusPractice
    private let external: FocusPractice?
    private var example: FocusPractice { external ?? local }

    init(map: Keymap, example: FocusPractice? = nil) {
        self.map = map
        external = example
        _local = State(initialValue: example ?? FocusPractice(map: map))
    }

    var body: some View {
        let index = example.index
        let values = example.values
        VStack(alignment: .leading, spacing: 14) {
            Text("Practice").font(.headline)
            FocusDialBar(dial: example.dial, map: map, value: index.map { values[$0] }) { key in
                example.turn(key, map: map)
            }
            ForEach(BasicCoordinator.controls.indices, id: \.self) { i in
                HStack {
                    Text(PanelWorkspace.label(BasicCoordinator.controls[i]))
                    Spacer()
                    Text(PrecisionDraft.format(values[i], locale: .current)).monospacedDigit()
                }
                .foregroundStyle(index == i ? Color.accentColor : Color.primary)
                .fontWeight(index == i ? .semibold : .regular)
            }
            Divider()
            Text("Click the arrows to select a sample slider. Use − or + to adjust it, or click the step size to change it. Practice leaves your photos untouched.")
                .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }.padding(18).frame(width: 380)
        .background(.background, in: RoundedRectangle(cornerRadius: 12))
    }
}
