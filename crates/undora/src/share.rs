//! Sends a file to a phone: a small web server for one file, and a QR code that leads there.
//!
//! The address has a secret in it, the server ends after one download or after ten minutes without
//! one, and it never opens another file than the one that was chosen.

use crate::dialog;
use crate::files::readable;
use crate::run::{self, filter, output};
use crate::words::Word;
use std::fs::File;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// The firewall leaves these open for it.
pub const PORTS: (u16, u16) = (47800, 47809);
const TIME: Duration = Duration::from_secs(600);
/// So long may the question of a phone take, and so long may it read nothing of the file.
const ASKING: Duration = Duration::from_secs(10);
const STANDSTILL: Duration = Duration::from_secs(30);
/// No question of a phone is longer.
const LONGEST_HEAD: usize = 8192;
/// More phones than this at once is no use of a person.
const MOST: usize = 8;

struct Shared {
    path: PathBuf,
    name: String,
    secret: String,
    done: AtomicBool,
    /// How many load the file now.
    loading: AtomicUsize,
}

/// One download, until it ends in any way.
struct Loading<'a>(&'a AtomicUsize);

impl<'a> Loading<'a> {
    fn begin(count: &'a AtomicUsize) -> Self {
        count.fetch_add(1, Ordering::Relaxed);
        Self(count)
    }
}

impl Drop for Loading<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Shared {
    /// A large file over a slow network takes longer than anyone would wait for its beginning.
    fn is_over(&self, passed: Duration) -> bool {
        passed >= TIME && self.loading.load(Ordering::Relaxed) == 0
    }
}

pub fn send(paths: &[&str]) -> Result<String, String> {
    let title = Word::Send.say();
    let (path, packed) = match paths {
        [path] if Path::new(path).is_file() => (PathBuf::from(path), false),
        [] => return Err("name a file".to_string()),
        _ => (pack(paths)?, true),
    };
    let result = serve(&path);
    if packed {
        let _ = std::fs::remove_file(&path);
    }
    match result {
        Ok(Some(name)) => {
            dialog::notify(title, &Word::Sent.with(&name));
            Ok(String::new())
        }
        Ok(None) => Ok(String::new()),
        Err(error) => {
            if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                dialog::fail(title, &error);
            }
            Err(error)
        }
    }
}

/// Folders and several files become one archive that every phone can open.
fn pack(paths: &[&str]) -> Result<PathBuf, String> {
    let cache = run::cache().ok_or("HOME is not set")?.join("undora");
    std::fs::create_dir_all(&cache).map_err(|error| format!("{}: {error}", cache.display()))?;
    let name = Path::new(paths[0]).file_name().map_or("files".into(), |name| name.to_string_lossy());
    let archive = cache.join(format!("{name}.zip"));
    let _ = std::fs::remove_file(&archive);
    let target = archive.to_string_lossy().into_owned();
    // A file may be called `a?.txt`, which must not bring `ab.txt` along.
    let mut words = vec!["a", "-tzip", "-bd", "-y", "-spd", "--", &target];
    words.extend(paths);
    output("7z", &words)?;
    Ok(archive)
}

/// Offers the file until it was fetched. Returns its name, or nothing if the time was over or the
/// person has closed the window.
fn serve(path: &Path) -> Result<Option<String>, String> {
    File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut ports = (PORTS.0..=PORTS.1).map(listen);
    let free =
        ports.find(|listener| !matches!(listener, Err(error) if error.kind() == io::ErrorKind::AddrInUse));
    let listener = free.ok_or("too many files are sent at once")?.map_err(|error| error.to_string())?;
    let port = listener.local_addr().map_err(|error| error.to_string())?.port();
    let secret = secret().map_err(|error| error.to_string())?;
    let own = SocketAddr::new(own_address().ok_or(Word::NoNetwork.say())?, port);
    let address = format!("http://{own}/{secret}");
    let shared = Arc::new(Shared {
        path: path.to_path_buf(),
        name: name.clone(),
        secret,
        done: AtomicBool::new(false),
        loading: AtomicUsize::new(0),
    });
    let card = Card::show(&name, &address)?;
    let (sender, finished) = mpsc::channel();
    let shares = shared.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            // The two others are here and in `serve`.
            if Arc::strong_count(&shares) > MOST + 2 {
                continue;
            }
            let (shared, sender) = (shares.clone(), sender.clone());
            std::thread::spawn(move || {
                if answer(&shared, &stream).unwrap_or(false) {
                    let _ = sender.send(());
                }
            });
        }
    });
    let start = Instant::now();
    while !shared.is_over(start.elapsed()) && card.is_open() {
        if finished.recv_timeout(Duration::from_millis(500)).is_ok() {
            // The phone still reads the last part.
            std::thread::sleep(Duration::from_secs(1));
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// Of IPv6 and IPv4 at once, or of IPv4 alone where the other one is turned off.
fn listen(port: u16) -> io::Result<TcpListener> {
    TcpListener::bind(("::", port)).or_else(|error| match error.kind() {
        io::ErrorKind::AddrInUse => Err(error),
        _ => TcpListener::bind(("0.0.0.0", port)),
    })
}

/// The first line of a request, after all of its head has come. Somebody who sends it letter by
/// letter does not get more time by that.
fn read_request(mut stream: &TcpStream) -> io::Result<String> {
    let end = Instant::now() + ASKING;
    let (mut head, mut part) = (Vec::new(), [0; 1024]);
    while head.len() < LONGEST_HEAD && !head.windows(4).any(|end| end == b"\r\n\r\n") {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut part)? {
            0 => break,
            length => head.extend_from_slice(&part[..length]),
        }
    }
    Ok(String::from_utf8_lossy(&head).lines().next().unwrap_or_default().to_string())
}

/// Answers one request; returns whether the whole file went out.
fn answer(shared: &Shared, stream: &TcpStream) -> io::Result<bool> {
    stream.set_write_timeout(Some(STANDSTILL))?;
    let first = read_request(stream)?;
    let mut out = stream;
    let page = format!("/{}", shared.secret);
    let file = format!("{page}/file");
    let mut words = first.split(' ');
    let (method, path) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
    let head = |kind: &str, length: u64, more: &str| {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\n{more}Cache-Control: no-store\r\n\
             X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n"
        )
    };
    if !["GET", "HEAD"].contains(&method)
        || ![page.as_str(), file.as_str()].contains(&path)
        || shared.done.load(Ordering::Relaxed)
    {
        out.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
        return Ok(false);
    }
    let source = File::open(&shared.path)?;
    let length = source.metadata()?.len();
    if path == page {
        // Programs that only look at the address, such as a camera, do not use up the download.
        let text = PAGE
            .replace("{link}", &file)
            .replace("{size}", &readable(length))
            .replace("{name}", &escape(&shared.name));
        out.write_all(head("text/html; charset=utf-8", text.len() as u64, "").as_bytes())?;
        if method == "GET" {
            out.write_all(text.as_bytes())?;
        }
        return Ok(false);
    }
    let more = format!("Content-Disposition: attachment; filename*=UTF-8''{}\r\n", percent(&shared.name));
    out.write_all(head("application/octet-stream", length, &more).as_bytes())?;
    if method == "HEAD" {
        return Ok(false);
    }
    let _loading = Loading::begin(&shared.loading);
    let sent = io::copy(&mut source.take(length), &mut out)?;
    out.flush()?;
    // Two phones may load at the same time; the first one that has everything ends it.
    Ok(sent == length && !shared.done.swap(true, Ordering::Relaxed))
}

const PAGE: &str = r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>{name}</title><style>body{font:18px system-ui,sans-serif;display:grid;place-items:center;min-height:90vh;
margin:0;background:#f3f1fc;color:#26272c;text-align:center}a{display:block;margin:24px;padding:20px 32px;
border-radius:16px;background:#6a57d5;color:#fff;text-decoration:none;font-weight:600;overflow-wrap:anywhere}</style>
<div><a href="{link}">&#8595;&nbsp; {name}</a>{size}</div>"#;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn percent(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn secret() -> io::Result<String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The address of this computer in its network. Connecting a UDP socket sends nothing: the
/// kernel only chooses the way to that address, which belongs to documentation.
fn own_address() -> Option<IpAddr> {
    let way = |from: &str, to: &str| {
        let socket = UdpSocket::bind(from).ok()?;
        socket.connect(to).ok()?;
        socket.local_addr().ok().map(|address| address.ip()).filter(is_reachable)
    };
    way("0.0.0.0:0", "192.0.2.1:9").or_else(|| way("[::]:0", "[2001:db8::1]:9"))
}

/// Whether another computer can use an address. One of the link alone needs a name for the link.
fn is_reachable(address: &IpAddr) -> bool {
    let is_of_link = matches!(address, IpAddr::V6(address) if address.is_unicast_link_local());
    !address.is_loopback() && !address.is_unspecified() && !is_of_link
}

/// The window with the QR code. The desktop shows it for as long as its picture is there, and
/// removes the picture when the person closes it. Without a desktop the code is printed.
struct Card(Option<PathBuf>);

impl Card {
    /// The address goes through a pipe: everybody can read the words of a command, and it opens the file.
    fn show(name: &str, address: &str) -> Result<Self, String> {
        let folder =
            std::env::var_os("XDG_RUNTIME_DIR").filter(|_| std::env::var_os("WAYLAND_DISPLAY").is_some());
        let Some(folder) = folder else {
            let code = filter("qrencode", &["-t", "ANSIUTF8"], address.as_bytes())?;
            println!("{}\n{address}\n{}", String::from_utf8_lossy(&code).trim_end(), Word::OnlyOnce.say());
            return Ok(Self(None));
        };
        let picture = Path::new(&folder).join(format!("undora-send-{}.png", std::process::id()));
        let place = picture.to_string_lossy();
        filter("qrencode", &["-s", "10", "-m", "2", "-o", &place], address.as_bytes())?;
        let card = Self(Some(picture.clone()));
        let text = format!("{}\n{}\n{}", Word::ScanMe.say(), name, Word::OnlyOnce.say());
        run::output("undora-desktop", &["card", &place, &text])?;
        Ok(card)
    }

    fn is_open(&self) -> bool {
        self.0.as_ref().is_none_or(|picture| picture.exists())
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        if let Some(picture) = &self.0 {
            let _ = std::fs::remove_file(picture);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(shared: &Arc<Shared>, request: &str) -> (String, bool) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut phone = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        phone.write_all(request.as_bytes()).unwrap();
        phone.shutdown(std::net::Shutdown::Write).unwrap();
        let (stream, _) = listener.accept().unwrap();
        let sent = answer(shared, &stream).unwrap_or(false);
        drop(stream);
        let mut text = String::new();
        let _ = phone.read_to_string(&mut text);
        (text, sent)
    }

    #[test]
    fn only_the_file_goes_out_and_only_once() {
        let path = std::env::temp_dir().join(format!("undora-share-{}", std::process::id()));
        std::fs::write(&path, "hello").unwrap();
        let shared = Arc::new(Shared {
            path: path.clone(),
            name: "ก <b>.txt".into(),
            secret: "s3cret".into(),
            done: AtomicBool::new(false),
            loading: AtomicUsize::new(0),
        });
        for request in [
            "GET / HTTP/1.1\r\n\r\n",
            "GET /s3cre HTTP/1.1\r\n\r\n",
            "GET /s3cret/../../etc/passwd HTTP/1.1\r\n\r\n",
            "POST /s3cret/file HTTP/1.1\r\n\r\n",
            "\r\n",
            "",
        ] {
            let (text, sent) = ask(&shared, request);
            assert!(text.starts_with("HTTP/1.1 404") && !sent, "{request:?}: {text}");
        }
        let (page, sent) = ask(&shared, "GET /s3cret HTTP/1.1\r\nHost: a\r\n\r\n");
        assert!(page.contains("ก &lt;b&gt;.txt") && page.contains("href=\"/s3cret/file\"") && !sent);
        let (head, sent) = ask(&shared, "HEAD /s3cret/file HTTP/1.1\r\n\r\n");
        assert!(head.contains("Content-Length: 5") && !head.contains("hello") && !sent);
        let (file, sent) = ask(&shared, "GET /s3cret/file HTTP/1.1\r\n\r\n");
        assert!(
            file.ends_with("\r\n\r\nhello")
                && file.contains("filename*=UTF-8''%E0%B8%81%20%3Cb%3E.txt")
                && sent
        );
        assert!(ask(&shared, "GET /s3cret/file HTTP/1.1\r\n\r\n").0.starts_with("HTTP/1.1 404"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_long_download_goes_on() {
        let shared = Shared {
            path: PathBuf::new(),
            name: String::new(),
            secret: String::new(),
            done: AtomicBool::new(false),
            loading: AtomicUsize::new(0),
        };
        assert!(shared.is_over(TIME) && !shared.is_over(TIME / 2));
        let loading = Loading::begin(&shared.loading);
        assert!(!shared.is_over(TIME * 9));
        drop(loading);
        assert!(shared.is_over(TIME));
    }

    #[test]
    fn a_phone_can_come_by_ipv6() {
        let is_fine = |address: &str| is_reachable(&address.parse().unwrap());
        assert!(is_fine("10.9.8.7") && is_fine("2001:db8::7") && is_fine("fd00::7"));
        assert!(["127.0.0.1", "::1", "::", "fe80::7"].iter().all(|address| !is_fine(address)));
        assert_eq!(SocketAddr::new("fd00::7".parse().unwrap(), 80).to_string(), "[fd00::7]:80");
        let port = listen(0).unwrap().local_addr().unwrap().port();
        let listener = listen(port).unwrap();
        assert!(TcpStream::connect(("127.0.0.1", port)).is_ok(), "{listener:?}");
        if TcpListener::bind("[::1]:0").is_ok() {
            assert!(TcpStream::connect(("::1", port)).is_ok(), "{listener:?}");
        }
        assert_eq!(listen(port).unwrap_err().kind(), io::ErrorKind::AddrInUse);
    }

    #[test]
    fn secrets_differ() {
        let (one, other) = (secret().unwrap(), secret().unwrap());
        assert!(one.len() == 32 && one != other);
    }
}
