//! The send of a saved run to the 7th server (`docs/benchmark.md`, section 8),
//! over plain HTTP, on the player's click. The key never reaches a text, a
//! marker or a log.

use std::path::Path;
use std::time::Duration;

use crate::run::{self, Run};

/// Splits `http://host[:port][/base]` into the authority (`host:port`, the
/// port 80 added when absent) and the base path without a trailing slash.
/// Only plain HTTP is spoken: anything else is `None`.
pub fn parse_target(url: &str) -> Option<(String, String)> {
    let rest = url.trim().strip_prefix("http://")?;
    let (authority, base) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].trim_end_matches('/')),
        None => (rest, ""),
    };
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let authority = if authority.contains(':') { authority.to_owned() } else { format!("{authority}:80") };
    Some((authority, base.to_owned()))
}

/// This PC's name, for the machine id.
pub fn hostname() -> String {
    std::env::var("COMPUTERNAME")
        .ok()
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "inconnu".into())
}

/// FNV-1a, 64 bits: an id, not a secret.
fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// The machine id the server files runs under: 12 lowercase hex digits from
/// the hash of `<hostname>|<gpu description>`.
pub fn machine_id_of(hostname: &str, gpu: &str) -> String {
    format!("{:016x}", fnv(&format!("{hostname}|{gpu}")))[4..].to_owned()
}

/// Why a send failed, as the refusal marker says it.
#[derive(Debug, PartialEq)]
pub enum SendError {
    /// No connection, a timeout, a bad URL or a reply that is not HTTP.
    Unreachable,
    /// The server answered 401 or 403 to our key.
    KeyRefused,
    /// The server answered 503: sends are switched off there.
    Disabled,
    /// The server answered 429: this address sent its share for today.
    TooMany,
    /// Any other status outside 2xx.
    Server(u16),
    /// One of the run's files could not be read.
    File(String),
    /// Neither a server nor an address on this PC.
    NoTarget,
}

impl SendError {
    pub fn french(&self) -> String {
        match self {
            SendError::Unreachable => "Serveur injoignable".into(),
            SendError::KeyRefused => "Clé d'envoi refusée".into(),
            SendError::TooMany => "Trop d'envois aujourd'hui, réessayez demain".into(),
            SendError::Disabled => "Serveur : envoi désactivé".into(),
            SendError::Server(status) => format!("Erreur du serveur ({status})"),
            SendError::File(name) => format!("Fichier du benchmark illisible ({name})"),
            SendError::NoTarget => "Aucune adresse d'envoi sur ce PC".into(),
        }
    }

    fn from_status(status: u16) -> Result<(), SendError> {
        match status {
            200..=299 => Ok(()),
            401 | 403 => Err(SendError::KeyRefused),
            429 => Err(SendError::TooMany),
            503 => Err(SendError::Disabled),
            other => Err(SendError::Server(other)),
        }
    }
}

/// The files of a run the server receives, in upload order.
const UPLOADED_FILES: [&str; 3] = ["run.json", "frames.csv", "rapport.txt"];
const SEND_TIMEOUT: Duration = Duration::from_secs(10);

/// What a send needs besides the run: the server, the key, who tests.
pub struct Sender {
    /// Empty when this PC has no server set.
    pub url: String,
    pub key: String,
    pub tester: String,
    /// Empty: the run's own build stamp.
    pub build: String,
    pub hostname: String,
}

impl Sender {
    /// Whether this PC has a server to send to.
    pub fn ready(&self) -> bool {
        !self.url.is_empty()
    }

    /// Sends the run and leaves its marker in the folder: the sent one with
    /// the time, the older refusal removed, else the refused one with the
    /// French reason.
    pub fn send_run(&self, folder: &Path, run_id: &str) -> Result<(), String> {
        let outcome = self.upload(folder, run_id).map_err(|e| e.french());
        match &outcome {
            Ok(()) => {
                let stamp = run::stamp(
                    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
                );
                let line = format!(
                    "{}-{}-{} {}:{}:{} UTC\n",
                    &stamp[0..4],
                    &stamp[4..6],
                    &stamp[6..8],
                    &stamp[9..11],
                    &stamp[11..13],
                    &stamp[13..15]
                );
                let _ = std::fs::write(folder.join(run::SEND_DONE_MARKER), line);
                let _ = std::fs::remove_file(folder.join(run::SEND_FAILED_MARKER));
            }
            Err(reason) => {
                let _ = std::fs::write(folder.join(run::SEND_FAILED_MARKER), format!("{reason}\n"));
            }
        }
        outcome
    }

    /// The protocol of section 8.1: three `POST /bench/upload`, one
    /// `POST /bench/done`.
    fn upload(&self, folder: &Path, run_id: &str) -> Result<(), SendError> {
        if !self.ready() {
            return Err(SendError::NoTarget);
        }
        let (authority, base) = parse_target(&self.url).ok_or(SendError::Unreachable)?;
        let gpu = std::fs::read(folder.join("run.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Run>(&bytes).ok())
            .map(|run| run.hardware.gpu)
            .ok_or_else(|| SendError::File("run.json".into()))?;
        let machine = machine_id_of(&self.hostname, &gpu);
        for name in UPLOADED_FILES {
            let body = std::fs::read(folder.join(name)).map_err(|_| SendError::File(name.into()))?;
            let path = format!("{base}/bench/upload?machine={machine}&run={run_id}&file={name}");
            SendError::from_status(self.post(&authority, &path, "application/octet-stream", &body)?)?;
        }
        let path = format!("{base}/bench/done?machine={machine}&run={run_id}");
        let json = serde_json::json!({ "tester": self.tester, "build": self.build }).to_string();
        SendError::from_status(self.post(&authority, &path, "application/json", json.as_bytes())?)
    }

    /// One `POST` over a fresh connection (`Connection: close`), 10 s to
    /// connect, write and answer. Returns the status.
    fn post(
        &self,
        authority: &str,
        path: &str,
        content_type: &str,
        body: &[u8],
    ) -> Result<u16, SendError> {
        use std::io::{Read, Write};
        use std::net::{TcpStream, ToSocketAddrs};
        let addrs = authority.to_socket_addrs().map_err(|_| SendError::Unreachable)?;
        let mut stream = None;
        for addr in addrs {
            if let Ok(s) = TcpStream::connect_timeout(&addr, SEND_TIMEOUT) {
                stream = Some(s);
                break;
            }
        }
        let mut stream = stream.ok_or(SendError::Unreachable)?;
        let _ = stream.set_read_timeout(Some(SEND_TIMEOUT));
        let _ = stream.set_write_timeout(Some(SEND_TIMEOUT));
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: {authority}\r\nX-Bench-Key: {}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.key,
            body.len()
        );
        stream.write_all(head.as_bytes()).map_err(|_| SendError::Unreachable)?;
        stream.write_all(body).map_err(|_| SendError::Unreachable)?;
        let _ = stream.flush();
        let mut reply = Vec::new();
        stream.read_to_end(&mut reply).map_err(|_| SendError::Unreachable)?;
        let text = String::from_utf8_lossy(&reply);
        text
            .lines()
            .next()
            .filter(|l| l.starts_with("HTTP/1."))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or(SendError::Unreachable)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::run::Store;
    use crate::ui::SendState;

    /// One request the stub server received.
    #[derive(Debug, Clone)]
    struct StubRequest {
        line: String,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    }

    impl StubRequest {
        fn header(&self, name: &str) -> Option<&str> {
            self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
        }
    }

    /// A server on 127.0.0.1 that answers `n` connections with `status` and
    /// `body`, closing each; returns its authority and the requests it read.
    fn stub_server(n: usize, status: u16, body: &'static str) -> (String, std::thread::JoinHandle<Vec<StubRequest>>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let authority = format!("127.0.0.1:{}", listener.local_addr().unwrap().port());
        let handle = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..n {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                let head_end = loop {
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        break i + 4;
                    }
                    let read = stream.read(&mut chunk).unwrap();
                    assert!(read > 0, "request head not complete");
                    buf.extend_from_slice(&chunk[..read]);
                };
                let head = String::from_utf8(buf[..head_end].to_vec()).unwrap();
                let mut lines = head.split("\r\n");
                let line = lines.next().unwrap().to_owned();
                let headers: Vec<(String, String)> = lines
                    .filter(|l| !l.is_empty())
                    .map(|l| {
                        let (k, v) = l.split_once(':').unwrap();
                        (k.trim().to_owned(), v.trim().to_owned())
                    })
                    .collect();
                let len: usize =
                    headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("content-length")).unwrap().1.parse().unwrap();
                let mut received = buf[head_end..].to_vec();
                while received.len() < len {
                    let read = stream.read(&mut chunk).unwrap();
                    assert!(read > 0, "request body not complete");
                    received.extend_from_slice(&chunk[..read]);
                }
                assert_eq!(received.len(), len, "the body is exactly Content-Length long");
                seen.push(StubRequest { line, headers, body: received });
                let reason = match status {
                    201 => "Created",
                    200 => "OK",
                    401 => "Unauthorized",
                    _ => "Status",
                };
                let reply = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(reply.as_bytes()).unwrap();
                let _ = stream.flush();
                drop(stream);
            }
            seen
        });
        (authority, handle)
    }

    /// A saved run in a fresh temp store; returns the store and the run.
    fn saved_run(tag: &str) -> (PathBuf, Store, Run) {
        let dir = std::env::temp_dir().join(format!("larp-bench-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(&dir);
        let mut run = Run { id: "20261227-154500".into(), ..Default::default() };
        run.hardware.gpu = "Carte de test".into();
        run.finish();
        store.save(&run, "id,dt\n1,16.7\n", "rapport de test").unwrap();
        (dir, store, run)
    }

    fn sender(authority: &str) -> Sender {
        Sender {
            url: format!("http://{authority}"),
            key: "cle-de-test".into(),
            tester: "Testeur \"7th\"".into(),
            build: "7th 2026-12-27".into(),
            hostname: "PC-TEST".into(),
        }
    }

    #[test]
    fn the_machine_id_is_twelve_hex_digits_and_stable() {
        let id = machine_id_of("PC-TEST", "Carte de test");
        assert_eq!(id.len(), 12);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "{id}");
        assert_eq!(id, machine_id_of("PC-TEST", "Carte de test"));
        assert_ne!(id, machine_id_of("PC-TEST", "Autre carte"));
        assert_ne!(id, machine_id_of("AUTRE-PC", "Carte de test"));
    }

    #[test]
    fn the_target_is_the_authority_of_a_plain_http_url() {
        assert_eq!(parse_target("http://127.0.0.1:7790"), Some(("127.0.0.1:7790".into(), String::new())));
        assert_eq!(parse_target("http://bench.example/base/ "), Some(("bench.example:80".into(), "/base".into())));
        assert_eq!(parse_target("https://bench.example"), None);
        assert_eq!(parse_target("http://user:pw@bench.example"), None);
        assert_eq!(parse_target("http://"), None);
    }

    #[test]
    fn a_run_is_posted_file_by_file_then_done_and_the_marker_says_when() {
        let (dir, store, run) = saved_run("send-ok");
        let folder = store.folder(&run.id);
        std::fs::write(folder.join(run::SEND_FAILED_MARKER), b"ancien").unwrap();
        let (authority, server) = stub_server(4, 201, r#"{"stored":true}"#);
        let s = sender(&authority);
        assert_eq!(s.send_run(&folder, &run.id), Ok(()));
        let seen = server.join().unwrap();
        assert_eq!(seen.len(), 4);
        let machine = machine_id_of("PC-TEST", "Carte de test");
        for (req, name) in seen.iter().zip(UPLOADED_FILES) {
            assert_eq!(req.line, format!("POST /bench/upload?machine={machine}&run={}&file={name} HTTP/1.1", run.id));
            assert_eq!(req.header("Host"), Some(authority.as_str()));
            assert_eq!(req.header("X-Bench-Key"), Some("cle-de-test"));
            assert_eq!(req.header("Content-Type"), Some("application/octet-stream"));
            assert_eq!(req.header("Connection"), Some("close"));
            let on_disk = std::fs::read(folder.join(name)).unwrap();
            assert_eq!(req.header("Content-Length"), Some(on_disk.len().to_string().as_str()));
            assert_eq!(req.body, on_disk, "{name} is sent byte for byte");
        }
        let done = &seen[3];
        assert_eq!(done.line, format!("POST /bench/done?machine={machine}&run={} HTTP/1.1", run.id));
        assert_eq!(done.header("Content-Type"), Some("application/json"));
        assert_eq!(done.header("X-Bench-Key"), Some("cle-de-test"));
        let body: serde_json::Value = serde_json::from_slice(&done.body).unwrap();
        assert_eq!(body["tester"], "Testeur \"7th\"");
        assert_eq!(body["build"], "7th 2026-12-27");
        let marker = std::fs::read_to_string(folder.join(run::SEND_DONE_MARKER)).unwrap();
        assert!(marker.ends_with(" UTC\n"), "{marker:?}");
        assert_eq!(&marker[4..5], "-");
        assert_eq!(&marker[10..11], " ");
        assert!(!folder.join(run::SEND_FAILED_MARKER).exists(), "the older refusal is gone");
        assert_eq!(run::send_state_in(&folder), SendState::Sent);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_refused_key_leaves_a_refuse_marker_and_stops_at_the_first_file() {
        let (dir, store, run) = saved_run("send-401");
        let folder = store.folder(&run.id);
        let (authority, server) = stub_server(1, 401, r#"{"error":"key"}"#);
        let s = sender(&authority);
        assert_eq!(s.send_run(&folder, &run.id), Err("Clé d'envoi refusée".to_owned()));
        assert_eq!(server.join().unwrap().len(), 1);
        assert_eq!(std::fs::read_to_string(folder.join(run::SEND_FAILED_MARKER)).unwrap(), "Clé d'envoi refusée\n");
        assert!(!folder.join(run::SEND_DONE_MARKER).exists());
        assert_eq!(run::send_state_in(&folder), SendState::Failed);
        assert_eq!(SendError::from_status(503), Err(SendError::Disabled));
        assert_eq!(SendError::Server(500).french(), "Erreur du serveur (500)");
        assert_eq!(SendError::Disabled.french(), "Serveur : envoi désactivé");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_a_server_nothing_is_sent() {
        // Nothing set on this PC: said as such, without a connection.
        let (dir, store, run) = saved_run("send-none");
        let folder = store.folder(&run.id);
        let s = Sender { url: String::new(), ..sender("x") };
        assert!(!s.ready());
        assert_eq!(s.send_run(&folder, &run.id), Err("Aucune adresse d'envoi sur ce PC".to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_server_listening_reads_unreachable() {
        let (dir, store, run) = saved_run("send-down");
        let folder = store.folder(&run.id);
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let s = sender(&format!("127.0.0.1:{port}"));
        assert_eq!(s.send_run(&folder, &run.id), Err("Serveur injoignable".to_owned()));
        assert_eq!(std::fs::read_to_string(folder.join(run::SEND_FAILED_MARKER)).unwrap(), "Serveur injoignable\n");
        // An https URL is never spoken: unreachable too, and no key leaves the process.
        let s = Sender { url: "https://127.0.0.1:1".into(), ..sender("127.0.0.1:1") };
        assert_eq!(s.send_run(&folder, &run.id), Err("Serveur injoignable".to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }

}
