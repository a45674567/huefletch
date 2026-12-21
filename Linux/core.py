"""Linux Studio file handling and the Lightroom Classic protocol 5 client."""
import json
import math
import os
import re
import secrets
import socket
import tempfile
import threading
import time
import uuid
import xml.etree.ElementTree as ET
from pathlib import Path

# Only explicitly included controls are written. Never replace an image's sidecar.
FIELDS = {
    "Exposure": "Exposure2012", "Contrast": "Contrast2012",
    "Highlights": "Highlights2012", "Shadows": "Shadows2012",
    "Whites": "Whites2012", "Blacks": "Blacks2012",
    "Texture": "Texture", "Clarity": "Clarity2012", "Dehaze": "Dehaze",
    "Vibrance": "Vibrance", "Saturation": "Saturation",
}


def preset(name, values):
    if not isinstance(name, str) or not name.strip() or len(name) > 80 or not name.isprintable():
        raise ValueError("Enter a preset name of 1 to 80 characters.")
    if not isinstance(values, dict) or not values or not values.keys() <= FIELDS.keys():
        raise ValueError("Choose at least one supported adjustment.")
    root = ET.Element("x:xmpmeta", {"xmlns:x": "adobe:ns:meta/"})
    rdf = ET.SubElement(root, "rdf:RDF", {"xmlns:rdf": "http://www.w3.org/1999/02/22-rdf-syntax-ns#"})
    desc = ET.SubElement(rdf, "rdf:Description", {
        "rdf:about": "", "xmlns:crs": "http://ns.adobe.com/camera-raw-settings/1.0/",
        "crs:PresetType": "Normal", "crs:UUID": uuid.uuid4().hex.upper(),
        "crs:Version": "15.0", "crs:ProcessVersion": "11.0", "crs:HasSettings": "True",
        "crs:SupportsColor": "True", "crs:SupportsMonochrome": "True",
    })
    for key, value in values.items():
        exposure = key == "Exposure"
        if (type(value) not in (int, float) or abs(value) > (5 if exposure else 100)
                or not math.isfinite(value) or (not exposure and int(value) != value)):
            raise ValueError(f"Invalid {key} value.")
        desc.set("crs:" + FIELDS[key], f"{value:+.2f}" if exposure else f"{int(value):+d}")
    for key, text in [("Name", name.strip()), ("Group", "Huefletch")]:
        alt = ET.SubElement(ET.SubElement(desc, "crs:" + key), "rdf:Alt")
        ET.SubElement(alt, "rdf:li", {"xml:lang": "x-default"}).text = text
    return ET.tostring(root, encoding="utf-8", xml_declaration=True)


def read_json(data):
    """Reject non-finite numbers, including exponents that overflow to infinity."""
    def finite(value):
        number = float(value)
        if not math.isfinite(number):
            raise ValueError("Invalid number.")
        return number
    try:
        value = json.loads(data, parse_float=finite, parse_constant=finite)
        pending = [(value, 0)]
        while pending:
            item, depth = pending.pop()
            if depth > 64:
                raise ValueError("Too many nested values.")
            if isinstance(item, (dict, list)):
                children = item.values() if isinstance(item, dict) else item
                pending.extend((child, depth + 1) for child in children)
            elif isinstance(item, int) and abs(item) > 1.7976931348623157e308:
                raise ValueError("Invalid number.")
        return value
    except RecursionError as exc:
        raise ValueError("Too many nested values.") from exc


def read_profile(path):
    data = read_json(limited_read(path, 500_000))
    if not isinstance(data, dict):
        raise ValueError("Invalid profile.")
    return data


def save_profile(path, profile):
    if not isinstance(profile, dict):
        raise ValueError("Invalid profile.")
    data = json.dumps(profile, allow_nan=False).encode()
    if len(data) > 500_000:
        raise ValueError("Profile too large.")
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        try:
            f.write(data)
            f.close()
            os.replace(f.name, path)
        finally:
            Path(f.name).unlink(missing_ok=True)


def limited_read(path, limit):
    if not path.is_file():
        raise ValueError("Choose a regular file.")
    with path.open("rb") as f:
        data = f.read(limit + 1)
    if len(data) > limit:
        raise ValueError("File too large.")
    return data


class Bridge:
    """One serialized request at a time. A lost reply must never replay a photo edit."""
    def __init__(self, actions, ports=(50650, 50651)):
        self.actions = frozenset(actions)
        self.ports = ports
        self.token = None
        self.seq = secrets.randbelow(1000000)
        self._gate = threading.Lock()
        self._stopped = threading.Event()
        self.writer = self.reader = None
        self.buffer = b""

    def interrupt(self):
        """Called by the UI. Wake blocked I/O without waiting for the worker."""
        self._stopped.set()
        with self._gate:
            sockets = self.writer, self.reader
        for sock in sockets:
            if sock is not None:
                try:
                    sock.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass  # Already closed by the worker.

    def _connect(self, name, port):
        sock = socket.create_connection(("127.0.0.1", port), timeout=3)
        with self._gate:
            if self._stopped.is_set():
                sock.close()
                raise ConnectionAbortedError()
            setattr(self, name, sock)

    def close(self):
        with self._gate:
            sockets = self.writer, self.reader
            self.writer = self.reader = None
        for sock in sockets:
            if sock is not None:
                sock.close()
        self.buffer = b""

    def pair(self, path):
        token = limited_read(path, 128).strip().lower()
        if not re.fullmatch(b"[0-9a-f]{64}", token):
            raise ValueError("Select the host's Huefletch bridge-token file.")
        self.close()
        self.token = token.decode("ascii")

    def request(self, message):
        if self._stopped.is_set():
            raise ValueError("Studio closed.")
        if not self.token:
            raise ValueError("Open Setup and choose the host bridge token first.")
        kind, name = message.get("kind"), message.get("name")
        if not isinstance(name, str):
            raise ValueError("Invalid operation.")
        arg = message.get("argument")
        if kind == "command" and name == "studio":
            if not isinstance(arg, str) or not 1 <= len(arg.encode()) <= 4096:
                raise ValueError("Invalid Studio command.")
        elif arg is not None or not ((kind == "query" and name == "presets") or
                                     (kind == "command" and name in self.actions)):
            raise ValueError("Unsupported Lightroom action.")
        self.seq += 1
        wire = dict(version=5, id=self.seq, token=self.token, kind=kind, name=name)
        if arg is not None:
            wire["argument"] = arg
        try:
            if not self.writer:
                self._connect("reader", self.ports[1])
                self._connect("writer", self.ports[0])
            if self._stopped.is_set():
                raise ConnectionAbortedError()
            self.writer.sendall(json.dumps(wire, separators=(",", ":")).encode() + b"\n")
            deadline = time.monotonic() + 5
            while not self._stopped.is_set() and time.monotonic() < deadline:
                if b"\n" not in self.buffer:
                    self.reader.settimeout(max(0.01, deadline - time.monotonic()))
                    block = self.reader.recv(32768)
                    if not block:
                        raise ConnectionError()
                    self.buffer += block
                    if len(self.buffer) > 262144 and b"\n" not in self.buffer[:262145]:
                        raise ValueError("Lightroom reply too large.")
                    continue
                line, self.buffer = self.buffer.split(b"\n", 1)
                if len(line) > 262144:
                    raise ValueError("Lightroom reply too large.")
                reply = read_json(line)
                if not isinstance(reply, dict) or reply.get("version") != 5:
                    raise ValueError("Unsupported Lightroom bridge version.")
                if reply.get("id") != self.seq or reply.get("kind") not in ("ack", "result"):
                    continue
                if reply["kind"] == "ack":
                    if not isinstance(reply.get("accepted"), bool) or not isinstance(reply.get("message"), str):
                        raise ValueError("Malformed Lightroom acknowledgement.")
                    if not reply["accepted"]:
                        self.close()
                        return {"error": reply["message"] or "Lightroom rejected the request."}
                    return {"message": reply["message"], "accepted": True}
                if kind != "query" or not isinstance(reply.get("items"), list):
                    raise ValueError("Unexpected Lightroom result.")
                for item in reply["items"]:
                    if not isinstance(item, dict) or not all(isinstance(item.get(key), str)
                                                             for key in ("id", "name", "group")):
                        raise ValueError("Malformed Lightroom preset list.")
                result = {"items": reply["items"]}
                if reply.get("truncated") is True:
                    result["truncated"] = True
                return result
            raise TimeoutError()
        except (ValueError, OSError) as exc:
            self.close()
            raise ValueError("No confirmed reply. Check the tunnel, Lightroom and the photo before retrying.") from exc
