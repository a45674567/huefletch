import SwiftUI
import AppKit
import UniformTypeIdentifiers
import HuefletchCore

final class DiagnosticsWindow: NSWindow {
    override func close() {
        // Detach the hosting view so closing this window ends health checks.
        contentView = nil
        super.close()
    }
}

/// Only this view receives test events, and only as the key window's first
/// responder. No global or local event monitor is installed for this test.
private struct InputPad: NSViewRepresentable {
    @Binding var totals: InputTotals
    @Binding var focused: Bool

    final class Pad: NSView {
        var owner: InputPad?
        override var acceptsFirstResponder: Bool { true }

        override func becomeFirstResponder() -> Bool {
            owner?.focused = true
            return true
        }

        override func resignFirstResponder() -> Bool {
            owner?.focused = false
            return true
        }

        override func mouseDown(with event: NSEvent) {
            if window?.makeFirstResponder(self) == true { owner?.totals.clicks += 1 }
        }

        override func keyDown(with event: NSEvent) {
            if event.keyCode == 53 { window?.makeFirstResponder(nil); return }
            if event.keyCode == 48 { window?.selectNextKeyView(self); return }
            if event.isARepeat { owner?.totals.repeats += 1 }
            else { owner?.totals.presses += 1 }
        }

        override func keyUp(with event: NSEvent) {
            if event.keyCode != 53 && event.keyCode != 48 { owner?.totals.releases += 1 }
        }

        override func scrollWheel(with event: NSEvent) {
            guard window?.isKeyWindow == true, window?.firstResponder === self,
                  event.momentumPhase.isEmpty,
                  event.scrollingDeltaX != 0 || event.scrollingDeltaY != 0 else { return }
            owner?.totals.scrollEvents += 1
        }
    }

    func makeNSView(context: Context) -> Pad {
        let view = Pad()
        view.owner = self
        view.setAccessibilityElement(true)
        view.setAccessibilityRole(.group)
        view.setAccessibilityLabel("Input test. Click here to count key presses and scrolling. Escape stops the test.")
        return view
    }
    func updateNSView(_ view: Pad, context: Context) { view.owner = self }
    static func dismantleNSView(_ view: Pad, coordinator: ()) { view.owner = nil }
}

struct DiagnosticsView: View {
    enum Page: String, CaseIterable { case health = "Overview", input = "Input Test", report = "Report" }
    let store: CommandStore
    let close: () -> Void
    @Environment(\.isSnapshotRendering) private var preview
    @Environment(\.controlActiveState) private var activeState
    @State private var totals = InputTotals()
    @State private var focused = false
    @State private var page: Page
    @State private var report: HealthReport
    @State private var note = ""

    init(store: CommandStore, page: Page = .health, close: @escaping () -> Void) {
        self.store = store
        self.close = close
        _page = State(initialValue: page)
        _report = State(initialValue: HealthReport(store: store, totals: InputTotals()))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Label("Diagnostics", systemImage: "stethoscope").font(.title2.bold())
                Spacer()
                Text("Huefletch \(SupportLinks.appVersion)").foregroundStyle(.secondary)
            }
            Picker("Diagnostics", selection: $page) {
                ForEach(Page.allCases, id: \.self) { item in Text(item.rawValue).tag(item) }
            }.labelsHidden().pickerStyle(.segmented)
            if store.safeMode { safeBanner }
            switch page {
            case .health: overview
            case .input: input
            case .report: exportPreview
            }
            Spacer(minLength: 0)
            Divider()
            HStack {
                Button("Reset Statistics") {
                    store.health.reset()
                    totals = InputTotals()
                    note = ""
                    refresh()
                }
                Button("Export Report…") { export() }
                Text(note).font(.callout).foregroundStyle(.secondary).lineLimit(2)
                Spacer()
                Button("Done", action: close)
            }
        }
        .padding(22).frame(width: 696, height: 620, alignment: .top)
        .background(Color(nsColor: .windowBackgroundColor))
        .onChange(of: page) { _, _ in
            focused = false
            note = ""
            refresh()
        }
        .task {
            guard !preview else { return }
            PluginInstaller.shared.refresh()
            var nextCheck: TimeInterval = 0
            while !Task.isCancelled {
                let now = ProcessInfo.processInfo.systemUptime
                if store.isConnected && page == .health && now >= nextCheck {
                    store.sendConnectionCheck()
                    nextCheck = now + 10
                }
                if !store.isConnected { nextCheck = 0 }
                // Keep the report frozen while the user inspects its exact contents.
                if page != .report { refresh() }
                do { try await Task.sleep(for: .seconds(1)) } catch { return }
            }
        }
    }

    private func refresh() { report = HealthReport(store: store, totals: totals) }

    private var safeBanner: some View {
        HStack(spacing: 12) {
            Image(systemName: "shield").font(.title2)
            VStack(alignment: .leading, spacing: 3) {
                Text("Safe Mode").font(.headline)
                Text("The bridge, shortcuts, live MIDI and automatic plug-in updates are off.")
                    .font(.callout).fixedSize(horizontal: false, vertical: true)
            }
            Spacer()
            Button("Resume Normally") { store.resumeFromSafeMode(); refresh() }
        }
        .padding(12).background(Color.orange.opacity(0.12), in: RoundedRectangle(cornerRadius: 10))
    }

    private var overview: some View {
        let stats = report.bridge
        return VStack(alignment: .leading, spacing: 13) {
            HStack {
                Label(store.isConnected ? "Bridge connected" : "Bridge offline",
                      systemImage: store.isConnected ? "checkmark.circle.fill" : "circle.dashed")
                    .font(.headline)
                Spacer()
                Button("Reconnect") { store.reconnect(); refresh() }.disabled(store.safeMode)
                Button("Check Now") {
                    PluginInstaller.shared.refresh()
                    store.sendConnectionCheck()
                    refresh()
                }.disabled(store.safeMode || stats.probe == .waiting)
            }
            VStack(spacing: 0) {
                line("Lightroom Classic", report.lightroomRunning ? "Running" : "Not running")
                Divider()
                line("Installed plug-in", report.installedPlugin.rawValue)
                Divider()
                line("Loaded plug-in", [stats.loadedVersion, stats.probe.rawValue].compactMap { $0 }.joined(separator: " · "))
                Divider()
                line("Input", "Shortcuts \(report.shortcuts.rawValue)   ·   MIDI \(report.midi.rawValue)")
            }
            .padding(.horizontal, 12).background(.background, in: RoundedRectangle(cornerRadius: 10))
            HStack(spacing: 10) {
                metric("Ping", ms(stats.pingMS))
                metric("Median edit", ms(stats.medianMS))
                metric("95th percentile", ms(stats.p95MS))
                metric("Edit samples", "\(stats.editSamples)")
            }
            Text("Bridge send to reply for up to 256 recent slider edits. Pings are read-only.")
                .font(.callout).foregroundStyle(.secondary)
            HStack {
                Text(advice).font(.callout).fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 6)
                if !report.accessibility { Button("Accessibility…") { AccessibilityPermission.openSettings() } }
            }.frame(minHeight: 36)
        }
    }

    private var advice: String {
        if store.safeMode { return "An interrupted session or a manual request can start Safe Mode. Saved settings are preserved." }
        if !report.lightroomRunning { return "Open Lightroom Classic to check the active plug-in." }
        if report.bridge.probe == .different || report.bridge.probe == .unknown {
            return "Reinstall the bundled plug-in in General with Classic closed, then restart Classic."
        }
        if !store.isConnected || [.timeout, .refused].contains(report.bridge.probe) {
            return "Check that Huefletch is enabled in Plug-in Manager. Reconnect after the plug-in loads."
        }
        if !report.accessibility { return "Enable Huefletch under Privacy & Security → Accessibility to use global shortcuts." }
        return "Protocol \(report.bridgeProtocol)   ·   \(report.bridge.rejected) rejected   ·   \(report.bridge.interruptions) disconnects   ·   \(report.bridge.checkTimeouts) ping timeouts"
    }

    private var input: some View {
        let listening = focused && activeState != .inactive
        return VStack(alignment: .leading, spacing: 14) {
            HStack {
                Label("Accessibility", systemImage: "accessibility")
                Text(report.accessibility ? "Allowed" : "Not granted").foregroundStyle(.secondary)
                Spacer()
                Button("Open Settings…") { AccessibilityPermission.openSettings() }
            }
            VStack(spacing: 8) {
                Image(systemName: "keyboard").font(.largeTitle)
                Text(listening ? "Press a key or scroll here" : "Click here to test input").font(.headline)
                Text("Escape stops the test. Only event counts are kept.").foregroundStyle(.secondary).font(.callout)
            }
            .frame(maxWidth: .infinity, minHeight: 132)
            .background(Color.accentColor.opacity(listening ? 0.14 : 0.06), in: RoundedRectangle(cornerRadius: 12))
            .overlay(RoundedRectangle(cornerRadius: 12).stroke(listening ? Color.accentColor : Color.secondary.opacity(0.35)))
            .overlay(InputPad(totals: $totals, focused: $focused))
            HStack(spacing: 8) {
                metric("Presses", "\(totals.presses)")
                metric("Releases", "\(totals.releases)")
                metric("Repeats", "\(totals.repeats)")
                metric("Scroll events", "\(totals.scrollEvents)")
                metric("Clicks", "\(totals.clicks)")
            }
            Text("This local test works without Lightroom. Check global shortcuts separately in Classic.")
                .font(.callout).foregroundStyle(.secondary)
            HStack {
                Label("MIDI · \(report.midi.rawValue)", systemImage: "pianokeys")
                Spacer()
                if store.midi.live {
                    Button("Stop MIDI Input") { store.midi.stopLive(); refresh() }
                } else {
                    Button("Test MIDI in Practice…") { FloatingPanels.shared.showMIDI(store) }
                }
            }
        }
    }

    private var exportPreview: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("This snapshot contains versions, health status and event counts. It excludes logs, paths, photo data, device names and key contents. Nothing is uploaded.")
                .font(.callout).fixedSize(horizontal: false, vertical: true)
            ScrollView {
                if let data = try? report.encoded() {
                    Text(String(decoding: data, as: UTF8.self)).font(.system(.callout, design: .monospaced))
                        .textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
                        .padding(12)
                }
            }.background(.background, in: RoundedRectangle(cornerRadius: 9))
            Button("Refresh Snapshot") { refresh() }
        }
    }

    private func line(_ title: String, _ value: String) -> some View {
        HStack { Text(title); Spacer(); Text(value).foregroundStyle(.secondary) }.frame(height: 36)
    }

    private func metric(_ title: String, _ text: String) -> some View {
        VStack(spacing: 5) {
            Text(text).font(.title3.monospacedDigit().weight(.semibold))
            Text(title).font(.callout).foregroundStyle(.secondary)
        }.frame(maxWidth: .infinity, minHeight: 66)
            .background(.background, in: RoundedRectangle(cornerRadius: 10))
    }

    private func ms(_ value: Int?) -> String { value.map { "\($0) ms" } ?? "—" }

    private func export() {
        if page != .report { refresh() }
        let snapshot = report
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.json]
        panel.nameFieldStringValue = "Huefletch-Diagnostics.json"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do {
            try snapshot.encoded().write(to: url, options: .atomic)
            note = "Saved locally."
        } catch { note = "Could not save the report." }
    }
}
