//! Sends a file to a phone: a small web server for one file, and a QR code that leads there.
//!
//! The address has a secret in it, the server ends after one download or ten minutes, and it
//! never opens another file than the one that was chosen.

use crate::dialog;
use crate::files::readable;
use crate::run::{self, output};
use crate::words::Word;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// The firewall leaves these open for it.
pub const PORTS: (u16, u16) = (47800, 47809);
const TIME: Duration = Duration::from_secs(600);
/// More phones than this at once is no use of a person.
const MOST: usize = 8;

struct Shared {
    path: PathBuf,
    name: String,
    secret: String,
    done: AtomicBool,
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
    let mut words = vec!["a", "-tzip", "-bd", "-y", "--", &target];
    words.extend(paths);
    output("7z", &words)?;
    Ok(archive)
}

/// Offers the file until it was fetched. Returns its name, or nothing if the time was over or the
/// person has closed the window.
fn serve(path: &Path) -> Result<Option<String>, String> {
    File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut ports = (PORTS.0..=PORTS.1).map(|port| TcpListener::bind(("0.0.0.0", port)));
    let free =
        ports.find(|listener| !matches!(listener, Err(error) if error.kind() == io::ErrorKind::AddrInUse));
    let listener = free.ok_or("too many files are sent at once")?.map_err(|error| error.to_string())?;
    let port = listener.local_addr().map_err(|error| error.to_string())?.port();
    let secret = secret().map_err(|error| error.to_string())?;
    let address = format!("http://{}:{port}/{secret}", own_address().ok_or(Word::NoNetwork.say())?);
    let shared = Arc::new(Shared {
        path: path.to_path_buf(),
        name: name.clone(),
        secret,
        done: AtomicBool::new(false),
    });
    let card = Card::show(&name, &address)?;
    let (sender, finished) = mpsc::channel();
    let shares = shared.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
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
    while start.elapsed() < TIME && card.is_open() {
        if finished.recv_timeout(Duration::from_millis(500)).is_ok() {
            // The phone still reads the last part.
            std::thread::sleep(Duration::from_secs(1));
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// Answers one request; returns whether the whole file went out.
fn answer(shared: &Shared, stream: &TcpStream) -> io::Result<bool> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let mut reader = BufReader::new(stream.take(8192));
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut line = String::new();
    while reader.read_line(&mut line)? > 2 {
        line.clear();
    }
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
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    socket.local_addr().ok().map(|address| address.ip()).filter(|address| !address.is_loopback())
}

/// The window with the QR code. The desktop shows it for as long as its picture is there, and
/// removes the picture when the person closes it. Without a desktop the code is printed.
struct Card(Option<PathBuf>);

impl Card {
    fn show(name: &str, address: &str) -> Result<Self, String> {
        let folder =
            std::env::var_os("XDG_RUNTIME_DIR").filter(|_| std::env::var_os("WAYLAND_DISPLAY").is_some());
        let Some(folder) = folder else {
            println!(
                "{}\n{address}\n{}",
                output("qrencode", &["-t", "ANSIUTF8", address])?,
                Word::OnlyOnce.say()
            );
            return Ok(Self(None));
        };
        let picture = Path::new(&folder).join(format!("undora-send-{}.png", std::process::id()));
        let place = picture.to_string_lossy();
        output("qrencode", &["-s", "10", "-m", "2", "-o", &place, address])?;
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
    fn secrets_differ() {
        let (one, other) = (secret().unwrap(), secret().unwrap());
        assert!(one.len() == 32 && one != other);
    }
}
