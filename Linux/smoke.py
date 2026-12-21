"""Run the packaged window in Xvfb, including native XMP export."""
import os
import subprocess
import sys
import tempfile
import traceback
from pathlib import Path
from xml.etree import ElementTree
sys.path.insert(0, sys.argv[1])
temp = tempfile.TemporaryDirectory()
folder = Path(temp.name)
os.environ['XDG_CONFIG_HOME'] = str(folder)
from huefletch import Studio, Gtk, GLib, Adw
from gi.repository import Gdk

app = Studio()
passed = False
destination = folder/'example.xmp'
app.choose = lambda title, filename, callback: callback(destination)


def shot(name):
    subprocess.run(['import', '-window', 'root', '-trim', '+repage', name+'.png'], check=True)


def later(callback, pause=700):
    def run():
        try:
            callback()
        except Exception:
            traceback.print_exc()
            app.quit()
        return False
    GLib.timeout_add(pause, run)


def key_down():
    app.editor.rows["Q"][2].grab_focus()
    # XTEST events travel through the X server and GTK's event controllers.
    xid = subprocess.check_output(["xdotool", "search", "--onlyvisible", "--name", "Huefletch Studio"],
                                  text=True).splitlines()[-1]
    subprocess.run(["xdotool", "windowfocus", xid, "keydown", "q"], check=True)
    later(key_up, 350)


def key_up():
    assert app.editor.held == "Q", app.editor.held
    subprocess.run(["xdotool", "keyup", "q"], check=True)
    later(preset, 350)


def preset():
    editor = app.editor
    assert editor.held is None
    print("GTK received the generated Q press and release", flush=True)
    assert len(editor.rows) == 11 and not editor.export.get_sensitive()
    editor.rows['Q'][2].grab_focus()
    assert editor.press(None, Gdk.KEY_q, 24, 0)
    assert editor.scroll(Gtk.EventControllerScroll.new(Gtk.EventControllerScrollFlags.VERTICAL), 0, -1)
    editor.release(None, Gdk.KEY_q, 24, 0)
    assert editor.held is None and editor.export.get_sensitive()
    app.window.activate_action('win.export', None)
    data = ElementTree.parse(destination).getroot()[0][0].attrib
    assert data['{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012'] == '+0.05'
    # Reusing a filename must never overwrite a preset or image sidecar.
    original = destination.read_bytes()
    editor.rows["Q"][1].set_value(0.25)
    try:
        editor.write()
    except FileExistsError:
        pass
    else:
        raise AssertionError("XMP export accepted an existing path")
    assert destination.read_bytes() == original
    later(light, 5400)


def light():
    shot('setup')
    Adw.StyleManager.get_default().set_color_scheme(Adw.ColorScheme.FORCE_DARK)
    app.window.set_default_size(390, 610)
    later(narrow)


def narrow():
    shot('narrow')
    assert app.window.get_width() <= 402, app.window.get_width()
    assert app.editor.page.get_child().get_width() <= 400
    assert app.editor.rows['Q'][3].get_width() <= app.window.get_width()
    assert not app.editor.press(None, Gdk.KEY_q, 24, Gdk.ModifierType.CONTROL_MASK)
    app.shortcuts()
    later(shortcuts)


def shortcuts():
    assert app.window.get_visible_dialog() is not None
    assert not app.editor.press(None, Gdk.KEY_q, 24, 0)
    shot('shortcuts')
    app.window.get_visible_dialog().force_close()
    later(finish)


def finish():
    global passed
    app.window.close()
    assert (folder/'huefletch/window.json').is_file()
    passed = True


app.connect_after('activate', lambda *_: later(key_down, 1000))
GLib.timeout_add_seconds(32, app.quit)
app.run([])
sys.exit(0 if passed else 1)
