//! One socket pair per session. A new connection never inherits queued requests.
use crate::{PORTS, PROTOCOL};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};
const MAX: usize = 1_048_576;
#[derive(Debug)]
pub enum Event {
    Connected,
    Message(Value),
    Closed(String),
}
pub struct Client {
    tx: SyncSender<(Instant, Value)>,
    rx: Receiver<Event>,
    stop: Arc<AtomicBool>,
    current: Arc<AtomicU64>,
}
impl Drop for Client {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
impl Client {
    pub fn connect(token: String) -> Self {
        Self::with_ports(token, PORTS)
    }
    fn with_ports(token: String, ports: (u16, u16)) -> Self {
        let (tx, commands) = mpsc::sync_channel(2);
        let (events, rx) = mpsc::sync_channel(32);
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let current = Arc::new(AtomicU64::new(0));
        let permit = current.clone();
        // A thread creation failure closes the receiver, like a stopped worker.
        let _ = thread::Builder::new()
            .name("lightroom-bridge".into())
            .spawn(move || {
                if let Err(e) = run(&token, ports, commands, &events, &cancel, &permit) {
                    let _ = events.send(Event::Closed(e.to_string()));
                }
            });
        Self {
            tx,
            rx,
            stop,
            current,
        }
    }
    /// Only one panel transaction may be in flight. Invalidate work still in
    /// the channel on unlink. Writes already sent require host verification.
    pub fn cancel_pending(&self) {
        self.current.store(0, Ordering::Release);
    }
    pub fn send(&self, request: Value) -> bool {
        let Some(id) = request["id"].as_u64().filter(|n| *n != 0) else {
            return false;
        };
        self.current.store(id, Ordering::Release);
        if self.tx.try_send((Instant::now(), request)).is_err() {
            self.cancel_pending();
            return false;
        }
        true
    }
    pub fn poll(&self) -> Option<Event> {
        match self.rx.try_recv() {
            Ok(e) => Some(e),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Event::Closed("Bridge stopped".into())),
        }
    }
}
fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}
fn encode(token: &str, mut req: Value) -> io::Result<Vec<u8>> {
    if token.len() != 64
        || !token.bytes().all(|x| x.is_ascii_hexdigit())
        || !req.is_object()
        || req["id"].as_u64().unwrap_or(0) == 0
    {
        return Err(invalid("Invalid bridge request"));
    }
    req["version"] = json!(PROTOCOL);
    req["token"] = json!(token);
    let mut bytes = serde_json::to_vec(&req)?;
    if bytes.len() > 16384 {
        return Err(invalid("Request too large"));
    }
    bytes.push(b'\n');
    Ok(bytes)
}
fn run(
    token: &str,
    ports: (u16, u16),
    commands: Receiver<(Instant, Value)>,
    events: &SyncSender<Event>,
    stop: &AtomicBool,
    current: &AtomicU64,
) -> io::Result<()> {
    let connect = |port| {
        TcpStream::connect_timeout(
            &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            Duration::from_secs(2),
        )
    };
    let mut input = connect(ports.1)?;
    let mut output = connect(ports.0)?;
    input.set_read_timeout(Some(Duration::from_millis(12)))?;
    output.set_write_timeout(Some(Duration::from_secs(1)))?;
    output.set_nodelay(true)?;
    if events.send(Event::Connected).is_err() {
        return Ok(());
    }
    let mut bytes = [0; 8192];
    let mut line = Vec::new();
    while !stop.load(Ordering::Acquire) {
        if let Ok((at, req)) = commands.try_recv() {
            let id = req["id"].as_u64().unwrap_or(0);
            if current.load(Ordering::Acquire) != id {
                continue;
            }
            if at.elapsed() > Duration::from_millis(500) {
                return Err(invalid("Stale command discarded"));
            }
            let wire = encode(token, req)?;
            if stop.load(Ordering::Acquire) {
                break;
            }
            if current.load(Ordering::Acquire) == id {
                output.write_all(&wire)?;
            }
        }
        match input.read(&mut bytes) {
            Ok(0) => return Err(invalid("Lightroom disconnected")),
            Ok(n) => {
                for &b in &bytes[..n] {
                    if b == b'\n' {
                        if line.is_empty() {
                            continue;
                        }
                        let msg: Value = serde_json::from_slice(&line)
                            .map_err(|_| invalid("Invalid bridge message"))?;
                        if msg["version"] != PROTOCOL {
                            return Err(invalid("Protocol 5 is required"));
                        }
                        if events.try_send(Event::Message(msg)).is_err() {
                            return Err(invalid("Bridge input queue full"));
                        }
                        line.clear()
                    } else if line.len() >= MAX {
                        return Err(invalid("Bridge response too large"));
                    } else {
                        line.push(b)
                    }
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    #[test]
    fn contract_and_wire_fixtures() {
        let spec: Value = serde_json::from_str(include_str!("../Shared/contract.json")).unwrap();
        assert_eq!(spec["requestPort"], PORTS.0);
        assert_eq!(spec["responsePort"], PORTS.1);
        assert_eq!(spec["protocolVersion"], PROTOCOL);
        let data: Value =
            serde_json::from_str(include_str!("../Shared/fixtures/protocol/requests.json"))
                .unwrap();
        for case in data["cases"].as_array().unwrap() {
            let mut req = case["request"].clone();
            if !req.is_object() || !case["line"].is_object() {
                continue;
            }
            req["id"] = case["wireId"].clone();
            let bytes = encode(case["line"]["token"].as_str().unwrap(), req).unwrap();
            assert_eq!(
                serde_json::from_slice::<Value>(&bytes).unwrap(),
                case["line"],
                "{}",
                case["id"]
            );
        }
    }
    #[test]
    fn fragmented_response_and_disconnect() {
        let bind = || TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let (a, b) = (bind(), bind());
        let pair = (
            a.local_addr().unwrap().port(),
            b.local_addr().unwrap().port(),
        );
        let c = Client::with_ports("a".repeat(64), pair);
        let req = a.accept().unwrap().0;
        let mut reply = b.accept().unwrap().0;
        let next = || c.rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert!(matches!(next(), Event::Connected));
        assert!(c.send(json!({"kind":"ping","id":1})));
        req.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut line = String::new();
        BufReader::new(req).read_line(&mut line).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap()["token"],
            "a".repeat(64)
        );
        for bytes in b"{\"version\":5,\"kind\":\"ack\",\"id\":1,\"accepted\":true}\n".chunks(5) {
            reply.write_all(bytes).unwrap()
        }
        assert!(matches!(next(),Event::Message(m) if m["accepted"]==true));
        drop(reply);
        assert!(matches!(next(), Event::Closed(_)));
    }
}
