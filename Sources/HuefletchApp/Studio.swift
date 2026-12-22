import AppKit
import Foundation
import UniformTypeIdentifiers
import WebKit
import HuefletchCore

/// Both Mac builds use the same bundled Studio UI. In the full companion all
/// requests use its existing authenticated client and serialized command queue.
@MainActor
final class Studio: NSObject, WKScriptMessageHandler, WKNavigationDelegate {
    private weak var store: CommandStore?
    private var panel: NSPanel?
    private var view: WKWebView?
    private var pending: Int?
    private var timeout: Task<Void, Never>?
    private var sampler: NSColorSampler?
    private var initialLoad = true
    private var profile: URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appending(path: "Library/Application Support/Huefletch/mac-studio.json")
    }

    func open(_ owner: CommandStore) {
        store = owner
        if panel == nil {
            guard let url = Bundle.main.url(forResource: "Studio", withExtension: "html"),
                  let html = try? String(contentsOf: url, encoding: .utf8) else {
                let alert = NSAlert()
                alert.messageText = "Build Huefletch.app with Scripts/build-macos-app.sh to include Studio."
                alert.runModal()
                return
            }
            let frame = NSRect(x: 0, y: 0, width: 478, height: 705)
            let w = NSPanel(contentRect: frame, styleMask: [.titled,.closable,.resizable,.nonactivatingPanel],
                            backing: .buffered, defer: false)
            let config = WKWebViewConfiguration()
            config.userContentController.add(self, name: "huefletch")
            let web = WKWebView(frame: frame, configuration: config)
            web.navigationDelegate = self
            w.contentView = web
            w.title = "Huefletch Studio"
            w.contentMinSize = NSSize(width: 365, height: 430)
            w.isFloatingPanel = true
            w.hidesOnDeactivate = false
            w.isReleasedWhenClosed = false
            w.center()
            w.setFrameAutosaveName("StudioFrame")
            panel = w
            view = web
            web.loadHTMLString(html, baseURL: nil)
        }
        panel?.makeKeyAndOrderFront(nil)
    }

    func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction,
                 decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void) {
        decisionHandler(initialLoad ? .allow : .cancel)
        initialLoad = false
    }

    private func reply(_ body: [String: Any]) {
        timeout?.cancel()
        pending = nil
        guard JSONSerialization.isValidJSONObject(body), let data = try? JSONSerialization.data(withJSONObject: body) else { return }
        let wire = String(decoding: data, as: UTF8.self)
        view?.evaluateJavaScript("window.hueReply(\(wire))", completionHandler: nil)
    }

    /// Switching ownership is explicit. Do not abandon an in-flight edit,
    /// and discard unsent WebKit movement before it can replace the new link.
    func yieldToBasic() -> Bool {
        guard pending == nil, sampler == nil else { return false }
        view?.evaluateJavaScript("if (typeof release === 'function') release('Editing panel selected. Relink to use Studio.')",
                                 completionHandler: nil)
        return true
    }

    func receive(_ ack: LightroomAck) -> Bool {
        guard let id = pending, id == ack.id else { return false }
        reply(["accepted":ack.accepted,"message":ack.message ?? "No response"])
        return true
    }

    func presets(id: Int?, items: [PresetItem], truncated: Bool) {
        guard let expected = pending, expected == id else { return }
        reply(["items":items.map { ["id":$0.id, "group":$0.group, "name":$0.name] }, "truncated":truncated])
    }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.frameInfo.isMainFrame, pending == nil, sampler == nil, let request = message.body as? [String:Any] else { return }
        do {
            if let op = request["native"] as? String {
                try native(op, request)
                return
            }
            let command: LightroomRequest
            if request["kind"] as? String == "query", request["name"] as? String == "presets" {
                command = .query(.presets)
            } else if request["kind"] as? String == "command",
                      let raw = request["name"] as? String, let name = LightroomCommandName(rawValue: raw), name != .showStudio {
                command = try .command(name, request["argument"] as? String)
            } else {
                reply(["error":"Unsupported command"])
                return
            }
            guard let id = store?.send(command) else { reply(["error":"Connect Lightroom first."]); return }
            pending = id
            timeout = Task { [weak self] in
                try? await Task.sleep(for: .seconds(5))
                guard !Task.isCancelled, let self, self.pending == id else { return }
                self.reply(["error":"No reply. Check Lightroom before retrying."])
            }
        } catch { reply(["error":error.localizedDescription]) }
    }

    private func native(_ op: String, _ request: [String:Any]) throws {
        switch op {
        case "install":
            let installer = PluginInstaller.shared
            installer.refresh()
            guard !installer.isLightroomRunning else { reply(["error":"Quit Lightroom first."]); return }
            let prompt = NSAlert()
            prompt.messageText = "Install the bundled plugin? Existing Huefletch files will be backed up."
            prompt.addButton(withTitle: "Install")
            prompt.addButton(withTitle: "Cancel")
            guard prompt.runModal() == .alertFirstButtonReturn else { reply(["error":"Cancelled"]); return }
            installer.install()
            reply(["message":"Check General for installation status."])
        case "pick":
            let picker = NSColorSampler()
            sampler = picker
            picker.show { @Sendable [weak self] picked in
                Task { @MainActor in
                    self?.sampler = nil
                    guard let c = picked?.usingColorSpace(.sRGB) else { self?.reply(["error":"No sample"]); return }
                    self?.reply(["rgb":[c.redComponent, c.greenComponent, c.blueComponent]])
                }
            }
        case "load", "import":
            var url = profile
            if op == "import" {
                let picker = NSOpenPanel()
                picker.allowedContentTypes = [.json]
                guard picker.runModal() == .OK, let file = picker.url else { reply(["error":"Cancelled"]); return }
                url = file
            } else if !FileManager.default.fileExists(atPath: url.path) { reply([:]); return }
            let bytes = try Data(contentsOf: url, options: .mappedIfSafe)
            guard bytes.count <= 500_000 else { reply(["error":"Profile too large"]); return }
            reply(["profile":try JSONSerialization.jsonObject(with: bytes)])
        case "save", "export":
            guard let object = request["profile"] as? [String:Any], JSONSerialization.isValidJSONObject(object) else { reply(["error":"Invalid profile"]); return }
            let bytes = try JSONSerialization.data(withJSONObject: object)
            guard bytes.count <= 500_000 else { reply(["error":"Profile too large"]); return }
            var url = profile
            if op == "export" {
                let picker = NSSavePanel()
                picker.nameFieldStringValue = "Huefletch-Studio.json"
                guard picker.runModal() == .OK, let file = picker.url else { reply(["error":"Cancelled"]); return }
                url = file
            } else {
                try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            }
            try bytes.write(to: url, options: .atomic)
            reply(["message":"Saved"])
        default: reply(["error":"Unsupported operation"])
        }
    }
}
