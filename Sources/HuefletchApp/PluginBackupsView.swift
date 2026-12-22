import SwiftUI
import HuefletchCore

struct PluginBackupsView: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.isSnapshotRendering) private var preview
    @State private var installer = PluginInstaller.shared
    @State private var copies: [PluginBackup] = []
    @State private var loading = true
    @State private var pending: PluginBackup?
    @State private var problem: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Label("Plug-in Backups", systemImage: "clock.arrow.circlepath").font(.title2.bold())
            Text("Restore a verified Huefletch plug-in while Lightroom Classic is closed. Your current copy is saved first. Your keyboard profile stays the same.")
                .fixedSize(horizontal: false, vertical: true)
            Group {
                if loading && !preview {
                    ProgressView("Checking backups…")
                } else if copies.isEmpty {
                    ContentUnavailableView("No Verified Backups", systemImage: "archivebox",
                        description: Text(problem ?? "Previous versions appear here after an update or removal. You can inspect other copies in Finder."))
                } else {
                    List(copies) { copy in
                        HStack {
                            VStack(alignment: .leading, spacing: 3) {
                                Text("Huefletch \(copy.version.description)").font(.headline)
                                Text(copy.savedAt?.formatted(date: .abbreviated, time: .standard) ?? copy.id)
                                    .font(.callout).foregroundStyle(.secondary)
                            }
                            Spacer()
                            Button("Restore…") { pending = copy }
                                .buttonStyle(.bordered)
                                .disabled(installer.isWorking || installer.isLightroomRunning)
                        }.padding(.vertical, 4)
                    }.listStyle(.inset)
                }
            }
            .frame(maxWidth: .infinity, minHeight: 185, maxHeight: .infinity)
            .background(.background, in: RoundedRectangle(cornerRadius: 10))
            if installer.isLightroomRunning {
                Label("Quit Lightroom Classic before restoring.", systemImage: "info.circle")
                    .foregroundStyle(.secondary)
            }
            HStack {
                Button("Show in Finder") { installer.showBackups() }
                    .disabled(!installer.hasBackupFolder)
                Spacer()
                Button("Done") { dismiss() }.keyboardShortcut(.defaultAction)
            }
        }
        .padding(22).frame(width: 530, height: 405)
        .background(Color(nsColor: .windowBackgroundColor))
        .task {
            guard !preview else { return }
            installer.refreshLightroomState()
            do { copies = try await installer.verifiedBackups() }
            catch { problem = "The backup folder could not be read. Check its permissions in Finder." }
            loading = false
        }
        .confirmationDialog("Restore Huefletch \(pending?.version.description ?? "")?",
            isPresented: Binding(get: { pending != nil }, set: { if !$0 { pending = nil } }),
            titleVisibility: .visible, presenting: pending) { copy in
                Button("Restore Plug-in") {
                    installer.restore(copy)
                    dismiss()
                }
                Button("Cancel", role: .cancel) {}
            } message: { _ in
                Text("Automatic plug-in updates will be turned off. You can turn them on again in General.")
            }
    }
}
