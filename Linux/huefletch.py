#!/usr/bin/python3
"""GTK 4 preset editor and local WebKitGTK view for connected editing."""
from concurrent.futures import ThreadPoolExecutor
from gettext import gettext as _
import json
import os
from pathlib import Path
import sys
import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
gi.require_version("WebKit", "6.0")
from gi.repository import Adw, Gio, GLib, Gtk, WebKit
from core import Bridge, limited_read, save_profile
from editor import Editor

ROOT = Path(__file__).resolve().parent
CONFIG = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home()/".config")/"huefletch"
PROFILE = CONFIG/"studio.json"
GEOMETRY = CONFIG/"window.json"


def load_settings(path):
    try:
        value = json.loads(limited_read(path, 500000))
        return value if isinstance(value, dict) else {}
    except (OSError, ValueError):
        return {}


class Studio(Adw.Application):
    def __init__(self):
        super().__init__(application_id="io.github.a45674567.Huefletch")
        self.window = self.web = None
        self.busy = self.closed = False
        self.bridge = Bridge(json.loads((ROOT/"actions.json").read_text()))
        self.worker = ThreadPoolExecutor(max_workers=1)

    def do_activate(self):
        if self.window:
            self.window.present()
            return
        self.window = Adw.ApplicationWindow(application=self, title=_("Huefletch Studio"))
        size = load_settings(GEOMETRY)
        width, height = size.get("width"), size.get("height")
        if not (isinstance(width, int) and isinstance(height, int) and
                360 <= width <= 8192 and 360 <= height <= 8192):
            width, height = 620, 830
        self.window.set_default_size(width, height)
        self.window.set_size_request(360, 360)
        if size.get("maximized") is True:
            self.window.maximize()
        self.window.connect("close-request", self.close_window)
        self.overlay = Adw.ToastOverlay()
        self.window.set_content(self.overlay)
        toolbar = Adw.ToolbarView()
        self.overlay.set_child(toolbar)
        header = Adw.HeaderBar()
        toolbar.add_top_bar(header)
        self.stack = Adw.ViewStack()
        self.editor = Editor(self)
        self.preferences(load_settings(PROFILE))
        self.live = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        self.stack.add_titled_with_icon(self.editor.page, "preset", _("Presets"), "document-new-symbolic")
        self.stack.add_titled_with_icon(self.live, "live", _("Lightroom"), "network-workgroup-symbolic")
        self.stack.connect("notify::visible-child-name", self.switch_page)
        toolbar.set_content(self.stack)
        switcher = Adw.ViewSwitcher(stack=self.stack, policy=Adw.ViewSwitcherPolicy.WIDE)
        header.set_title_widget(switcher)
        menu = Gio.Menu()
        menu.append(_("Keyboard Shortcuts"), "win.keys")
        menu.append(_("About Huefletch Studio"), "win.about")
        header.pack_end(Gtk.MenuButton(icon_name="open-menu-symbolic", menu_model=menu,
                                       tooltip_text=_("Main Menu")))
        bar = Adw.ViewSwitcherBar(stack=self.stack)
        toolbar.add_bottom_bar(bar)
        narrow = Adw.Breakpoint.new(Adw.BreakpointCondition.parse("max-width: 480sp"))
        narrow.add_setter(header, "title-widget", Adw.WindowTitle(title=_("Huefletch Studio")))
        narrow.add_setter(bar, "reveal", True)
        self.window.add_breakpoint(narrow)
        self.action("keys", self.shortcuts, "<Control>question")
        self.action("about", self.about, "F1")
        self.action("close", self.window.close, "<Control>q", "<Control>w")
        self.action("preset", lambda: self.stack.set_visible_child_name("preset"), "<Alt>1")
        self.action("live", lambda: self.stack.set_visible_child_name("live"), "<Alt>2")
        self.action("export", self.export, "<Control><Shift>e")
        self.window.present()

    def action(self, name, callback, *accels):
        action = Gio.SimpleAction.new(name, None)
        action.connect("activate", lambda *_: callback())
        self.window.add_action(action)
        self.set_accels_for_action("win." + name, accels)

    def export(self):
        if self.editor.page.get_mapped() and self.editor.export.get_sensitive():
            self.editor.write()

    def about(self):
        Adw.AboutDialog(application_name="Huefletch Studio", application_icon=self.get_application_id(),
                        version=(ROOT/"VERSION").read_text().strip(),
                        license_type=Gtk.License.GPL_3_0,
                        website="https://github.com/a45674567/huefletch").present(self.window)

    def shortcuts(self):
        dialog = Adw.Dialog(title=_("Keyboard Shortcuts"), content_width=400, content_height=500)
        toolbar = Adw.ToolbarView()
        toolbar.add_top_bar(Adw.HeaderBar())
        page = Adw.PreferencesPage()
        toolbar.set_content(page)
        group = Adw.PreferencesGroup(title=_("Studio"))
        page.add(group)
        for title, key in [(_("Presets"), "<Alt>1"), (_("Lightroom"), "<Alt>2"),
                           (_("Export XMP"), "<Control><Shift>e"), (_("Quit"), "<Control>q")]:
            row = Adw.ActionRow(title=title)
            row.add_suffix(Gtk.ShortcutLabel(accelerator=key))
            group.add(row)
        group = Adw.PreferencesGroup(title=_("Adjustments"), description=_("Hold a key and scroll. Add Shift for larger steps."))
        page.add(group)
        for key, (spec, *rest) in self.editor.rows.items():
            row = Adw.ActionRow(title=spec["label"])
            row.add_suffix(Gtk.ShortcutLabel(accelerator=key))
            group.add(row)
        dialog.set_child(toolbar)
        dialog.present(self.window)

    def switch_page(self, *_):
        if self.stack.get_visible_child_name() != "live":
            if self.web:
                self.evaluate("dropDial(); if(ticket) release('Disconnected. Link a selection to resume.');")
            return
        if self.web:
            return
        manager = WebKit.UserContentManager()
        manager.connect("script-message-received::huefletch", self.receive)
        manager.register_script_message_handler("huefletch", None)
        self.web = WebKit.WebView(user_content_manager=manager, vexpand=True)
        self.web.connect("decide-policy", self.navigation)
        self.web.connect("context-menu", lambda *_: True)
        self.live.append(self.web)
        self.web.load_html((ROOT/"Studio.html").read_text(), None)

    def navigation(self, view, decision, kind):
        if kind == WebKit.PolicyDecisionType.NAVIGATION_ACTION:
            if decision.get_navigation_action().get_request().get_uri() == "about:blank":
                return False
        elif kind == WebKit.PolicyDecisionType.RESPONSE:
            return False
        decision.ignore()
        return True

    def close_window(self, *_):
        self.closed = True
        width, height = self.window.get_default_size()
        try:
            save_profile(GEOMETRY, dict(width=width, height=height, maximized=self.window.is_maximized()))
        except OSError:
            pass
        self.worker.submit(self.bridge.close)
        self.worker.shutdown(wait=False)
        return False

    def notify_user(self, message):
        self.overlay.add_toast(Adw.Toast(title=message, use_markup=False))

    def choose(self, title, filename, callback, failure=None):
        dialog = Gtk.FileDialog(title=title)
        if filename:
            dialog.set_initial_name(filename)
        def finish(dialog, result):
            try:
                file = dialog.save_finish(result) if filename else dialog.open_finish(result)
                if not file.get_path():
                    raise ValueError(_("Choose a local file."))
                callback(Path(file.get_path()))
            except GLib.Error:
                if failure:
                    failure(_("Cancelled."))
            except FileExistsError:
                self.notify_user(_("Choose a new name to protect the existing XMP file."))
            except Exception as error:
                (failure or self.notify_user)(str(error))
        (dialog.save if filename else dialog.open)(self.window, None, finish)

    def preferences(self, profile):
        prefs = profile.get("preferences")
        if isinstance(prefs, dict):
            self.editor.reverse = prefs.get("reverse") is True

    def native(self, msg):
        op = msg["native"]
        if op == "pick":
            def color(dialog, result):
                try:
                    value = dialog.choose_rgba_finish(result)
                    self.reply({"rgb": [value.red, value.green, value.blue]})
                except GLib.Error:
                    self.error(_("Cancelled."))
            Gtk.ColorDialog(title=_("Choose Mixer Color"), with_alpha=False).choose_rgba(self.window, None, None, color)
        elif op == "install":
            def pair(path):
                self.bridge.pair(path)
                self.reply({"message": _("Token loaded for this session. Check capabilities to test the connection.")})
            self.choose(_("Choose the Host’s Bridge Token"), None, pair, self.error)
        elif op in ("load", "import"):
            def read(path):
                self.reply({"profile": json.loads(limited_read(path, 500000))})
            if op == "import":
                self.choose(_("Import Studio Profile"), None, read, self.error)
            elif PROFILE.exists():
                read(PROFILE)
            else:
                self.reply({})
        elif op in ("save", "export"):
            def write(path):
                save_profile(path, msg.get("profile"))
                if op == "save":
                    self.preferences(msg["profile"])
                self.reply({"message": _("Saved.")})
            if op == "export":
                self.choose(_("Export Studio Profile"), "Huefletch.json", write, self.error)
            else:
                write(PROFILE)
        else:
            raise ValueError(_("Unknown operation."))

    def evaluate(self, script):
        self.web.evaluate_javascript(script, -1, None, None, None, None, None)

    def error(self, message):
        self.reply({"error": message})

    def reply(self, result):
        self.busy = False
        if not self.closed:
            self.evaluate("window.hueReply(" + json.dumps(result, allow_nan=False) + ")")
        return False

    def receive(self, manager, result):
        if self.busy or self.closed:
            return
        self.busy = True
        try:
            msg = json.loads(result.to_json(0))
            if not isinstance(msg, dict):
                raise ValueError(_("Invalid operation."))
            if "native" in msg:
                self.native(msg)
                return
            def send():
                try:
                    response = self.bridge.request(msg)
                except Exception as exc:
                    response = {"error": str(exc)}
                GLib.idle_add(self.reply, response)
            self.worker.submit(send)
        except Exception as exc:
            self.error(str(exc))


if __name__ == "__main__":
    GLib.set_application_name("Huefletch Studio")
    sys.exit(Studio().run(sys.argv))
