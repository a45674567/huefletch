import SwiftUI
import HuefletchCore

enum ToneRegion: Int, CaseIterable {
    case shadows, darks, lights, highlights
    var title: String {
        switch self {
        case .shadows: "Shadows"
        case .darks: "Darks"
        case .lights: "Lights"
        case .highlights: "Highlights"
        }
    }
    var parameter: String { "Parametric" + title }
    var x: Double { (Double(rawValue) + 0.5) / 4 }

    /// A schematic guide for the four host sliders. Keep adjacent nodes
    /// ordered even at opposing extremes. This is not an RGB lookup table.
    func height(_ value: Double) -> Double { x + max(-100, min(100, value)) * 0.00115 }

    func drag(from initial: Double, translation: Double, within reading: BasicCoordinator.Reading) -> Double? {
        guard initial.isFinite, translation.isFinite, reading.valid else { return nil }
        return max(reading.minimum, min(reading.maximum, (initial - translation).rounded()))
    }
}

struct CurvePanel: View {
    let store: CommandStore
    let layoutID: UUID
    let readings: [String: BasicCoordinator.Reading]
    let matches: Bool
    let sample: Bool
    private var model: BasicCoordinator { store.basic }
    private var current: Bool { matches && !sample && store.layouts.current.id == layoutID }
    private struct Drag {
        let region: ToneRegion
        let initial: Double
        let revision: UUID
    }
    @State private var drag: Drag?
    @State private var selected: ToneRegion = .darks

    private func value(_ region: ToneRegion) -> Double {
        model.targets[region.parameter] ?? readings[region.parameter]?.value ?? 0
    }

    var body: some View {
        VStack(spacing: 4) {
            graph.frame(height: 154)
            LinearGradient(colors: [.black, .white], startPoint: .leading, endPoint: .trailing)
                .frame(height: 5).clipShape(Capsule())
            HStack {
                Text("Parametric guide").foregroundStyle(.secondary)
                Spacer()
                Text("Drag a region up or down").foregroundStyle(.secondary)
            }.font(.caption).padding(.bottom, 4)
            ForEach(ToneRegion.allCases, id: \.self) { region in
                row(region)
            }
        }
        .onChange(of: model.revision) { _, _ in drag = nil }
    }

    private var graph: some View {
        GeometryReader { geo in
            let width = geo.size.width
            let height = geo.size.height
            let nodes = ToneRegion.allCases.map {
                CGPoint(x: $0.x * width, y: 8 + (1 - $0.height(value($0))) * (height - 16))
            }
            ZStack(alignment: .topLeading) {
                RoundedRectangle(cornerRadius: 7).fill(Color(nsColor: .textBackgroundColor))
                Rectangle().fill(Color.accentColor.opacity(0.08))
                    .frame(width: width / 4).offset(x: width * Double(selected.rawValue) / 4)
                Path { path in
                    for i in 1...3 {
                        let t = Double(i) / 4
                        path.move(to: CGPoint(x: width * t, y: 0))
                        path.addLine(to: CGPoint(x: width * t, y: height))
                        path.move(to: CGPoint(x: 0, y: 8 + (height - 16) * t))
                        path.addLine(to: CGPoint(x: width, y: 8 + (height - 16) * t))
                    }
                }.stroke(.secondary.opacity(0.24), lineWidth: 0.75)
                Path { path in
                    path.move(to: CGPoint(x: 0, y: height - 8))
                    path.addLine(to: CGPoint(x: width, y: 8))
                }.stroke(.secondary.opacity(0.65), style: StrokeStyle(lineWidth: 1, dash: [3, 4]))
                Path { path in
                    let points = [CGPoint(x: 0, y: height - 8)] + nodes + [CGPoint(x: width, y: 8)]
                    path.move(to: points[0])
                    for i in 1..<points.count {
                        let a = points[i-1], b = points[i]
                        let d = (b.x - a.x) / 3
                        let slopeA = min(d, (a.y - b.y) / 2, i > 1 ? (points[i-2].y - a.y) / 2 : d)
                        let slopeB = min(d, (a.y - b.y) / 2, i+1 < points.count ? (b.y - points[i+1].y) / 2 : d)
                        path.addCurve(to: b, control1: CGPoint(x: a.x + d, y: a.y - slopeA),
                                     control2: CGPoint(x: b.x - d, y: b.y + slopeB))
                    }
                }.stroke(Color.primary, lineWidth: 2)
                ForEach(ToneRegion.allCases, id: \.self) { region in
                    Circle().fill(region == selected ? Color.accentColor : Color(nsColor: .textBackgroundColor))
                        .overlay(Circle().stroke(Color.primary, lineWidth: 1.5))
                        .frame(width: 11, height: 11).position(nodes[region.rawValue])
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: 7))
            .overlay(RoundedRectangle(cornerRadius: 7).stroke(.secondary.opacity(0.3)))
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { event in
                guard current, model.ready, width > 0 else { return }
                if drag == nil {
                    let index = Int(min(3, max(0, event.startLocation.x / width * 4)))
                    guard let region = ToneRegion(rawValue: index), readings[region.parameter] != nil else { return }
                    selected = region
                    drag = Drag(region: region, initial: value(region), revision: model.revision)
                }
                guard let drag, drag.revision == model.revision, let reading = readings[drag.region.parameter],
                      let target = drag.region.drag(from: drag.initial, translation: event.translation.height, within: reading),
                      target != value(drag.region) else { return }
                model.set(drag.region.parameter, target)
            }.onEnded { _ in drag = nil })
            .opacity(readings.isEmpty ? 0.45 : 1)
            .accessibilityHidden(true) // Expose each axis with its native slider below.
        }
    }

    private func row(_ region: ToneRegion) -> some View {
        let key = ParameterKey(scope: .develop, id: region.parameter)
        let reading = matches ? readings[region.parameter] : nil
        let map = store.keymap.keymap
        let text = reading == nil ? "—" : String(format: "%+.0f", value(region))
        return HStack(spacing: 5) {
            Text(region.title).fontWeight(selected == region ? .semibold : .regular)
                .frame(width: 66, alignment: .leading)
            BasicSlider(label: "Curve \(region.title)", reading: reading, value: value(region), input: map.input,
                        change: { next in
                guard current else { return }
                selected = region
                model.set(region.parameter, next.rounded())
            }, scroll: { count, shift in
                guard current, let steps = map.steps(for: key), let cap = ParameterCatalog.descriptor(for: key)?.maximumDelta else { return }
                selected = region
                let step = shift != map.input.swapNormalAndCoarse ? steps.coarse : steps.normal
                model.step(region.parameter, by: min(cap, max(-cap, Double(count) * step)))
            }).frame(height: 20)
            PrecisionButton(store: store, id: region.parameter, text: text,
                            enabled: reading != nil && (sample || model.canRunTool))
                .frame(width: 38, alignment: .trailing)
            Button { if current { model.reset(region.parameter) } } label: {
                Image(systemName: "arrow.counterclockwise").frame(width: 22, height: 22)
            }.buttonStyle(.plain).disabled(reading == nil)
                .accessibilityLabel("Reset curve \(region.title)")
        }.font(.callout)
    }
}

struct ComparisonBar: View {
    let store: CommandStore
    let sample: Bool
    var body: some View {
        HStack(spacing: 5) {
            viewButton("Before", .viewDevelopBefore)
            viewButton("After", .viewDevelopLoupe)
            viewButton("Horizontal", .viewDevelopBeforeAfterHoriz, symbol: "rectangle.split.2x1")
            viewButton("Vertical", .viewDevelopBeforeAfterVert, symbol: "rectangle.split.1x2")
        }.disabled(!sample && !store.basic.canRunTool)
    }

    private func viewButton(_ title: String, _ command: LightroomCommandName, symbol: String? = nil) -> some View {
        let description = symbol == nil ? "Show \(title) in Lightroom" : "\(title) Before and After in Lightroom"
        return Button { if !sample { store.basic.compare(command) } } label: {
            if let symbol { Image(systemName: symbol).frame(width: 22) }
            else { Text(title).frame(maxWidth: .infinity) }
        }.help(description).accessibilityLabel(description)
    }
}
