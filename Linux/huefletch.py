#!/usr/bin/python3
"""GTK 4 and Libadwaita preset editor."""
import subprocess
from gettext import gettext as _
import os
from pathlib import Path
import sys
import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gio, GLib, Gtk
from core import read_profile, save_profile
from editor import Editor

ROOT = Path(__file__).resolve().parent
CONFIG = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home()/".config")/"huefletch"
PROFILE = CONFIG/"studio.json"
GEOMETRY = CONFIG/"window.json"


def load_settings(path):
    try:
        return read_profile(path)
    except (OSError, ValueError):
        return {}


class Studio(Adw.Application):
    def __init__(self):
        super().__init__(application_id="io.github.a45674567.Huefletch")
        self.window = None
        self.pending_save = None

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
        self.editor = Editor(self)
        self.preferences()
        toolbar.set_content(self.editor.page)
        live = Gtk.Button(label=_("Lightroom"), action_name="win.live",
                          tooltip_text=_("Open the connected Lightroom editor in a separate window"))
        header.pack_start(live)
        self.editor.small.add_setter(header, "title-widget", Adw.WindowTitle(title=_("Studio")))
        menu = Gio.Menu()
        menu.append(_("Keyboard Shortcuts"), "win.keys")
        menu.append(_("About Huefletch Studio"), "win.about")
        header.pack_end(Gtk.MenuButton(icon_name="open-menu-symbolic", menu_model=menu,
                                       tooltip_text=_("Main Menu")))
        self.action("keys", self.shortcuts, "<Control>question")
        self.action("about", self.about, "F1")
        self.action("close", self.window.close, "<Control>q", "<Control>w")
        self.action("live", self.open_live, "<Alt>2")
        self.window.connect("notify::is-active", self.preferences)
        self.editor.rows["Q"][2].grab_focus()
        self.action("export", self.export, "<Control><Shift>e")
        self.window.present()

    def action(self, name, callback, *accels):
        action = Gio.SimpleAction.new(name, None)
        action.connect("activate", lambda *_: callback())
        self.window.add_action(action)
        self.set_accels_for_action("win." + name, accels)

    def export(self):
        if self.window.get_visible_dialog() is None and self.editor.export.get_sensitive():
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
        for title, key in [(_("Open Lightroom Window"), "<Alt>2"),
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

    def open_live(self):
        # Keep the WebKitGTK 4.1 host separate: a process cannot load GTK 3 and 4 together.
        try:
            subprocess.Popen([sys.executable, "-B", str(ROOT/"live.py")])
        except OSError as error:
            self.notify_user(str(error))

    def close_window(self, *_):
        if self.pending_save is not None:
            pending, self.pending_save = self.pending_save, None
            pending.cancel()
        self.editor.drop()
        width, height = self.window.get_default_size()
        try:
            save_profile(GEOMETRY, dict(width=width, height=height, maximized=self.window.is_maximized()))
        except OSError:
            pass
        return False

    def notify_user(self, message):
        self.overlay.add_toast(Adw.Toast(title=message, use_markup=False, timeout=3))

    def choose(self, title, filename, callback):
        if self.pending_save is not None:
            return
        pending = self.pending_save = Gio.Cancellable()
        dialog = Gtk.FileDialog(title=title)
        dialog.set_initial_name(filename)
        def finish(dialog, result):
            if self.pending_save is not pending:
                return
            self.pending_save = None
            try:
                file = dialog.save_finish(result)
                if not file.get_path():
                    raise ValueError(_("Choose a local file."))
                callback(Path(file.get_path()))
            except GLib.Error as error:
                if not error.matches(Gtk.DialogError.quark(), Gtk.DialogError.DISMISSED):
                    self.notify_user(error.message)
            except FileExistsError:
                self.notify_user(_("Choose a new name to protect the existing XMP file."))
            except Exception as error:
                self.notify_user(str(error))
        dialog.save(self.window, pending, finish)

    def preferences(self, *_args):
        prefs = load_settings(PROFILE).get("preferences")
        self.editor.reverse = isinstance(prefs, dict) and prefs.get("reverse") is True


if __name__ == "__main__":
    GLib.set_application_name("Huefletch Studio")
    sys.exit(Studio().run(sys.argv))
