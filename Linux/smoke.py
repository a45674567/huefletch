"""Run under Xvfb against the installed GTK and WebKit application."""
import sys
import os
import tempfile
import traceback
from pathlib import Path
from xml.etree import ElementTree
sys.path.insert(0, sys.argv[1])
temp = tempfile.TemporaryDirectory()
folder = Path(temp.name)
os.environ['XDG_CONFIG_HOME'] = str(folder)
from huefletch import Studio, Gtk, GLib
from gi.repository import Gdk

app = Studio()
passed = False
destination = folder/'example.xmp'
app.choose = lambda *args: destination


def check(view, result, phase):
    global passed
    try:
        value = view.evaluate_javascript_finish(result).to_string()
        print(phase, value, flush=True)
        if phase == 'launch':
            assert value == 'XMP/11/0.05', value
            GLib.timeout_add(700, evaluate, "document.getElementById('status').textContent", "export")
        elif phase == 'export':
            assert value.startswith('Preset saved.'), value
            data = ElementTree.parse(destination).getroot()[0][0].attrib
            assert data['{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012'] == '+0.05'
            w = app.window.get_window()
            shot = Gdk.pixbuf_get_from_window(w, 0, 0, w.get_width(), w.get_height())
            shot.savev('setup.png', 'png', [], [])
            app.window.resize(385, 510)
            GLib.timeout_add(450, evaluate, """
              const gradeButton = document.querySelectorAll('#tabs button')[1];
              gradeButton.focus();
              gradeButton.click();
              [tab,document.activeElement.getAttribute('aria-pressed'),
               document.documentElement.scrollWidth <= window.innerWidth,
               document.querySelectorAll('#readout button.axis').length].join('/')
            """, 'narrow')
        elif phase == 'narrow':
            assert value == 'Grade/true/true/3', value
            evaluate("document.getElementById('link').click();tab", 'studio')
        elif phase == 'studio':
            assert value == 'Grade'
            GLib.timeout_add(500, evaluate,"document.getElementById('status').textContent",'disconnected')
        else:
            assert 'Setup' in value, value
            passed = True
            app.window.destroy()
    except Exception:
        traceback.print_exc()
        app.window.destroy()


def evaluate(code, phase):
    app.web.evaluate_javascript(code,-1,None,None,None,check,phase)
    return False


def begin(view, event):
    if event.value_nick == 'finished':
        GLib.timeout_add(1200, evaluate, """
        window.dispatchEvent(new KeyboardEvent('keydown',{key:'q'}));
        window.dispatchEvent(new WheelEvent('wheel',{deltaY:-1}));
        window.dispatchEvent(new KeyboardEvent('keyup',{key:'q'}));
        document.getElementById('writeXmp').click();
        [tab,rails.size,document.getElementById('rail-Exposure').value].join('/')
        """, 'launch')


app.web.connect('load-changed', begin)
GLib.timeout_add_seconds(35, app.window.destroy)
Gtk.main()
sys.exit(0 if passed else 1)
