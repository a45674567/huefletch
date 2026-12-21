#!/usr/bin/python3
"""GTK application using a bundled offline Studio view. No browser server."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import gi
gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import Gtk, GLib, WebKit2
from core import Bridge, limited_read, preset, save_profile

ROOT = Path(__file__).resolve().parent
CONFIG = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home()/".config")/"huefletch"


class Studio:
    def __init__(self):
        self.bridge = Bridge(json.loads((ROOT/"actions.json").read_text()))
        self.worker = ThreadPoolExecutor(max_workers=1)
        self.busy = self.closed = False
        self.window = Gtk.Window(title="Huefletch Studio")
        self.window.set_default_size(575, 790)
        self.window.set_size_request(385, 370)
        self.window.connect("destroy", self.quit)
        manager = WebKit2.UserContentManager()
        manager.connect("script-message-received::huefletch", self.receive)
        manager.register_script_message_handler("huefletch")
        self.web = WebKit2.WebView.new_with_user_content_manager(manager)
        self.web.get_settings().set_enable_write_console_messages_to_stdout(False)
        self.web.connect("decide-policy", self.navigation)
        self.web.connect("context-menu", lambda *_: True)
        self.window.add(self.web)
        self.window.show_all()
        self.web.load_html((ROOT/"Studio.html").read_text(), None)

    def navigation(self, view, decision, kind):
        if kind == WebKit2.PolicyDecisionType.NAVIGATION_ACTION:
            if decision.get_navigation_action().get_request().get_uri() == "about:blank":
                return False
        elif kind == WebKit2.PolicyDecisionType.RESPONSE:
            return False
        decision.ignore()
        return True

    def quit(self, *_):
        self.closed = True
        self.worker.submit(self.bridge.close)
        self.worker.shutdown(wait=False)
        Gtk.main_quit()

    def choose(self, title, filename=None):
        mode = Gtk.FileChooserAction.SAVE if filename else Gtk.FileChooserAction.OPEN
        dialog = Gtk.FileChooserNative.new(title, self.window, mode, None, None)
        if filename:
            dialog.set_current_name(filename)
            dialog.set_do_overwrite_confirmation(not filename.endswith(".xmp"))
        try:
            if dialog.run() != Gtk.ResponseType.ACCEPT or not dialog.get_filename():
                raise ValueError("Cancelled.")
            return Path(dialog.get_filename())
        finally:
            dialog.destroy()

    def native(self, msg):
        op = msg["native"]
        path = CONFIG/"studio.json"
        if op == "install":
            self.bridge.pair(self.choose("Choose the Lightroom host’s bridge-token file"))
            return {"message": "Token loaded for this session. Check capabilities to test the connection."}
        if op == "pick":
            dialog = Gtk.ColorChooserDialog(title="Choose a mixer color", transient_for=self.window)
            try:
                if dialog.run() != Gtk.ResponseType.OK:
                    raise ValueError("Cancelled.")
                color = dialog.get_rgba()
                return {"rgb": [color.red, color.green, color.blue]}
            finally:
                dialog.destroy()
        if op == "xmp":
            data = preset(msg.get("title"), msg.get("values"))
            path = self.choose("Export a new Lightroom preset", "Huefletch.xmp")
            if path.suffix.lower() != ".xmp":
                path = Path(str(path) + ".xmp")
            # Do not overwrite a sidecar even when the filename is reused.
            with path.open("xb") as f:
                f.write(data)
            return {"message": "Preset saved. Import it in Lightroom Classic or Camera Raw."}
        if op in ("load", "import"):
            if op == "import":
                path = self.choose("Import a Studio profile")
            elif not path.exists():
                return {}
            return {"profile": json.loads(limited_read(path, 500000))}
        if op in ("save", "export"):
            if op == "export":
                path = self.choose("Export a Studio profile", "Huefletch.json")
            save_profile(path, msg.get("profile"))
            return {"message": "Saved."}
        raise ValueError("Unknown operation.")

    def reply(self, result):
        self.busy = False
        if not self.closed:
            js = "window.hueReply(" + json.dumps(result, allow_nan=False) + ")"
            self.web.evaluate_javascript(js, -1, None, None, None, None, None)
        return False

    def receive(self, manager, result):
        if self.busy or self.closed:
            return
        self.busy = True
        try:
            msg = json.loads(result.get_js_value().to_json(0))
            if not isinstance(msg, dict):
                raise ValueError("Invalid operation.")
            if "native" in msg:
                self.reply(self.native(msg))
                return
            def send():
                try:
                    response = self.bridge.request(msg)
                except Exception as exc:
                    response = {"error": str(exc)}
                GLib.idle_add(self.reply, response)
            self.worker.submit(send)
        except FileExistsError:
            self.reply({"error": "Choose a new file name to protect existing XMP files."})
        except Exception as exc:
            self.reply({"error": str(exc)})


if __name__ == "__main__":
    GLib.set_application_name("Huefletch Studio")
    app = Studio()
    Gtk.main()
