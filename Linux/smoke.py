"""Run the packaged window in Xvfb, including WebKitGTK and native XMP export."""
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


def preset():
    editor = app.editor
    assert len(editor.rows) == 11 and not editor.export.get_sensitive()
    editor.rows['Q'][2].grab_focus()
    assert editor.press(None, Gdk.KEY_q, 24, 0)
    assert editor.scroll(Gtk.EventControllerScroll.new(Gtk.EventControllerScrollFlags.VERTICAL), 0, -1)
    editor.release(None, Gdk.KEY_q, 24, 0)
    assert editor.held is None and editor.export.get_sensitive()
    app.window.activate_action('win.export', None)
    data = ElementTree.parse(destination).getroot()[0][0].attrib
    assert data['{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012'] == '+0.05'
    later(light)


def light():
    shot('setup')
    Adw.StyleManager.get_default().set_color_scheme(Adw.ColorScheme.FORCE_DARK)
    app.window.set_default_size(390, 610)
    later(narrow)


def narrow():
    shot('narrow')
    assert app.window.get_width() <= 402, app.window.get_width()
    assert app.editor.page.get_child().get_width() <= 400
    app.window.activate_action('win.live', None)
    assert app.web
    app.web.connect('load-changed', begin)


def check(view, result, phase):
    global passed
    try:
        value = view.evaluate_javascript_finish(result).to_string()
        print(phase, value, flush=True)
        if phase == 'studio':
            assert value == 'Grade/true/true/3', value
            shot('live')
            evaluate("document.getElementById('link').click();tab", 'connect')
        elif phase == 'connect':
            later(lambda: evaluate("document.getElementById('status').textContent", 'disconnected'))
        else:
            assert 'Setup' in value, value
            app.window.close()
            assert (folder/'huefletch/window.json').is_file()
            passed = True
    except Exception:
        traceback.print_exc()
        app.quit()


def evaluate(code, phase):
    app.web.evaluate_javascript(code, -1, None, None, None, check, phase)


def begin(view, event):
    if event.value_nick == 'finished':
        later(lambda: evaluate("""
          [tab,document.querySelector('#tabs button').getAttribute('aria-pressed'),
           document.documentElement.scrollWidth <= window.innerWidth,
           document.querySelectorAll('#readout button.axis').length].join('/')
        """, 'studio'), 1100)


app.connect_after('activate', lambda *_: later(preset, 1000))
GLib.timeout_add_seconds(32, app.quit)
app.run([])
sys.exit(0 if passed else 1)
