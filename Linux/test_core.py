import json
import socket
import tempfile
from pathlib import Path
from threading import Event, Thread
import unittest
import xml.etree.ElementTree as ET
from core import Bridge, FIELDS, preset, read_json, save_profile


class Presets(unittest.TestCase):
    def test_xmp_has_only_selected_fields_and_preserves_unicode(self):
        doc = ET.fromstring(preset("Café & snow", {"Exposure": -0.55, "Clarity": 30}))
        crs = "{http://ns.adobe.com/camera-raw-settings/1.0/}"
        desc = doc[0][0]
        self.assertEqual(desc.get(crs+"Exposure2012"), "-0.55")
        self.assertEqual(desc.get(crs+"Clarity2012"), "+30")
        self.assertNotIn(crs+"Shadows2012",desc.attrib)
        self.assertEqual(desc[0][0][0].text, "Café & snow")
        self.assertRegex(desc.get(crs+"UUID"), r"^[0-9A-F]{32}$")

    def test_out_of_range_and_unrecognized_data(self):
        for values in [{}, {"Invalid":1}, {"Exposure":5.01}, {"Whites":1.5},
                       {"Blacks":True}, {"Dehaze":float("nan")}, {"Texture":-101}]:
            with self.subTest(values=values), self.assertRaises(ValueError):
                preset("test", values)
        with self.assertRaises(ValueError):
            preset("", dict.fromkeys(FIELDS,0))

    def test_malformed_input_does_not_overflow(self):
        for raw in ['{"x":1e999}', '{"x":NaN}', '['*1500 + ']'*1500]:
            with self.assertRaises(ValueError):
                read_json(raw)
        with self.assertRaises(ValueError):
            preset("Overflow", {"Exposure": 10**400})

    def test_private_profile(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d)/"studio.json"
            save_profile(path, {"schema":1})
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)
            self.assertEqual(json.loads(path.read_text()), {"schema":1})


class BridgeTests(unittest.TestCase):
    def test_no_connection_without_explicit_pairing(self):
        client = Bridge([])
        with self.assertRaisesRegex(ValueError, "Setup"):
            client.request({"kind":"query", "name":"presets"})
        client.token = 'a'*64
        with self.assertRaisesRegex(ValueError, "Unsupported"):
            client.request({"kind":"command", "name":"unknown"})

    def test_shutdown_interrupts_a_waiting_edit_and_never_replays_it(self):
        with socket.socket() as commands, socket.socket() as replies:
            for sock in commands, replies:
                sock.settimeout(3)
                sock.bind(("127.0.0.1", 0))
                sock.listen(1)
            client = Bridge([], (commands.getsockname()[1], replies.getsockname()[1]))
            client.token = "a"*64
            done = Event()
            failures = []

            def edit():
                try:
                    client.request(dict(kind="command", name="studio", argument='{"op":"edit"}'))
                except ValueError as error:
                    failures.append(str(error))
                finally:
                    done.set()

            worker = Thread(target=edit, daemon=True)
            worker.start()
            with replies.accept()[0] as reply, commands.accept()[0] as stream:
                stream.settimeout(2)
                self.assertIn(b'"studio"', stream.recv(4096))
                client.interrupt()
                client.interrupt()
                self.assertTrue(done.wait(1))
                self.assertEqual(stream.recv(1), b"")
                self.assertEqual(len(failures), 1)
                with self.assertRaisesRegex(ValueError, "closed"):
                    client.request({"kind": "query", "name": "presets"})
            worker.join(1)
            self.assertIsNone(client.reader)
            self.assertIsNone(client.writer)

    def test_malformed_replies_cannot_confirm_an_edit(self):
        for body in (dict(kind="ack", accepted=True, message=[]),
                     dict(kind="ack", accepted="true", message="ok"),
                     dict(kind="result", items=[])):
            with self.subTest(body=body):
                client = Bridge(["filterPicked"])
                client.token = "a"*64
                client.writer, commands = socket.socketpair()
                client.reader, replies = socket.socketpair()
                with commands, replies, client.writer, client.reader:
                    replies.sendall(json.dumps(dict(version=5, id=client.seq+1, **body)).encode()+b"\n")
                    with self.assertRaisesRegex(ValueError, "No confirmed reply"):
                        client.request(dict(kind="command", name="filterPicked"))
                    self.assertIsNone(client.writer)
                    self.assertIsNone(client.reader)

    def test_split_replies_context_and_disconnect(self):
        with socket.socket() as out, socket.socket() as back, tempfile.TemporaryDirectory() as d:
            for s in [out, back]:
                s.settimeout(4)
                s.bind(("127.0.0.1", 0))
                s.listen(1)
            received=[]
            def host():
                with back.accept()[0] as reply, out.accept()[0] as stream, stream.makefile('rb') as data:
                    for i in range(2):
                        request = json.loads(data.readline())
                        received.append(request)
                        if i == 0:
                            reply.sendall(b'{"version":5,"kind":"event"}\n{"version":5,"kind":"ack","id":-1}\n')
                            line=json.dumps(dict(version=5,kind="result",id=request["id"],items=[])).encode()
                            reply.sendall(line[:9])
                            reply.sendall(line[9:]+b'\n')
            token = Path(d)/'token'
            client = Bridge(["filterPicked"],(out.getsockname()[1],back.getsockname()[1]))
            token.write_text("bad")
            with self.assertRaises(ValueError):
                client.pair(token)
            token.write_text("A"*64+"\n")
            client.pair(token)
            t = Thread(target=host,daemon=True)
            t.start()
            self.assertEqual(client.request(dict(kind='query',name='presets')), {"items":[]})
            with self.assertRaisesRegex(ValueError,"No confirmed reply"):
                client.request(dict(kind="command", name="filterPicked"))
            t.join(4)
            self.assertEqual(len(received),2)
            self.assertEqual(received[0]["token"],"a"*64)
            self.assertEqual(received[1]["version"],5)
            self.assertIsNone(client.writer)


if __name__ == "__main__":
    unittest.main()
