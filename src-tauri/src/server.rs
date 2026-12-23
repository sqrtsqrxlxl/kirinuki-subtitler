//! Streams the preview video to the app window. A small server on this computer
//! only (127.0.0.1) behind a random address, because the window's video player
//! needs to jump around in files that are far too big to hand over whole.

use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::Arc,
};

type Resolve = Arc<dyn Fn(&str, &str) -> Option<PathBuf> + Send + Sync>;

/// Start serving; returns the base address. Files are at `{base}/{project}/{name}`.
pub fn start(resolve: impl Fn(&str, &str) -> Option<PathBuf> + Send + Sync + 'static) -> std::io::Result<String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let token = uuid::Uuid::new_v4().simple().to_string();
    let base = format!("http://127.0.0.1:{}/{token}", listener.local_addr()?.port());
    let resolve: Resolve = Arc::new(resolve);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (resolve, token) = (resolve.clone(), token.clone());
            // Errors here are the player hanging up, which it does on every seek.
            std::thread::spawn(move || handle(stream, &token, &resolve));
        }
    });
    Ok(base)
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "webm" | "mkv" => "video/webm",
        "jpg" => "image/jpeg",
        _ => "video/mp4",
    }
}

/// `bytes=a-b`, `bytes=a-` or `bytes=-n` as inclusive offsets.
fn parse_range(value: &str, size: u64) -> Option<(u64, u64)> {
    let (a, b) = value.trim().strip_prefix("bytes=")?.split_once('-')?;
    let (start, end) = match (a.parse::<u64>().ok(), b.parse::<u64>().ok()) {
        (Some(a), Some(b)) => (a, b.min(size.checked_sub(1)?)),
        (Some(a), None) => (a, size.checked_sub(1)?),
        (None, Some(n)) => (size.saturating_sub(n), size.checked_sub(1)?),
        _ => return None,
    };
    (start <= end).then_some((start, end))
}

fn handle(mut stream: TcpStream, token: &str, resolve: &Resolve) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?.take(16_384));
    let mut request = String::new();
    reader.read_line(&mut request)?;
    let mut range = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("range") {
                range = Some(value.trim().to_string());
            }
        }
    }
    let mut words = request.split_whitespace();
    let method = words.next().unwrap_or("");
    let path = words.next().unwrap_or("").split('?').next().unwrap_or("");
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let file = match parts[..] {
        [t, project, name] if t == token && matches!(method, "GET" | "HEAD") => resolve(project, name),
        _ => None,
    };
    let Some((file, mut f)) = file.and_then(|p| File::open(&p).ok().map(|f| (p, f))) else {
        return stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    };
    let size = f.metadata()?.len();
    let (status, start, end) = match range.as_deref().map(|r| parse_range(r, size)) {
        Some(Some((a, b))) => ("206 Partial Content", a, b),
        Some(None) => {
            return write!(stream, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{size}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
        None => ("200 OK", 0, size.saturating_sub(1)),
    };
    let length = if size == 0 { 0 } else { end - start + 1 };
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {}\r\nAccept-Ranges: bytes\r\nContent-Length: {length}\r\n", content_type(&file))?;
    if status.starts_with("206") {
        write!(stream, "Content-Range: bytes {start}-{end}/{size}\r\n")?;
    }
    stream.write_all(b"Connection: close\r\n\r\n")?;
    if method == "GET" {
        f.seek(SeekFrom::Start(start))?;
        std::io::copy(&mut f.take(length), &mut stream)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(url: &str, path: &str, range: &str) -> String {
        let host = url.trim_start_matches("http://").split('/').next().unwrap();
        let token = url.rsplit('/').next().unwrap();
        let mut s = TcpStream::connect(host).unwrap();
        let path = path.replace("{t}", token);
        write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n{range}\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn serves_ranges_and_hides_everything_else() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("a.mp4");
        std::fs::write(&file, b"0123456789").unwrap();
        let url = start(move |p, n| (p == "p1" && n == "preview").then(|| file.clone())).unwrap();
        let whole = get(&url, "/{t}/p1/preview?v=1", "");
        assert!(whole.starts_with("HTTP/1.1 200") && whole.ends_with("0123456789"));
        let part = get(&url, "/{t}/p1/preview", "Range: bytes=2-4\r\n");
        assert!(part.contains("Content-Range: bytes 2-4/10") && part.ends_with("\r\n\r\n234"));
        assert!(get(&url, "/{t}/p1/preview", "Range: bytes=-3\r\n").ends_with("789"));
        assert!(get(&url, "/{t}/p1/preview", "Range: bytes=50-\r\n").starts_with("HTTP/1.1 416"));
        assert!(get(&url, "/wrong/p1/preview", "").starts_with("HTTP/1.1 404"));
        assert!(get(&url, "/{t}/p1/project.json", "").starts_with("HTTP/1.1 404"));
    }
}
