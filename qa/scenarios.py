"""Packaged desktop tests. Run in a fresh Xvfb server via qa/check.py."""

import ctypes as c
import os
import pathlib
import subprocess
import time
import re
import xml.etree.ElementTree as ET
import sys
import json
import socket
import threading
import secrets
from lupa.lua51 import LuaRuntime

binary, case, work, plugin, fixtures = sys.argv[1:]
if not __debug__ or not re.fullmatch(r":1[0-9]{2}", os.environ["DISPLAY"]):
    raise RuntimeError(
        "Use qa/check.py with an isolated Xvfb display and assertions enabled"
    )
shots = pathlib.Path(work) / "screens"
shots.mkdir()
env = {
    **os.environ,
    "XDG_CONFIG_HOME": work,
    "LIBGL_ALWAYS_SOFTWARE": "1",
    "WINIT_X11_SCALE_FACTOR": "1",
}
X = c.CDLL("libX11.so.6")
T = c.CDLL("libXtst.so.6")
X.XOpenDisplay.restype = c.c_void_p
x = c.c_void_p(X.XOpenDisplay(None))
assert x.value


def tree():
    return subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)


def child(name):
    t = tree()
    m = re.search(r'(0x[0-9a-f]+) "Huefletch.*' + name + ".*542x112", t)
    assert m, t
    return int(m.group(1), 16)


def focus(window):
    X.XSetInputFocus(x, window, 1, 0)
    sync()


def shot(name):
    time.sleep(0.42)
    subprocess.run(
        ["import", "-window", "root", str(shots / (name + ".png"))], check=True
    )


def screen(name):
    shot(name)
    return subprocess.check_output(
        ["tesseract", str(shots / (name + ".png")), "stdout"],
        stderr=subprocess.DEVNULL,
        text=True,
    ).lower()


def sync():
    X.XSync(x, 0)
    time.sleep(0.18)


def click(xx, yy):
    T.XTestFakeMotionEvent(x, 0, xx, yy, 0)
    sync()
    for b in [1, 0]:
        T.XTestFakeButtonEvent(x, 1, b, 0)
        sync()


def key(name, down):
    code = X.XKeysymToKeycode(x, X.XStringToKeysym(name.encode()))
    T.XTestFakeKeyEvent(x, code, int(down), 0)
    sync()


HOSTS = {
    "action": 'values.Whites=20;values.Blacks=-10;values.Exposure=0.1;tool="loupe";function changePhoto() photo={localIdentifier=9999} end',
    "context": "values.Whites=20;values.Blacks=-10;values.Exposure=0.1;function changePhoto() photo={localIdentifier=9999} end",
    "delay": "values.Whites=20;values.Blacks=-10;values.Exposure=0.1;function changePhoto() photo={localIdentifier=9999} end",
    "detachedlive": "values.Whites=20;values.Blacks=-10;values.Exposure=0.1;function changePhoto() photo={localIdentifier=9999} end",
    "grade": "values.Whites=20;values.Blacks=-10;values.Exposure=0.1;values.SplitToningShadowHue=10;values.SplitToningShadowSaturation=5;values.ColorGradeShadowLum=0;function changePhoto() photo={localIdentifier=9999} end",
    "keyfocus": 'values.Whites=20;values.Blacks=-10;values.Exposure=0.1;module="library";catalog.withWriteAccessDo=function(_,_,f) f() end; photo.getDevelopSettings=function()return {Exposure2012=0.5}end;photo.applyDevelopSettings=function(_,v)assert(v.Exposure2012>0.5)end;function changePhoto() photo={localIdentifier=9999} end',
    "libfilter": 'values.Whites=20;values.Blacks=-10;values.Exposure=0.1;module="library";local filter={filtersActive=false};catalog.getActiveSources=function()return {"one"} end;catalog.getCurrentViewFilter=function()return filter end;catalog.setViewFilter=function(_,f)filter=f;return true end;function changePhoto() photo={localIdentifier=9999} end',
    "live": "values.Whites=20;values.Blacks=-10;values.Exposure=0.1;function changePhoto() photo={localIdentifier=9999} end",
    "macro": 'values.Whites=20;values.Blacks=-10;values.Exposure=0.1;module="library";catalog.withWriteAccessDo=function(_,_,f) f() end; photo.getDevelopSettings=function()return {Exposure2012=0.5}end;photo.applyDevelopSettings=function(_,v)assert(v.Exposure2012>0.5)end;function changePhoto() photo={localIdentifier=9999} end',
    "mask": 'values.Whites=20;values.Blacks=-10;values.Exposure=0.1;tool="masking";mask="first";values.local_Exposure=0.1;values.local_Contrast=10;values.local_Highlights=-50;values.local_Shadows=20;values.local_Whites=0;values.local_Blacks=0;function changePhoto() mask="second" end',
    "midi": "values.Whites=20;values.Blacks=-10;values.Exposure=0.1;function changePhoto() photo={localIdentifier=9999} end",
    "mixpad": "values.Whites=20;values.Blacks=-10;values.Exposure=0.1;values.SplitToningShadowHue=10;values.SplitToningShadowSaturation=5;values.ColorGradeShadowLum=0;function changePhoto() photo={localIdentifier=9999} end",
    "preset": 'values.Whites=20;values.Blacks=-10;values.Exposure=0.1;sdk.LrApplication.developPresetFolders=function() return {{getName=function() return "Studio" end,getDevelopPresets=function() return {{getName=function()return "Warm" end,getUuid=function()return "preset-1" end}}end}}end;photo.applyDevelopPreset=function() values.PresetAmount=50 end;values.Vibrance=12;function changePhoto() photo={localIdentifier=9999} end',
    "recipe": 'values.Whites=20;values.Blacks=-10;values.Exposure=0.1;tool="masking";mask="selected";values.local_Exposure=0.2;function changePhoto() photo={localIdentifier=9999} end',
    "rowfocus": "values.Whites=20;values.Blacks=-10;values.Exposure=0.1;function changePhoto() photo={localIdentifier=9999} end",
    "session": "values.Whites=20;values.Blacks=-10;values.Exposure=0.1;function changePhoto() photo={localIdentifier=9999} end",
    "setupguard": "values.Whites=20;values.Blacks=-10;values.Exposure=0.1;function changePhoto() photo={localIdentifier=9999} end",
}

requests = []
server_errors = []


def listen(port):
    s = socket.socket()
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("127.0.0.1", port))
    s.listen(1)
    s.settimeout(40)
    return s


def serve():
    lua = LuaRuntime()
    test = (
        (pathlib.Path(fixtures) / "BasicPanel.lua")
        .read_text()
        .replace("Lightroom/Huefletch.lrplugin", plugin)
    )
    lua.execute("print=function() end\n" + test + "\n" + HOSTS[case])
    wire = (
        (pathlib.Path(fixtures) / "PanelWire.lua")
        .read_text()
        .split('dofile("Tests/BasicPanel.lua")')[1]
        .split("local function checkPing")[0]
    )
    lua.execute(
        wire
        + """
 function invoke(line)
   local req=assert(Bridge.parseRequest(line))
   assert(Actions.validate(req))
   local ok,message,details,result=Actions.run(req)
   return result and Bridge.encodeResult(req.id,result) or Bridge.encodeAck(req.id,ok,message,details)
 end"""
    )
    rx = incoming.accept()[0]
    tx = outgoing.accept()[0]
    with rx, tx:
        for data in rx.makefile("rb"):
            msg = json.loads(data)
            assert msg.pop("token") == token
            kind = msg["kind"]

            command = case in ("keyfocus", "macro")
            packet = (
                msg.get("argument")
                if command
                else json.loads(msg.get("argument", "{}"))
            )
            op = kind if command else packet.get("op", kind)
            detailed = command or case in (
                "action",
                "recipe",
                "grade",
                "mixpad",
                "preset",
                "libfilter",
            )
            if case == "mask" and op == "edit":
                assert packet["choice"] == "local_Exposure"
            if (
                not detailed
                and case != "rowfocus"
                and op == "edit"
                and any(t[0] == "edit" for t in requests)
            ):
                lua.globals().changePhoto()
            result = lua.globals().invoke(data)
            info = json.loads(result)
            payload = (
                (packet, info.get("message", msg.get("name")))
                if detailed
                else (info.get("value"),)
            )
            requests.append((op, info.get("accepted"), *payload))
            if op == "edit":
                if case == "context":
                    tx.sendall(
                        (
                            json.dumps(
                                {
                                    "kind": "event",
                                    "name": "context",
                                    "module": "library",
                                    "tool": "",
                                    "version": 5,
                                }
                            )
                            + chr(10)
                        ).encode()
                    )
                    time.sleep(0.2)
                if case == "delay":
                    time.sleep(1.4)
                if case == "rowfocus":
                    time.sleep(0.245)
            tx.sendall(result.encode())


def guard():
    try:
        serve()
    except Exception as exc:
        server_errors.append(exc)


if case in HOSTS:
    token = secrets.token_hex(32)
    fp = pathlib.Path(work) / (
        "tempsecret" if case == "session" else "huefletch/bridge-token"
    )
    fp.parent.mkdir(exist_ok=True)
    fp.write_text(token)
    fp.chmod(0o644 if case == "session" else 0o600)
    incoming = listen(50650)
    outgoing = listen(50651)
    peer = threading.Thread(target=guard, daemon=True)
    peer.start()
elif case == "lock":
    import fcntl

    root = pathlib.Path(work) / "huefletch"
    root.mkdir()
    import secrets

    tfile = root / "bridge-token"
    tfile.write_text(secrets.token_hex(32))
    tfile.chmod(0o600)
    lock = (root / "rust-session.lock").open("w")
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    marker = root / "rust-live-session"
    marker.write_text("live")

elif case == "recover":
    fp = pathlib.Path(work) / "huefletch" / "rust-live-session"
    fp.parent.mkdir()
    fp.write_text("live\n")

elif case == "slots":
    import json

    path = pathlib.Path(work) / "huefletch" / "rust-profile.json"
    path.parent.mkdir()
    basic = {
        "version": 1,
        "keys": {"Exposure": "Q", "Contrast": "W"},
        "custom": ["Whites", "Exposure", "Blacks"],
        "inverted": False,
        "light": False,
        "coarse": False,
        "step": 1.0,
        "cc": 16,
        "format": 0,
        "channel": 1,
    }
    path.write_text(json.dumps(basic))

elif case == "workspace":
    import json

    fp = pathlib.Path(work) / "huefletch/rust-profile.json"
    fp.parent.mkdir()
    fp.write_text(
        json.dumps(
            {
                "version": 1,
                "keys": {"Exposure": "Q"},
                "workspace_keys": {"Develop": {"next": "F6", "+": "F7"}},
                "inverted": False,
                "light": False,
                "coarse": False,
                "step": 1.0,
                "cc": 16,
                "format": 0,
                "channel": 1,
            }
        )
    )


def case_action(win):
    click(895, 36)
    time.sleep(0.65)
    click(698, 34)
    click(595, 146)
    click(330, 309)
    catalog = pathlib.Path(work) / "huefletch" / "rust-studio.json"
    assert json.loads(catalog.read_text())["shortcuts"] == {"G": "viewGrid"}
    click(331, 354)
    key("g", True)
    key("g", False)
    assert len(requests) == 2
    click(510, 240)
    key("g", True)
    key("g", False)
    time.sleep(0.5)
    assert len(requests) == 2
    click(269, 270)
    time.sleep(0.6)
    print(requests)
    assert (
        requests[-1][0] == "command" and requests[-1][1] and requests[-1][3] == "grid"
    ), requests
    print("Assigned G to Grid, typing preserved, no requests until confirmation")


def case_collision(win):
    def tap(name):
        key(name, True)
        key(name, False)

    click(80, 568)
    click(593, 194)
    click(555, 311)
    txt = screen("warning")
    assert "classic uses" in txt, txt
    click(881, 105)
    txt = screen("overlap")
    assert "also assigned" in txt and "exposure" in txt, txt
    print(
        "Tapping an occupied Develop key warns and preserves the user assignment on the reference page"
    )


def case_composer(win):
    global app
    import json

    click(83, 568)
    click(464, 104)
    click(295, 177)
    click(560, 231)
    click(463, 267)
    click(268, 348)
    click(354, 384)
    click(399, 175)
    cfg = pathlib.Path(work) / "huefletch/rust-profile.json"
    c = json.loads(cfg.read_text())["commands"][-1]
    assert c["scope"] == "library" and c["chord"] == "Shift+Combo+G", c
    assert [s["name"] for s in c["steps"]] == ["viewGrid", "nextPhoto"], c
    app.terminate()
    app.wait(5)
    app = subprocess.Popen([binary], env=env)
    time.sleep(1.5)
    click(83, 568)
    click(464, 104)
    click(399, 175)
    assert json.loads(cfg.read_text())["commands"][-1] == c
    print("Created a two step command, persisted scope and modifiers on restart")


def case_conflict(win):
    import json

    path = pathlib.Path(work) / "mac.json"
    initial = json.dumps(
        {
            "format": 3,
            "develop": {
                "Exposure": {
                    "dial": {"keyCode": 4, "modifiers": 0},
                    "normalStep": 0.2,
                    "nudgeUp": {"keyCode": 4, "modifiers": 0},
                },
                "Contrast": {"dial": {"keyCode": 13, "modifiers": 256}},
            },
        }
    )
    path.write_text(initial)
    click(83, 687)
    click(345, 497)
    for ch in str(path):
        name = {"/": "slash", ".": "period", "_": "underscore", "-": "minus"}.get(
            ch, ch
        )
        if ch == "_":
            T.XTestFakeKeyEvent(
                x, X.XKeysymToKeycode(x, X.XStringToKeysym(b"Shift_L")), 1, 0
            )
        code = X.XKeysymToKeycode(x, X.XStringToKeysym(name.encode()))
        for b in [1, 0]:
            T.XTestFakeKeyEvent(x, code, b, 0)
        if ch == "_":
            T.XTestFakeKeyEvent(
                x, X.XKeysymToKeycode(x, X.XStringToKeysym(b"Shift_L")), 0, 0
            )
        X.XSync(x, 0)
        time.sleep(0.03)
    sync()
    click(620, 499)
    cfg = pathlib.Path(work) / "huefletch/rust-profile.json"
    assert not cfg.exists()
    assert path.read_text() == initial
    click(273, 459)
    data = json.loads(cfg.read_text())
    assert data["keys"]["Exposure"] == "Q"
    assert data["increase"] == {}
    assert not data["steps"]
    print(
        "Conflicting legacy keys were refused, in-memory bindings and source file intact"
    )


def case_context(win):
    click(895, 36)
    time.sleep(0.65)
    click(925, 103)
    time.sleep(0.65)
    key("Right", True)
    key("Right", False)
    time.sleep(0.35)
    key("Right", True)
    key("Right", False)
    time.sleep(0.35)
    key("Right", True)
    key("Right", False)
    print(requests)
    assert [x[0] for x in requests] == ["ping", "query", "arm", "read", "edit"]
    assert app.poll() is None
    print(
        "Switching to Library while an edit was pending ignored the late confirmation and stopped further edits"
    )


def case_delay(win):
    click(895, 36)
    time.sleep(0.65)
    click(925, 103)
    time.sleep(0.65)
    for i in range(2):
        key("Right", True)
        key("Right", False)
    time.sleep(1.6)
    print(requests)
    assert [x[0] for x in requests] == ["ping", "query", "arm", "read", "edit"]
    assert requests[4][1] and abs(requests[4][2] - 0.15) < 1e-6
    assert app.poll() is None
    print("A delayed confirmation dropped the obsolete second adjustment")


def case_detached(win):
    global app
    root = int(win.group(1), 16)
    click(234, 191)
    time.sleep(0.5)
    click(234, 305)
    time.sleep(0.65)
    print(tree())
    assert tree().count("542x112") == 2
    focus(child("Highlights"))
    key("Right", True)
    key("Right", False)
    key("q", True)
    key("Right", True)
    key("Right", False)
    key("q", False)
    focus(child("Exposure"))
    T.XTestFakeMotionEvent(x, 0, 707, 234, 0)
    sync()
    for b in [1, 0]:
        T.XTestFakeButtonEvent(x, 4, b, 0)
        sync()
    shot("detached")
    focus(root)
    click(677, 34)
    assert "542x112" not in tree()
    import json

    click(299, 226)
    for char in "light":
        key(char, True)
        key(char, False)
    click(531, 233)
    shot("setups-saved")
    bank = pathlib.Path(work) / "huefletch" / "rust-setups.json"
    assert json.loads(bank.read_text())["named"]["light"]["view"]["detached"] == {
        "0": 5
    }
    click(66, 137)
    click(678, 31)
    shot("setups-alt")
    click(935, 356)
    time.sleep(0.65)
    assert tree().count("542x112") == 2, tree()
    active = bank.with_name("rust-profile.json")
    current = json.loads(active.read_text())
    assert (
        current["view"]["detached"] == {"0": 5}
        and current["previous_setup"]["view"]["index"] == 1
    )
    click(679, 31)
    shot("setups-undo")
    app.terminate()
    app.wait(5)
    app = subprocess.Popen([binary], env=env)
    time.sleep(2)
    t = tree()
    root = int(re.search(r'(0x[0-9a-f]+) "Huefletch".*1010x754', t).group(1), 16)
    assert t.count("542x112") == 2, t
    focus(root)
    click(682, 29)
    click(934, 328)
    time.sleep(0.5)
    after = json.loads(active.read_text())
    assert after["view"]["index"] == 1 and after["previous_setup"]["view"]["index"] == 0
    assert "542x112" not in tree()
    click(85, 104)
    time.sleep(0.7)
    assert tree().count("542x112") == 2, tree()
    click(881, 569)
    time.sleep(0.6)
    assert "542x112" not in tree()
    print(
        "Two detached windows, named setup apply, persisted selection, restart, restore and Dock all passed"
    )


def case_detachedlive(win):
    click(895, 36)
    time.sleep(0.65)
    click(925, 103)
    time.sleep(0.65)
    click(234, 191)
    time.sleep(0.7)
    focus(child("Exposure"))
    key("Right", True)
    key("Right", False)
    time.sleep(0.35)
    key("Right", True)
    key("Right", False)
    time.sleep(0.35)
    key("Right", True)
    key("Right", False)
    print(requests)
    assert [x[0] for x in requests] == ["ping", "query", "arm", "read", "edit", "edit"]
    assert requests[4][1] and abs(requests[4][2] - 0.15) < 1e-6
    assert requests[5][1] is False
    print(
        "Detached slider changed Exposure by 0.05, stopped on photo switch and suppressed later edits"
    )


def case_drag(win):
    T.XTestFakeMotionEvent(x, 0, 524, 249, 0)
    sync()
    key("q", True)
    T.XTestFakeButtonEvent(x, 1, 1, 0)
    sync()
    T.XTestFakeMotionEvent(x, 0, 536, 249, 0)
    sync()
    T.XTestFakeButtonEvent(x, 1, 0, 0)
    sync()
    key("q", False)
    subprocess.run(["import", "-window", "root", str(shots) + "/drag.png"])
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    print(
        "Exported",
        attrs.get("{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"),
    )
    assert (
        attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"] == "+0.10"
    )
    assert not any(k.endswith("Contrast2012") for k in attrs)
    print("Cross-slider gesture and XMP check passed")


def case_float(win):
    click(785, 568)
    time.sleep(0.8)
    windows = subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)
    child = re.search(r'(0x[0-9a-f]+) "Huefletch.*586x430', windows)
    assert child, windows
    X.XSetInputFocus(x, int(child.group(1), 16), 1, 0)
    sync()
    key("Down", True)
    key("Down", False)
    key("Right", True)
    key("Right", False)
    time.sleep(0.4)
    subprocess.run(["import", "-window", child.group(1), str(shots) + "/floating.png"])
    click(552, 24)
    time.sleep(0.4)
    windows = subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)
    assert "586x430" not in windows, windows
    X.XSetInputFocus(x, int(win.group(1), 16), 1, 0)
    sync()
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    print(
        "Contrast adjustment",
        attrs.get("{http://ns.adobe.com/camera-raw-settings/1.0/}Contrast2012"),
    )
    assert attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Contrast2012"] == "+1"
    print("Floating viewport, keyboard focus, docking and XMP export passed")


def case_focus(win):
    key("q", True)
    key("Control_L", True)
    for b in [1, 0]:
        T.XTestFakeButtonEvent(x, 4, b, 0)
        sync()
    key("Control_L", False)
    key("q", False)
    key("w", True)
    X.XSetInputFocus(x, 1, 1, 0)
    sync()
    key("w", False)
    X.XSetInputFocus(x, int(win.group(1), 16), 1, 0)
    sync()
    for b in [1, 0]:
        T.XTestFakeButtonEvent(x, 4, b, 0)
        sync()
    key("a", True)
    key("Right", True)
    key("Right", False)
    key("a", False)
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    assert not any(k.endswith(("Contrast2012", "Exposure2012")) for k in attrs), attrs
    assert (
        attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Highlights2012"] == "+1"
    ), attrs
    print(
        "Reserved modifiers, focus loss while a dial was held and scroll after refocus all passed"
    )


def case_grade(win):
    click(895, 36)
    time.sleep(0.65)
    click(696, 32)
    click(669, 146)
    click(917, 241)
    time.sleep(0.6)
    assert requests[-1][2].get("group") == "Shadows" and requests[-1][1], requests
    T.XTestFakeMotionEvent(x, 0, 300, 504, 0)
    sync()
    T.XTestFakeButtonEvent(x, 1, 1, 0)
    sync()
    for i in [1, 2, 3, 4]:
        T.XTestFakeMotionEvent(x, 0, 300 + 4 * i, 504 - 8 * i, 0)
        sync()
    assert len(requests) == 3, requests
    T.XTestFakeButtonEvent(x, 1, 0, 0)
    sync()
    time.sleep(0.55)
    print(requests)
    assert len(requests) == 4 and requests[-1][0] == "edit" and requests[-1][1]
    op = requests[-1][2]
    assert [op["x"], op["y"], op["z"]] == [4, 8, 0], op
    click(355, 347)
    click(665, 473)
    assert len(requests) == 4
    print(
        "Grading drag sent one guarded adjustment on release and range change unlinked"
    )


def case_guide(win):
    import json

    def tap(name):
        key(name, True)
        key(name, False)

    click(503, 33)
    txt = screen("start")
    assert "change exposure" in txt and "live editing" in txt, txt
    click(490, 427)
    click(315, 143)
    click(690, 141)
    cfg = pathlib.Path(work) / "huefletch" / "rust-profile.json"
    assert json.loads(cfg.read_text())["shortcuts"]["classic"]["mac"]
    click(324, 182)
    click(508, 177)
    for k in "redo":
        tap(k)
    txt = screen("macredo")
    assert "redo" in txt and "command" in txt and "ctrl" not in txt, txt
    click(390, 140)
    txt = screen("winredo")
    assert "redo" in txt and "ctrl" in txt and "windows only" in txt, txt
    print(
        "Guide, Classic reference, persisted host and distinct Mac/Windows search results passed"
    )


def case_import(win):
    import json

    path = pathlib.Path(work) / "mac.json"
    initial = json.dumps(
        {
            "format": 3,
            "develop": {
                "Exposure": {
                    "dial": {"keyCode": 4, "modifiers": 0},
                    "normalStep": 0.2,
                    "nudgeUp": {"keyCode": 30, "modifiers": 0},
                },
                "Contrast": {"dial": {"keyCode": 13, "modifiers": 256}},
            },
        }
    )
    path.write_text(initial)
    click(83, 687)
    click(345, 497)
    for ch in str(path):
        name = {"/": "slash", ".": "period", "_": "underscore", "-": "minus"}.get(
            ch, ch
        )
        if ch == "_":
            T.XTestFakeKeyEvent(
                x, X.XKeysymToKeycode(x, X.XStringToKeysym(b"Shift_L")), 1, 0
            )
        code = X.XKeysymToKeycode(x, X.XStringToKeysym(name.encode()))
        for b in [1, 0]:
            T.XTestFakeKeyEvent(x, code, b, 0)
        if ch == "_":
            T.XTestFakeKeyEvent(
                x, X.XKeysymToKeycode(x, X.XStringToKeysym(b"Shift_L")), 0, 0
            )
        X.XSync(x, 0)
        time.sleep(0.03)
    sync()
    click(620, 499)
    cfg = pathlib.Path(work) / "huefletch/rust-profile.json"
    assert not cfg.exists()
    assert path.read_text() == initial
    click(273, 459)
    data = json.loads(cfg.read_text())
    assert data["keys"] == {"Exposure": "H"}, data
    assert data["steps"]["Exposure"] == [0.2, 0.33]
    assert data["increase"]["Exposure"] == "]"
    click(83, 108)
    key("bracketright", True)
    key("bracketright", False)
    key("h", True)
    key("Right", True)
    key("Right", False)
    key("h", False)
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    print(
        "Exported",
        attrs.get("{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"),
    )
    assert (
        attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"] == "+0.40"
    )
    assert not any(k.endswith("Contrast2012") for k in attrs)
    print("Mac profile, custom step and XMP check passed")


def case_keyfocus(win):
    click(895, 36)
    time.sleep(0.65)
    path = pathlib.Path(work) / "win.json"
    initial = json.dumps(
        {
            "format": 1,
            "library": {
                "Exposure": {
                    "dial": {"scanCode": "0x10"},
                    "nudgeUp": {"scanCode": "0x1b", "modifiers": ["Combo"]},
                }
            },
            "commandKeys": [
                {
                    "scope": "library",
                    "title": "Test rating",
                    "chord": {"scanCode": "0x10"},
                    "action": {
                        "macro": [
                            {
                                "action": {"command": "rating", "argument": "4"},
                                "delay": 1.4,
                            },
                            {"action": {"command": "rating", "argument": "5"}},
                        ]
                    },
                }
            ],
        }
    )
    path.write_text(initial)
    click(83, 687)
    click(345, 497)
    for ch in str(path):
        name = {"/": "slash", ".": "period", "_": "underscore", "-": "minus"}.get(
            ch, ch
        )
        if ch == "_":
            T.XTestFakeKeyEvent(
                x, X.XKeysymToKeycode(x, X.XStringToKeysym(b"Shift_L")), 1, 0
            )
        code = X.XKeysymToKeycode(x, X.XStringToKeysym(name.encode()))
        for b in [1, 0]:
            T.XTestFakeKeyEvent(x, code, b, 0)
        if ch == "_":
            T.XTestFakeKeyEvent(
                x, X.XKeysymToKeycode(x, X.XStringToKeysym(b"Shift_L")), 0, 0
            )
        X.XSync(x, 0)
        time.sleep(0.03)
    sync()
    click(620, 499)
    cfg = pathlib.Path(work) / "huefletch/rust-profile.json"
    assert not cfg.exists()
    assert path.read_text() == initial
    click(83, 568)
    click(562, 103)
    click(337, 193)

    def tap(n):
        key(n, True)
        key(n, False)

    click(658, 195)
    tap("q")
    assert len(requests) == 3 and requests[-1][3] == "4 stars", requests
    X.XSetInputFocus(x, 1, 1, 0)
    sync()
    time.sleep(0.3)
    X.XSetInputFocus(x, int(win.group(1), 16), 1, 0)
    sync()
    time.sleep(1.5)
    tap("q")
    time.sleep(1.6)
    assert len(requests) == 3, requests
    click(658, 195)
    tap("q")
    click(462, 100)
    time.sleep(1.6)
    assert len(requests) == 4 and requests[-1][3] == "4 stars", requests
    print("Focus loss, refocus and leaving Play keys all cancelled pending macros")


def case_keys(win):
    click(83, 568)
    click(554, 522)
    click(93, 107)
    key("q", True)
    for b in [1, 0]:
        T.XTestFakeButtonEvent(x, 4, b, 0)
        sync()
    key("q", False)
    subprocess.run(["import", "-window", "root", str(shots) + "/rust-wheel.png"])
    key("Right", True)
    key("Right", False)
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    print(
        "Exported",
        attrs.get("{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"),
    )
    assert (
        attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"] == "+0.10"
    )
    assert not any(k.endswith("Contrast2012") for k in attrs)
    print("Keyboard, wheel and XMP check passed")


def case_libfilter(win):
    click(895, 36)
    time.sleep(0.65)
    click(697, 32)
    click(517, 145)
    click(933, 243)
    time.sleep(0.55)
    assert requests[-1][2].get("group") == "Filters", requests
    click(505, 428)
    click(278, 604)
    time.sleep(0.6)
    click(459, 603)
    time.sleep(0.55)
    print(requests)
    assert requests[-2][2]["choice"] == "4 stars" and requests[-2][1]
    assert requests[-1][2]["choice"] == "Restore" and requests[-1][1]
    print(
        "Library source linked, four-star minimum applied and original filter restored"
    )


def case_live(win):
    click(895, 36)
    time.sleep(0.65)
    click(925, 103)
    time.sleep(0.65)
    key("Right", True)
    key("Right", False)
    time.sleep(0.35)
    key("Right", True)
    key("Right", False)
    time.sleep(0.35)
    key("Right", True)
    key("Right", False)
    print(requests)
    assert [x[0] for x in requests] == ["ping", "query", "arm", "read", "edit", "edit"]
    assert requests[4][1] and abs(requests[4][2] - 0.15) < 1e-6
    assert requests[5][1] is False
    print(
        "Rust app through both sockets, simulated selection change and edit suppression passed"
    )


def case_lock(win):
    def tap(name):
        key(name, True)
        key(name, False)

    click(910, 35)
    txt = screen("busy")
    assert "another huefletch" in txt, txt
    assert marker.read_text() == "live"
    print("Concurrent session blocked before contacting a Lightroom host.")


def case_macro(win):
    click(895, 36)
    time.sleep(0.65)
    path = pathlib.Path(work) / "win.json"
    initial = json.dumps(
        {
            "format": 1,
            "library": {
                "Exposure": {
                    "dial": {"scanCode": "0x10"},
                    "nudgeUp": {"scanCode": "0x1b", "modifiers": ["Combo"]},
                }
            },
            "commandKeys": [
                {
                    "scope": "library",
                    "title": "Test rating",
                    "chord": {"scanCode": "0x10"},
                    "action": {
                        "macro": [
                            {
                                "action": {"command": "rating", "argument": "4"},
                                "delay": 1.0,
                            },
                            {"action": {"command": "rating", "argument": "5"}},
                        ]
                    },
                }
            ],
        }
    )
    path.write_text(initial)
    click(83, 687)
    click(345, 497)
    for ch in str(path):
        name = {"/": "slash", ".": "period", "_": "underscore", "-": "minus"}.get(
            ch, ch
        )
        if ch == "_":
            T.XTestFakeKeyEvent(
                x, X.XKeysymToKeycode(x, X.XStringToKeysym(b"Shift_L")), 1, 0
            )
        code = X.XKeysymToKeycode(x, X.XStringToKeysym(name.encode()))
        for b in [1, 0]:
            T.XTestFakeKeyEvent(x, code, b, 0)
        if ch == "_":
            T.XTestFakeKeyEvent(
                x, X.XKeysymToKeycode(x, X.XStringToKeysym(b"Shift_L")), 0, 0
            )
        X.XSync(x, 0)
        time.sleep(0.03)
    sync()
    click(620, 499)
    cfg = pathlib.Path(work) / "huefletch/rust-profile.json"
    assert not cfg.exists()
    assert path.read_text() == initial
    click(83, 568)
    click(562, 103)
    click(337, 193)

    def tap(n):
        key(n, True)
        key(n, False)

    tap("q")
    time.sleep(1.2)
    assert len(requests) == 2, requests
    click(658, 195)
    tap("q")
    time.sleep(1.3)
    print(requests)
    assert [r[3] for r in requests[2:]] == ["4 stars", "5 stars"], requests
    key("q", True)
    tap("Right")
    key("q", False)
    assert len(requests) == 5 and requests[-1][0] == "adjust" and requests[-1][1], (
        requests
    )
    key("Tab", True)
    tap("bracketright")
    key("Tab", False)
    assert len(requests) == 6 and requests[-1][0] == "adjust" and requests[-1][1], (
        requests
    )
    tap("q")
    tap("Escape")
    time.sleep(1.2)
    tap("q")
    assert len(requests) == 7 and requests[-1][3] == "4 stars", requests
    print("Practice, timed ratings, hold on same key, Tab nudge and Escape passed")


def case_mask(win):
    click(895, 36)
    time.sleep(0.65)
    click(925, 103)
    time.sleep(0.65)
    key("q", True)
    key("Right", True)
    key("Right", False)
    key("q", False)
    time.sleep(0.35)
    key("q", True)
    key("Right", True)
    key("Right", False)
    key("q", False)
    time.sleep(0.35)
    key("q", True)
    key("Right", True)
    key("Right", False)
    key("q", False)
    print(requests)
    assert [x[0] for x in requests] == ["ping", "query", "arm", "read", "edit", "edit"]
    assert requests[4][1] and abs(requests[4][2] - 0.15) < 1e-6
    assert requests[5][1] is False
    print(
        "Rust app through both sockets, masked slider, simulated mask change and edit suppression passed"
    )


def case_menu(win):
    import json

    click(679, 568)
    time.sleep(0.5)
    click(651, 250)
    time.sleep(0.4)
    subprocess.run(["import", "-window", "root", str(shots) + "/menu-choice.png"])
    click(528, 362)
    time.sleep(0.3)
    click(667, 577)
    time.sleep(0.4)
    cfg = pathlib.Path(work) / "huefletch" / "rust-profile.json"
    assert cfg.exists(), str(cfg)
    profile = json.loads(cfg.read_text())
    assert profile["menus"]["Develop"][0] == "+", profile["menus"]
    key("space", True)
    key("space", False)
    time.sleep(0.4)
    key("1", True)
    key("1", False)
    time.sleep(0.4)
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    print(
        "Exposure adjustment",
        attrs.get("{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"),
    )
    assert (
        attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"] == "+0.05"
    )
    print("Remapped quick menu, radial shortcut and XMP export passed")


def case_midi(win):
    click(895, 36)
    time.sleep(0.65)
    click(925, 103)
    time.sleep(0.65)
    click(76, 597)
    click(477, 425)
    click(414, 570)
    click(485, 461)
    click(577, 567)
    click(417, 570)
    click(577, 572)
    click(321, 570)
    time.sleep(0.4)
    subprocess.run(["import", "-window", "root", str(shots) + "/midi-practice.png"])
    assert [x[0] for x in requests] == ["ping", "query", "arm", "read"], requests
    click(436, 190)
    time.sleep(1.0)
    subprocess.run(["import", "-window", "root", str(shots) + "/midi-device.png"])
    assert app.poll() is None
    assert [x[0] for x in requests] == ["ping", "query", "arm", "read"], requests
    click(82, 106)
    key("Right", True)
    key("Right", False)
    time.sleep(0.7)
    assert [x[0] for x in requests] == ["ping", "query", "arm", "read", "edit"], (
        requests
    )
    assert abs(requests[-1][2] - 0.15) < 1e-6, requests
    print(
        "Controller learning and practice sent no requests in a linked session. Missing input handled, editor target and step preserved."
    )


def case_mixpad(win):
    click(895, 36)
    time.sleep(0.65)

    click(696, 32)
    click(808, 143)
    click(917, 241)
    time.sleep(0.6)
    assert requests[-1][2].get("group") == "Hue" and requests[-1][1], requests
    click(521, 384)
    T.XTestFakeMotionEvent(x, 0, 300, 520, 0)
    sync()
    T.XTestFakeButtonEvent(x, 1, 1, 0)
    sync()
    for i in [1, 2, 3, 4]:
        T.XTestFakeMotionEvent(x, 0, 300 + 4 * i, 520, 0)
        sync()
    assert len(requests) == 3, requests
    T.XTestFakeButtonEvent(x, 1, 0, 0)
    sync()
    time.sleep(0.55)
    print(requests)
    assert len(requests) == 4 and requests[-1][0] == "edit" and requests[-1][1]
    assert requests[-1][2]["z"] == 4, requests
    click(313, 331)
    for b in [1, 0]:
        T.XTestFakeButtonEvent(x, 4, b, 0)
        sync()
    assert len(requests) == 4
    print("Hue drag confirmed once, axis change disarmed mixer")


def case_nudge(win):
    import json

    click(80, 568)
    click(593, 194)
    click(912, 305)
    click(783, 190)
    cfg = json.loads((pathlib.Path(work) / "huefletch/rust-profile.json").read_text())
    assert cfg["increase"]["Exposure"] == "]", cfg
    click(83, 108)
    key("bracketright", True)
    key("bracketright", False)
    key("bracketright", True)
    key("bracketright", False)
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    print(
        "Exported",
        attrs.get("{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"),
    )
    assert (
        attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"] == "+0.10"
    )
    assert not any(k.endswith("Contrast2012") for k in attrs)
    print("Assigned nudge, two taps and XMP check passed")


def case_preset(win):
    click(895, 36)
    time.sleep(0.65)
    click(80, 317)
    click(930, 103)
    time.sleep(0.6)

    assert requests[-1][2].get("op") == "read" and requests[-1][1]
    click(282, 462)
    time.sleep(0.6)
    click(467, 501)
    time.sleep(0.3)
    click(318, 532)
    time.sleep(0.4)
    click(646, 497)
    time.sleep(0.4)
    click(546, 498)
    time.sleep(0.5)

    assert requests[-2][2].get("action") == "apply" and requests[-2][1], requests
    data = pathlib.Path(work) / "huefletch" / "rust-studio.json"
    assert json.loads(data.read_text())["pins"][0]["id"] == "preset-1"
    click(300, 611)
    click(490, 613)
    assert len(requests) == 7
    click(226, 572)
    click(490, 613)
    time.sleep(0.55)
    assert (
        len(requests) == 9 and requests[-2][1] and requests[-2][2]["action"] == "amount"
    )
    value = requests[-2][2]["value"]
    assert requests[-2][2]["previous"] == 50 and value > 50
    assert (
        json.loads(requests[-1][3].split("/", 1)[1])["PresetAmount"]["value"] == value
    )
    print(
        "Pinned and applied preset then verified confirmation and readback from 50 to",
        value,
    )


def case_profile(win):
    import json

    click(574, 570)
    time.sleep(0.4)
    click(565, 286)
    click(606, 531)
    time.sleep(0.4)
    cfg = pathlib.Path(work) / "huefletch" / "rust-profile.json"
    assert cfg.exists(), str(cfg)
    profile = json.loads(cfg.read_text())
    assert profile["custom"][:2] == ["Contrast", "Exposure"], profile
    key("space", True)
    key("space", False)
    time.sleep(0.4)
    key("3", True)
    key("3", False)
    time.sleep(0.4)
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    print(
        "Contrast adjustment",
        attrs.get("{http://ns.adobe.com/camera-raw-settings/1.0/}Contrast2012"),
    )
    assert attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Contrast2012"] == "+1"
    print("Saved custom order, radial shortcut and XMP export passed")


def case_recipe(win):
    click(895, 36)
    time.sleep(0.65)
    click(693, 32)
    click(434, 144)
    click(901, 244)
    time.sleep(0.5)
    assert requests[-1][2].get("group") == "Recipe" and requests[-1][1], requests
    click(414, 513)
    assert len(requests) == 3
    click(226, 476)
    click(430, 514)
    time.sleep(0.5)
    print(requests)
    assert requests[-1][0] == "edit" and requests[-1][1]
    assert requests[-1][2]["values"] == {"local_Exposure": 0.3}
    print("Mask recipe applied once after selection confirmation")


def case_recover(win):
    def tap(name):
        key(name, True)
        key(name, False)

    click(910, 35)
    assert fp.exists()
    click(75, 687)
    txt = screen("safe")
    assert "safe mode" in txt and "resume normally" in txt, txt
    click(277, 242)
    assert not fp.exists()
    txt = screen("resumed")
    assert "resumed" in txt, txt
    print("Recovered from stale session without connecting or changing profiles.")


def case_reset(win):
    T.XTestFakeMotionEvent(x, 0, 524, 249, 0)
    sync()
    key("q", True)
    T.XTestFakeButtonEvent(x, 1, 1, 0)
    sync()
    T.XTestFakeMotionEvent(x, 0, 536, 249, 0)
    sync()
    T.XTestFakeButtonEvent(x, 1, 0, 0)
    sync()
    for b in [1, 0]:
        T.XTestFakeButtonEvent(x, 2, b, 0)
        sync()
    key("q", False)
    key("w", True)
    key("Shift_L", True)
    key("Right", True)
    key("Right", False)
    key("Shift_L", False)
    key("w", False)
    subprocess.run(["import", "-window", "root", str(shots) + "/drag.png"])
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    print(
        "Exported",
        attrs.get("{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"),
    )
    assert (
        attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"] == "+0.00"
    )
    assert (
        attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Contrast2012"] == "+5"
    ), attrs
    print("Keyboard, wheel and XMP check passed")


def case_rowexport(win):
    root = int(win.group(1), 16)
    click(234, 191)
    time.sleep(0.5)
    click(234, 305)
    time.sleep(0.65)
    print(tree())
    assert tree().count("542x112") == 2
    focus(child("Highlights"))
    key("Right", True)
    key("Right", False)
    key("q", True)
    key("Right", True)
    key("Right", False)
    key("q", False)
    focus(child("Exposure"))
    T.XTestFakeMotionEvent(x, 0, 707, 234, 0)
    sync()
    for b in [1, 0]:
        T.XTestFakeButtonEvent(x, 4, b, 0)
        sync()
    shot("detached")
    focus(root)
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    ns = "{http://ns.adobe.com/camera-raw-settings/1.0/}"
    assert (
        attrs[ns + "Exposure2012"] == "+0.10" and attrs[ns + "Highlights2012"] == "+2"
    ), attrs
    assert ns + "Contrast2012" not in attrs
    print("Single-window arrow keys, wheel and keyboard target isolation passed")


def case_rowfocus(win):
    click(895, 36)
    time.sleep(0.65)
    click(925, 103)
    time.sleep(0.65)
    root = int(win.group(1), 16)
    click(234, 191)
    time.sleep(0.7)
    focus(child("Exposure"))

    def burst():
        code = X.XKeysymToKeycode(x, X.XStringToKeysym(b"Right"))
        for pressed in [1, 0, 1, 0]:
            T.XTestFakeKeyEvent(x, code, pressed, 0)
        X.XSync(x, 0)

    burst()
    time.sleep(0.9)
    print(requests)
    assert len(requests) == 6 and abs(requests[5][2] - 0.20) < 1e-6
    burst()
    time.sleep(0.075)
    X.XSetInputFocus(x, root, 1, 0)
    X.XSync(x, 0)
    time.sleep(0.09)
    focus(child("Exposure"))
    time.sleep(0.6)
    print(requests)
    assert len(requests) == 7 and abs(requests[-1][2] - 0.25) < 1e-6
    print(
        "Delayed second adjustment reached the same window and was discarded after focus left and returned"
    )


def case_session(win):
    click(78, 688)
    click(318, 618)
    for k in str(fp):
        k = {"/": "slash", "_": "underscore"}.get(k, k)
        if k == "underscore":
            key("Shift_L", True)
        code = X.XKeysymToKeycode(x, X.XStringToKeysym(k.encode()))
        for state in [1, 0]:
            T.XTestFakeKeyEvent(x, code, state, 0)
        X.XSync(x, 0)
        time.sleep(0.012)
        if k == "underscore":
            key("Shift_L", False)
    sync()
    click(896, 31)
    assert not requests
    fp.chmod(0o600)
    click(268, 458)
    click(82, 105)
    click(895, 36)
    time.sleep(0.65)
    click(925, 103)
    time.sleep(0.65)
    key("Right", True)
    key("Right", False)
    time.sleep(0.35)
    key("Right", True)
    key("Right", False)
    time.sleep(0.35)
    key("Right", True)
    key("Right", False)
    print(requests)
    assert [x[0] for x in requests] == ["ping", "query", "arm", "read", "edit", "edit"]
    assert requests[4][1] and abs(requests[4][2] - 0.15) < 1e-6
    assert requests[5][1] is False
    print(
        "Rust app through both sockets, simulated selection change and edit suppression passed"
    )
    click(907, 30)
    root = pathlib.Path(work) / "huefletch"
    assert (
        not (root / "bridge-token").exists()
        and not (root / "rust-live-session").exists()
    )
    assert (root / "rust-profile.json").exists()
    for f in root.rglob("*"):
        if f.is_file():
            assert (
                str(fp).encode() not in f.read_bytes()
                and token.encode() not in f.read_bytes()
            )
    print(
        "Temporary token permissions checked, connected and disconnected without persisting token or path."
    )


def case_setupdelete(win):
    global app
    import json

    base = pathlib.Path(work) / "huefletch"
    click(233, 190)
    time.sleep(0.4)
    click(682, 34)
    click(311, 226)
    for char in "test":
        key(char, True)
        key(char, False)
    click(535, 228)
    bank = base / "rust-setups.json"
    assert len(json.loads(bank.read_text())["named"]) == 1
    click(84, 137)
    click(676, 33)
    click(936, 356)
    time.sleep(0.4)
    active = base / "rust-profile.json"
    before = active.read_bytes()
    assert json.loads(before)["previous_setup"]["view"]["index"] == 1
    click(676, 33)
    click(856, 439)
    assert len(json.loads(bank.read_text())["named"]) == 1
    click(935, 438)
    assert json.loads(bank.read_text())["named"] == {}
    assert before == active.read_bytes()
    click(85, 687)
    click(381, 456)
    out = list((base / "Exports").glob("*.json"))
    assert len(out) == 1, out
    exported = json.loads(out[0].read_bytes())
    assert "previous_setup" not in exported and exported["view"]["detached"] == {"0": 1}
    app.terminate()
    app.wait(5)
    app = subprocess.Popen([binary, "--safe-mode"], env=env)
    time.sleep(2)
    t = subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)
    assert "542x112" not in t and "1010x754" in t, t
    assert active.read_bytes() == before
    print(
        "Confirmed deletion left current setup intact, export omitted rollback history, safe mode started docked"
    )


def case_setupguard(win):
    click(895, 36)
    time.sleep(0.65)
    click(925, 103)
    time.sleep(0.65)
    root = int(win.group(1), 16)
    click(236, 191)
    time.sleep(0.4)
    focus(root)
    click(770, 32)
    click(291, 227)
    for char in "test":
        key(char, True)
        key(char, False)
    click(539, 229)
    time.sleep(0.5)
    click(938, 355)
    time.sleep(0.6)
    focus(child("Exposure"))
    key("Right", True)
    key("Right", False)
    time.sleep(0.5)
    assert len(requests) == 4, requests
    focus(root)
    click(916, 104)
    time.sleep(0.55)
    focus(child("Exposure"))
    key("Right", True)
    key("Right", False)
    time.sleep(0.5)
    assert [t[0] for t in requests] == [
        "ping",
        "query",
        "arm",
        "read",
        "arm",
        "read",
        "edit",
    ], requests
    assert abs(requests[-1][2] - 0.15) < 1e-6
    print("Setup switch blocked detached edits until a new link was established")


def case_six(win):
    root = int(win.group(1), 16)
    names = ["Exposure", "Contrast", "Highlights", "Shadows", "Whites", "Blacks"]
    for i, name in enumerate(names):
        focus(root)
        click(235, 191 + 54 * i)
        time.sleep(0.3)
        win = child(name)
        X.XMoveWindow(x, win, 1030, 6 + 123 * i)
        sync()
    assert tree().count("542x112") == 6
    for i, name in enumerate(names):
        focus(child(name))
        arrow = "Right" if i % 2 == 0 else "Left"
        key(arrow, True)
        key(arrow, False)
    shot("workspace")
    focus(root)
    click(88, 627)
    click(604, 193)
    time.sleep(0.4)
    assert "542x112" not in tree()
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    ns = "{http://ns.adobe.com/camera-raw-settings/1.0/}"
    values = [attrs[ns + name + "2012"] for name in names]
    assert values == ["+0.05", "-1", "+1", "-1", "+1", "-1"], values
    print("All six independent sliders exported the expected adjustments", values)


def case_slots(win):
    global app
    import json

    click(492, 569)
    time.sleep(0.4)
    click(425, 439)
    time.sleep(0.4)
    click(568, 570)
    time.sleep(0.4)
    click(571, 288)
    click(612, 532)
    time.sleep(0.4)
    cfg = json.loads(path.read_text())
    assert cfg["extra"][1][:2] == ["Highlights", "Exposure"], cfg
    assert cfg["custom"] == basic["custom"] and cfg["keys"] == basic["keys"]
    app.terminate()
    app.wait(5)
    app = subprocess.Popen([binary], env=env)
    for i in range(30):
        windows = subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)
        win = re.search(r'(0x[0-9a-f]+) "Huefletch".*1010x754', windows)
        if win:
            break
        time.sleep(0.2)
    assert win, windows
    time.sleep(1.3)
    X.XSetInputFocus(x, int(win.group(1), 16), 1, 0)
    sync()
    time.sleep(0.5)
    import json

    assert cfg["view"]["slot"] == 2 and cfg["view"]["custom"]
    key("Right", True)
    key("Right", False)
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    assert (
        attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Highlights2012"] == "+1"
    ), attrs
    print(
        "Alpha 1 profile preserved, layout 3 reordered, app restarted, Highlights +1 verified"
    )


def case_studiobook(win):
    import json

    click(605, 31)
    click(441, 146)
    click(305, 555)
    for c1 in "face":
        key(c1, True)
        key(c1, False)
    click(472, 557)
    time.sleep(0.3)
    data = pathlib.Path(work) / "huefletch" / "rust-studio.json"
    book = json.loads(data.read_text())
    assert book["recipes"][0]["name"] == "face" and book["recipes"][0]["values"] == {
        "local_Exposure": 0.3
    }, book
    click(594, 144)
    click(330, 309)
    click(732, 145)
    time.sleep(0.4)
    subprocess.run(["import", "-window", "root", str(shots) + "/studio-files.png"])
    click(389, 338)
    time.sleep(0.4)
    out = list(data.parent.rglob("Exports/*.json"))
    assert len(out) == 1, out
    saved = json.loads(out[0].read_text())
    assert (
        saved["shortcuts"] == {"G": "viewGrid"} and saved["recipes"] == book["recipes"]
    )
    click(520, 338)
    assert json.loads(data.read_text()) == book
    print("Offline named recipe, action key export and undo passed")


def case_system(win):
    import json

    def tap(name):
        key(name, True)
        key(name, False)

    click(85, 565)
    click(672, 101)
    click(225, 562)
    click(265, 164)
    profile = json.loads(
        (pathlib.Path(work) / "huefletch/rust-profile.json").read_text()
    )
    assert not profile["shortcuts"]["middle_reset"]
    click(560, 101)
    key("Tab", True)
    tap("h")
    key("Tab", False)
    txt = screen("reference")
    assert "reference" in txt and "filter" in txt, txt
    tap("Escape")
    tap("grave")
    txt = screen("palette")
    assert "add tools" in txt, txt
    tap("Escape")
    key("Control_L", True)
    tap("Escape")
    key("Control_L", False)
    txt = screen("pause")
    assert "resume practice" in txt, txt
    print("Saved gesture preferences, combo reference, palette and pause passed")


def case_winimport(win):
    import json

    path = pathlib.Path(work) / "win.json"
    initial = json.dumps(
        {
            "format": 1,
            "develop": {
                "Exposure": {
                    "dial": {"scanCode": "0x23"},
                    "normalStep": 0.2,
                    "nudgeUp": {"scanCode": "0x1B"},
                },
                "Contrast": {"dial": {"scanCode": "0x11", "modifiers": ["Combo"]}},
            },
        }
    )
    path.write_text(initial)
    click(83, 687)
    click(345, 497)
    for ch in str(path):
        name = {"/": "slash", ".": "period", "_": "underscore", "-": "minus"}.get(
            ch, ch
        )
        if ch == "_":
            T.XTestFakeKeyEvent(
                x, X.XKeysymToKeycode(x, X.XStringToKeysym(b"Shift_L")), 1, 0
            )
        code = X.XKeysymToKeycode(x, X.XStringToKeysym(name.encode()))
        for b in [1, 0]:
            T.XTestFakeKeyEvent(x, code, b, 0)
        if ch == "_":
            T.XTestFakeKeyEvent(
                x, X.XKeysymToKeycode(x, X.XStringToKeysym(b"Shift_L")), 0, 0
            )
        X.XSync(x, 0)
        time.sleep(0.03)
    sync()
    click(620, 499)
    cfg = pathlib.Path(work) / "huefletch/rust-profile.json"
    assert not cfg.exists()
    assert path.read_text() == initial
    click(273, 459)
    data = json.loads(cfg.read_text())
    assert data["keys"] == {"Exposure": "H"}, data
    assert data["steps"]["Exposure"] == [0.2, 0.33]
    assert data["increase"]["Exposure"] == "]"
    click(83, 108)
    key("bracketright", True)
    key("bracketright", False)
    key("h", True)
    key("Right", True)
    key("Right", False)
    key("h", False)
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    attrs = (
        ET.parse(files[0])
        .find(".//{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description")
        .attrib
    )
    print(
        "Exported",
        attrs.get("{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"),
    )
    assert (
        attrs["{http://ns.adobe.com/camera-raw-settings/1.0/}Exposure2012"] == "+0.40"
    )
    assert not any(k.endswith("Contrast2012") for k in attrs)
    print("Windows profile, custom step and XMP check passed")


def case_workspace(win):
    def tap(name):
        key(name, True)
        key(name, False)

    tap("F6")
    tap("F7")
    key("Alt_L", True)
    tap("1")
    key("Alt_L", False)
    key("Control_L", True)
    key("Shift_L", True)
    tap("e")
    key("Shift_L", False)
    key("Control_L", False)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1
    assert 'Contrast2012="+1"' in files[0].read_text()
    print("Workspace key selection and nudge, Alt+1 and Ctrl+Shift+E passed")


def case_pad(win):
    def stroke(start, *points):
        T.XTestFakeMotionEvent(x, 0, *start, 0)
        sync()
        T.XTestFakeButtonEvent(x, 1, 1, 0)
        sync()
        for point in points:
            T.XTestFakeMotionEvent(x, 0, *point, 0)
            sync()
        T.XTestFakeButtonEvent(x, 1, 0, 0)
        sync()

    click(490, 538)
    stroke((500, 335), (559, 394))  # Ambiguous physical diagonal
    stroke((930, 300), (930, 370))  # Exposure -> Highlights
    stroke((500, 335), (447, 335), (447, 415))  # -2, locked horizontally
    stroke((500, 224), (580, 224))  # +1 precision
    click(88, 627)
    click(604, 193)
    files = list(pathlib.Path(work).rglob("*.xmp"))
    assert len(files) == 1, files
    content = files[0].read_text()
    assert 'Highlights2012="-1"' in content, content
    assert all(
        k + "2012=" not in content
        for k in ["Exposure", "Contrast", "Shadows", "Whites", "Blacks"]
    ), content
    print("Pad selection, axis lock, precision and XMP passed")


app = subprocess.Popen([binary], env=env)
try:
    for i in range(50):
        window = re.search(r'(0x[0-9a-f]+) "Huefletch".*1010x754', tree())
        if window:
            break
        time.sleep(0.2)
    assert window, tree()
    time.sleep(1.3)
    focus(int(window.group(1), 16))
    time.sleep(0.5)
    globals()["case_" + case](window)
    assert app.poll() is None, "app exited during scenario"
finally:
    app.terminate()
    app.wait(5)
    if case in HOSTS:
        peer.join(3)
        if server_errors:
            raise server_errors[0]
        assert not peer.is_alive(), "adapter did not finish"
