"""Run under Xvfb against the installed GTK and WebKit application."""
import sys
import socket
import json
from threading import Thread, Event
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


edits = []
waiting = Event()


def start_host():
    commands, replies = socket.socket(), socket.socket()
    for sock in commands, replies:
        sock.settimeout(10)
        sock.bind(("127.0.0.1", 0))
        sock.listen(1)
    app.bridge.ports = commands.getsockname()[1], replies.getsockname()[1]
    app.bridge.token = "a"*64

    def host():
        with commands, replies, replies.accept()[0] as reply, commands.accept()[0] as stream:
            stream.settimeout(8)
            with stream.makefile("rb") as lines:
                for line in lines:
                    msg = json.loads(line)
                    assert msg["token"] == "a"*64 and msg["name"] == "studio"
                    data = json.loads(msg["argument"])
                    edits.append(data)
                    if len(edits) == 4:
                        waiting.set()  # Window closes with a reply outstanding.
                        continue
                    text = "HF5/test" if data["op"] == "arm" else "Hue 12 Saturation 10"
                    reply.sendall((json.dumps(dict(version=5, kind="ack", id=msg["id"],
                                                   accepted=True, message=text))+"\n").encode())
    Thread(target=host, daemon=True).start()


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
        elif phase == "disconnected":
            assert 'Setup' in value, value
            start_host()
            evaluate("link(); 'connecting'", "connecting")
        elif phase == "connecting":
            GLib.timeout_add(100, evaluate, "ticket && !wait ? ticket : ''", "linked")
        elif phase == "linked":
            if not value:
                GLib.timeout_add(100, evaluate, "ticket && !wait ? ticket : ''", "linked")
                return
            assert value == "test" and len(edits) == 2
            evaluate("move(1,0,0); 'moving'", "moving")
        elif phase == "moving":
            GLib.timeout_add(100, evaluate, "String(sequence)", "applied")
        elif phase == "applied":
            if len(edits) < 3 or app.busy:
                GLib.timeout_add(100, evaluate, "String(sequence)", "applied")
                return
            assert edits[2]["x"] == 1 and edits[2]["seq"] == 2 and edits[2]["ticket"] == "test"
            evaluate("move(0,1,0); 'closing'", "closing")
        elif phase == "closing":
            if not waiting.is_set():
                GLib.timeout_add(100, evaluate, "'closing'", "closing")
                return
            assert app.busy
            app.window.destroy()
            app.quit()  # teardown must also tolerate a duplicate close
            assert app.closed
            passed = True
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
