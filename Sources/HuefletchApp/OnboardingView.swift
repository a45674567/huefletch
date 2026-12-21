import AppKit
import SwiftUI
import HuefletchCore

/// Live setup checks for the first run and the menu bar guide.
enum Onboarding {
    static let windowID = "onboarding"
    static let completedKey = "huefletch.onboarding.completed"

    /// The guide's window is on screen: no "Stay in touch" sheet meanwhile.
    @MainActor
    static var isOpen = false

    /// Shown automatically once, until the user finishes or skips it.
    @MainActor
    static var shouldShowAtLaunch: Bool {
        !UserDefaults.standard.bool(forKey: completedKey)
    }

    @MainActor
    static func markCompleted() {
        UserDefaults.standard.set(true, forKey: completedKey)
    }
}

struct OnboardingView: View {
    let store: CommandStore
    @State private var installer = PluginInstaller.shared

    @State private var accessibilityGranted = AccessibilityPermission.isGranted
    @State private var initialAdjustments = 0
    @Environment(\.dismissWindow) private var dismissWindow
    @Environment(\.isSnapshotRendering) private var isSnapshotRendering

    private var verified: Bool {
        store.shortcutsAreEnabled && store.isConnected && store.acceptedAdjustments > initialAdjustments
    }

    private var progress: Int {
        [installer.isReady, store.isConnected, accessibilityGranted, verified].filter { $0 }.count
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 14) {
                Image(systemName: "keyboard")
                    .font(.largeTitle).foregroundStyle(Color.accentColor).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 4) {
                    Text("Set up Huefletch").font(.title.bold()).accessibilityAddTraits(.isHeader)
                    Text("Use shortcuts and scrolling in Lightroom Classic.")
                        .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                Spacer()
                VStack(alignment: .trailing, spacing: 6) {
                    Text("\(progress) of 4").monospacedDigit().font(.callout)
                    ProgressView(value: Double(progress), total: 4)
                        .progressViewStyle(.linear).frame(width: 88)
                }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("\(progress) of 4 steps complete")
            }.padding(20)
            Divider()
            if isSnapshotRendering {
                steps.frame(width: 620)
            } else {
                ScrollView { steps }
            }
            Divider()
            HStack {
                Text("Reopen Setup Guide from the menu bar.").foregroundStyle(.secondary)
                Spacer()
                Button(progress == 4 ? "Done" : "Finish Later") { finish() }
                    .keyboardShortcut(.defaultAction)
            }.padding(16)
        }
        .frame(minWidth: 480, minHeight: 360)
        .background(Color(nsColor: .windowBackgroundColor))
        .onAppear {
            guard !isSnapshotRendering else { return }
            Onboarding.isOpen = true
            initialAdjustments = store.acceptedAdjustments
            installer.refresh()
        }
        .onDisappear { if !isSnapshotRendering { Onboarding.isOpen = false } }
        .task {
            guard !isSnapshotRendering else { return }
            while !Task.isCancelled {
                accessibilityGranted = AccessibilityPermission.isGranted
                installer.refreshLightroomState()
                try? await Task.sleep(for: .seconds(1))
            }
        }
    }

    private var steps: some View {
        VStack(alignment: .leading, spacing: 0) {
            step(1, "Install the plug-in", installer.isReady, pluginDetail) { pluginActions }
            if case .failed(let message) = installer.phase {
                Label(message, systemImage: "exclamationmark.triangle").textSelection(.enabled)
            } else if case .working(let message) = installer.phase {
                HStack { ProgressView().controlSize(.small); Text(message) }
            }
            Divider().padding(.leading, 46)
            step(2, "Connect Lightroom Classic", store.isConnected, lightroomDetail) { lightroomActions }
            Divider().padding(.leading, 46)
            step(3, "Allow keyboard control", accessibilityGranted,
                 accessibilityGranted ? "Huefletch can use shortcuts while Lightroom is in front." :
                 "Huefletch needs Accessibility permission to use keyboard and scroll shortcuts in Lightroom.") {
                Button("Open Settings…") { AccessibilityPermission.request() }
            }
            Divider().padding(.leading, 46)
            step(4, "Try an adjustment", verified, tryDetail) {
                if !store.shortcutsAreEnabled {
                    Button(store.isWaitingForPermission ? "Cancel Request" : "Turn On Shortcuts") {
                        store.toggleShortcuts()
                    }
                    .disabled(!accessibilityGranted && !store.isWaitingForPermission)
                }
            }
        }
        .padding(.vertical, 2)
        .background(Color(nsColor: .controlBackgroundColor), in: RoundedRectangle(cornerRadius: 12))
        .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Color(nsColor: .separatorColor)))
        .padding(20)
    }

    private func step<Actions: View>(_ number: Int, _ title: String, _ done: Bool, _ detail: String,
                                    @ViewBuilder actions: () -> Actions) -> some View {
        Group {
            HStack(alignment: .center, spacing: 12) {
                Image(systemName: done ? "checkmark.circle.fill" : "\(number).circle")
                    .font(.title2).foregroundStyle(done ? Color.accentColor : Color.secondary)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 4) {
                    Text(title).font(.headline)
                    Text(detail).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel("Step \(number). \(title). \(done ? "Complete." : "Incomplete.") \(detail)")
                Spacer(minLength: 0)
                if !done { actions().fixedSize() }
            }.padding(14).frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private var pluginDetail: String {
        if let problem = installer.bundleProblem { return problem }
        switch installer.status {
        case .notInstalled?:
            return installer.isLightroomRunning
                ? "Lightroom is open: Huefletch will ask it to quit, install the plug-in, and open it again."
                : "Add Huefletch to Lightroom’s Modules folder."
        case .outdated(let installed, let bundled)?:
            return "Installed: \(installed?.description ?? "unknown") — this app brings \(bundled)."
        case .modified(let version)?:
            return "Version \(version) is installed but its files differ from this app's copy."
        case .upToDate(let version)?:
            return "Plug-in \(version) is installed."
        case .newerInstalled(let installed, _)?:
            return "A newer plug-in (\(installed)) is installed; update the app when you can."
        case nil:
            return "Checking…"
        }
    }

    @ViewBuilder
    private var pluginActions: some View {
        if installer.bundleProblem == nil, installer.status?.needsAction == true {
            if installer.isLightroomRunning {
                Button("Quit Lightroom & install") { Task { await installer.quitLightroomAndInstall() } }
                    .buttonStyle(.borderedProminent)
                    .disabled(installer.isWorking)
            } else {
                Button(installer.status == .notInstalled ? "Install plug-in" : "Update plug-in") { installer.install() }
                    .buttonStyle(.borderedProminent)
                    .disabled(installer.isWorking)
            }
        }
    }

    private var lightroomDetail: String {
        if store.isConnected { return "Connected on this Mac." }
        if !installer.isReady { return "Install the plug-in first." }
        if installer.isLightroomRunning {
            return "Lightroom loads plug-ins when it starts. If it was already open, restart it once."
        }
        return "The plug-in connects when Lightroom Classic opens."
    }

    @ViewBuilder
    private var lightroomActions: some View {
        if !store.isConnected, installer.isReady {
            if installer.isLightroomRunning {
                Button("Restart Lightroom") { Task { await installer.restartLightroom() } }
                    .buttonStyle(.bordered)
                    .disabled(installer.isWorking)
            } else {
                Button("Open Lightroom Classic") { Task { await installer.openLightroom() } }
                    .buttonStyle(.bordered)
                    .disabled(installer.isBusy)
            }
        }
    }


    private var tryDetail: String {
        if verified { return "Lightroom confirmed the adjustment. Change shortcuts in Develop or Library." }
        if store.shortcutsAreEnabled {
            return "In Develop, hold Q and scroll to change Exposure. Hold Shift for larger steps."
        }
        return "Turn on shortcuts, then select a test photo in Develop. A quick tap still reaches Lightroom."
    }

    private func finish() {
        Onboarding.markCompleted()
        dismissWindow(id: Onboarding.windowID)
    }
}
