#!/usr/bin/python3
"""Connected Lightroom editor in its own GTK 3 / WebKitGTK 4.1 process."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
import weakref
from pathlib import Path
import gi
gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import Gtk, GLib, WebKit2
from core import Bridge, read_json, read_profile, save_profile

ROOT = Path(__file__).resolve().parent
CONFIG = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home()/".config")/"huefletch"


def deliver(owner, response):
    # Only the GTK thread dereferences the window. In particular, a worker
    # must never hold the last reference to a WebView while it shuts down.
    studio = owner()
    if studio is not None and not studio.closed:
        studio.reply(response)
    return GLib.SOURCE_REMOVE


def run_request(owner, bridge, msg, path):
    try:
        op = msg.get("native")
        if op == "install":
            bridge.pair(path)
            result = {"message": "Token loaded for this session. Check capabilities to test the connection."}
        elif op in ("load", "import"):
            result = {} if op == "load" and not path.exists() else {"profile": read_profile(path)}
        elif op in ("save", "export"):
            save_profile(path, msg.get("profile"))
            result = {"message": "Saved."}
        else:
            result = bridge.request(msg)
    except Exception as exc:
        result = {"error": str(exc)}
    GLib.idle_add(deliver, owner, result)


class Studio:
    def __init__(self, application):
        self.bridge = Bridge(json.loads((ROOT/"actions.json").read_text()))
        self.worker = ThreadPoolExecutor(max_workers=1)
        self.busy = self.closed = False
        self.window = Gtk.ApplicationWindow(application=application, title="Lightroom • Huefletch Studio")
        self.window.set_titlebar(Gtk.HeaderBar(title="Lightroom", show_close_button=True))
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
        if self.closed:
            return
        self.closed = True
        self.bridge.interrupt()
        self.worker.submit(self.bridge.close)
        self.worker.shutdown(wait=False)

    def choose(self, title, filename=None):
        mode = Gtk.FileChooserAction.SAVE if filename else Gtk.FileChooserAction.OPEN
        dialog = Gtk.FileChooserNative.new(title, self.window, mode, None, None)
        if filename:
            dialog.set_current_name(filename)
            dialog.set_do_overwrite_confirmation(not filename.endswith(".xmp"))
        try:
            if dialog.run() != Gtk.ResponseType.ACCEPT or self.closed or not dialog.get_filename():
                raise ValueError("Cancelled.")
            return Path(dialog.get_filename())
        finally:
            dialog.destroy()

    def choose_color(self):
        dialog = Gtk.ColorChooserDialog(title="Choose a mixer color", transient_for=self.window)
        try:
            if dialog.run() != Gtk.ResponseType.OK or self.closed:
                raise ValueError("Cancelled.")
            color = dialog.get_rgba()
            return {"rgb": [color.red, color.green, color.blue]}
        finally:
            dialog.destroy()

    def reply(self, result):
        self.busy = False
        if not self.closed:
            try:
                js = "window.hueReply(" + json.dumps(result, allow_nan=False) + ")"
            except (TypeError, ValueError, RecursionError):
                js = 'window.hueReply({"error":"Invalid response."})'
            self.web.evaluate_javascript(js, -1, None, None, None, None, None)
        return False

    def receive(self, manager, result):
        if self.busy or self.closed:
            return
        self.busy = True
        try:
            msg = read_json(result.get_js_value().to_json(0))
            if not isinstance(msg, dict):
                raise ValueError("Invalid operation.")
            path = CONFIG/"studio.json"
            if "native" in msg:
                op = msg["native"]
                if op == "pick":
                    self.reply(self.choose_color())
                    return
                if op == "install":
                    path = self.choose("Choose the Lightroom host’s bridge-token file")
                elif op == "import":
                    path = self.choose("Import a Studio profile")
                elif op == "export":
                    path = self.choose("Export a Studio profile", "Huefletch.json")
                elif op not in ("save", "load"):
                    raise ValueError("Unknown operation.")
            if not self.closed:
                self.worker.submit(run_request, weakref.ref(self), self.bridge, msg, path)
        except Exception as exc:
            self.reply({"error": str(exc)})


class LiveApplication(Gtk.Application):
    def __init__(self):
        super().__init__(application_id="io.github.a45674567.Huefletch.Live")
        self.studio = None

    def do_activate(self):
        if self.studio is None or self.studio.closed:
            self.studio = Studio(self)
        self.studio.window.present()


if __name__ == "__main__":
    GLib.set_application_name("Huefletch Studio")
    LiveApplication().run([])
