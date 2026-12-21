"""Run under Xvfb against the installed GTK and WebKit application."""
import sys
import os
import tempfile
import traceback
from pathlib import Path
sys.path.insert(0, sys.argv[1])
temp = tempfile.TemporaryDirectory()
folder = Path(temp.name)
os.environ['XDG_CONFIG_HOME'] = str(folder)
from live import LiveApplication, Gtk, GLib
from gi.repository import Gdk

application = LiveApplication()
passed = False


def check(view, result, phase):
    global passed
    try:
        value = view.evaluate_javascript_finish(result).to_string()
        print(phase, value, flush=True)
        if phase == 'launch':
            assert value == 'Grade/6', value
            w = app.window.get_window()
            shot = Gdk.pixbuf_get_from_window(w, 0, 0, w.get_width(), w.get_height())
            shot.savev('live.png', 'png', [], [])
            app.window.resize(385, 510)
            GLib.timeout_add(450, evaluate, """
              const gradeButton = document.querySelectorAll('#tabs button')[0];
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
        [tab,document.querySelectorAll('#tabs button').length].join('/')
        """, 'launch')


def start(*args):
    global app
    app = application.studio
    app.web.connect('load-changed', begin)
    GLib.timeout_add_seconds(35, app.window.destroy)


application.connect_after("activate", start)
application.run([])
sys.exit(0 if passed else 1)
