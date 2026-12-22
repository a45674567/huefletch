import SwiftUI
import HuefletchCore

struct ColorControls: View {
    let store: CommandStore
    let layout: PanelLayout
    let grading: Bool
    let readings: [String: BasicCoordinator.Reading]
    let matches: Bool

    private var model: BasicCoordinator { store.basic }
    private var ids: [String] { grading ? layout.grade.controls : layout.mixer.controls }
    private var current: Bool {
        let live = store.layouts.current
        return live.id == layout.id && live.parameters == layout.parameters
    }

    var body: some View {
        VStack(spacing: 8) {
            if grading {
                Picker("Tonal range", selection: Binding(get: { layout.grade }, set: { range in
                    guard current, model.canChooseColor else { return }
                    store.layouts.chooseColor(in: layout.id, range: range)
                })) {
                    ForEach(GradeRange.allCases, id: \.self) { item in
                        Text(item.rawValue).tag(item)
                    }
                }
                .controlSize(.small).pickerStyle(.segmented).labelsHidden()
                .disabled(!model.canChooseColor)
                HStack(spacing: 16) {
                    wheel
                    axes
                }
            } else {
                HStack(spacing: 0) {
                    ForEach(MixerChannel.allCases, id: \.self) { channel in
                        swatch(channel).frame(maxWidth: .infinity)
                    }
                }.disabled(!model.canChooseColor)
                axes
            }
        }
        .id(ids[0])
    }

    private func swatch(_ item: MixerChannel) -> some View {
        let selected = item == layout.mixer
        let tint = Color(hue: item.degrees / 360, saturation: 0.87, brightness: 0.96)
        return Button {
            guard current, model.canChooseColor, !selected else { return }
            store.layouts.chooseColor(in: layout.id, channel: item)
        } label: {
            ZStack {
                Circle().fill(tint).frame(width: 20, height: 20)
                Circle().stroke(.black.opacity(0.2), lineWidth: 1).frame(width: 20, height: 20)
                if selected {
                    Circle().stroke(.primary, lineWidth: 1.5).frame(width: 26, height: 26)
                    Image(systemName: "checkmark").font(.caption.bold())
                        .foregroundStyle(item == .blue || item == .purple ? Color.white : Color.black)
                }
            }.frame(width: 30, height: 30).contentShape(Rectangle())
        }.buttonStyle(.plain)
            .help(item.rawValue).accessibilityLabel(item.rawValue)
            .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private var axes: some View {
        VStack(spacing: grading ? 4 : 2) {
            ForEach(0..<3, id: \.self) { i in
                axis(i)
            }
        }
    }

    private func value(_ id: String) -> Double {
        model.targets[id] ?? readings[id]?.value ?? 0
    }

    private func axis(_ index: Int) -> some View {
        let id = ids[index]
        let label = ["Hue", "Saturation", "Luminance"][index]
        let full = (grading ? layout.grade.rawValue : layout.mixer.rawValue) + " " + label
        let reading = matches ? readings[id] : nil
        let text = reading == nil ? "—" : String(format: grading && index == 0 ? "%.0f°" : "%+.0f", value(id))
        let map = store.keymap.keymap
        let slider = BasicSlider(label: full, reading: reading, value: value(id), input: map.input,
                                 change: { if current { model.set(id, $0.rounded()) } },
                                 scroll: { count, shift in
            let key = ParameterKey(scope: .develop, id: id)
            guard current, let steps = map.steps(for: key),
                  let cap = ParameterCatalog.descriptor(for: key)?.maximumDelta else { return }
            let step = shift != map.input.swapNormalAndCoarse ? steps.coarse : steps.normal
            model.step(id, by: min(cap, max(-cap, Double(count) * step)))
        }).frame(height: 18)
        return VStack(spacing: 0) {
            HStack(spacing: 6) {
                Text(label).frame(width: 66, alignment: .leading)
                if !grading { slider } else { Spacer(minLength: 0) }
                PrecisionButton(store: store, id: id, text: text, enabled: reading != nil)
                    .frame(width: 38, alignment: .trailing)
                Button { if current { model.reset(id) } } label: {
                    Image(systemName: "arrow.counterclockwise").frame(width: 22, height: 22)
                }.buttonStyle(.plain).disabled(reading == nil).accessibilityLabel("Reset \(full)")
                    .help("Reset \(full)")
            }.font(.callout)
            if grading { slider }
        }
    }

    private var wheel: some View {
        let hue = ids[0], sat = ids[1]
        let enabled = matches && readings[hue] != nil && readings[sat] != nil
        let point = GradePoint(hue: value(hue), saturation: value(sat))
        let size: CGFloat = 116
        let r = size / 2
        let spectrum = (0...12).map { Color(hue: Double(12 - $0) / 12, saturation: 1, brightness: 1) }
        return ZStack {
            Circle().fill(AngularGradient(colors: spectrum, center: .center))
            Circle().fill(RadialGradient(colors: [.white, .white.opacity(0)],
                                         center: .center, startRadius: 0, endRadius: r))
            Circle().stroke(.black.opacity(0.18), lineWidth: 1)
            if enabled {
                Circle().stroke(.black, lineWidth: 4).frame(width: 10, height: 10)
                    .overlay(Circle().stroke(.white, lineWidth: 2))
                    .offset(x: point.x * r, y: point.y * r)
            }
        }
        .frame(width: size, height: size).contentShape(Circle())
        .opacity(enabled ? 1 : 0.4)
        .gesture(DragGesture(minimumDistance: 0, coordinateSpace: .local).onChanged { event in
            guard current, enabled,
                  let next = GradePoint.read(x: (event.location.x - r) / r,
                                             y: (event.location.y - r) / r, previousHue: value(hue)) else { return }
            model.moveWheel(layout.grade, to: next)
        })
        .allowsHitTesting(enabled)
        .help("Drag around the wheel for hue or toward the center for less saturation.")
        .accessibilityHidden(true) // The three labeled native sliders expose the same adjustments.
    }
}
