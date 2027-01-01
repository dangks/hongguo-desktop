use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub struct ProxyServer {
    port: u16,
    files: Arc<Mutex<HashMap<String, PathBuf>>>,
}

impl ProxyServer {
    pub fn start() -> Result<Self, String> {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .map_err(|e| format!("启动本地流代理失败: {}", e))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("读取流代理端口失败: {}", e))?
            .port();
        let files: Arc<Mutex<HashMap<String, PathBuf>>> = Arc::new(Mutex::new(HashMap::new()));
        let shared = files.clone();
        thread::Builder::new()
            .name("hongguo-stream-proxy".to_string())
            .spawn(move || {
                for conn in listener.incoming() {
                    let Ok(stream) = conn else {
                        continue;
                    };
                    let registry = shared.clone();
                    let _ = thread::Builder::new()
                        .name("hongguo-stream-conn".to_string())
                        .spawn(move || {
                            let _ = handle_client(stream, &registry);
                        });
                }
            })
            .map_err(|e| format!("启动流代理线程失败: {}", e))?;
        Ok(Self { port, files })
    }

    pub fn register(&self, path: &Path) -> String {
        let token = uuid::Uuid::new_v4().to_string();
        if let Ok(mut guard) = self.files.lock() {
            guard.insert(token.clone(), path.to_path_buf());
        }
        format!("http://127.0.0.1:{}/stream/{}", self.port, token)
    }
}

enum RangeRequest {
    Full,
    Partial(u64, u64),
    Unsatisfiable,
}

fn parse_range(value: &str, len: u64) -> RangeRequest {
    let Some(rest) = value.trim().strip_prefix("bytes=") else {
        return RangeRequest::Full;
    };
    let spec = rest.split(',').next().unwrap_or("").trim();
    let Some((start_str, end_str)) = spec.split_once('-') else {
        return RangeRequest::Unsatisfiable;
    };
    if len == 0 {
        return RangeRequest::Unsatisfiable;
    }
    if start_str.is_empty() {
        let Ok(suffix) = end_str.parse::<u64>() else {
            return RangeRequest::Unsatisfiable;
        };
        if suffix == 0 {
            return RangeRequest::Unsatisfiable;
        }
        let start = len.saturating_sub(suffix);
        return RangeRequest::Partial(start, len - 1);
    }
    let Ok(start) = start_str.parse::<u64>() else {
        return RangeRequest::Unsatisfiable;
    };
    if start >= len {
        return RangeRequest::Unsatisfiable;
    }
    let end = if end_str.is_empty() {
        len - 1
    } else {
        match end_str.parse::<u64>() {
            Ok(v) => v.min(len - 1),
            Err(_) => return RangeRequest::Unsatisfiable,
        }
    };
    if start > end {
        return RangeRequest::Unsatisfiable;
    }
    RangeRequest::Partial(start, end)
}

fn handle_client(
    mut stream: TcpStream,
    files: &Arc<Mutex<HashMap<String, PathBuf>>>,
) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 1024];
    loop {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() > 32768 {
            break;
        }
    }
    let request = String::from_utf8_lossy(&buf);
    let Some(first_line) = request.lines().next() else {
        return Ok(());
    };
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    if method != "GET" && method != "HEAD" {
        write_simple(&mut stream, 405, "Method Not Allowed", "")?;
        return Ok(());
    }
    let path_part = target.split('?').next().unwrap_or(target);
    let Some(token) = path_part.strip_prefix("/stream/") else {
        write_simple(&mut stream, 404, "Not Found", "")?;
        return Ok(());
    };
    let token = token.trim_end_matches('/');
    let file_path = {
        let Ok(guard) = files.lock() else {
            return Ok(());
        };
        guard.get(token).cloned()
    };
    let Some(file_path) = file_path else {
        write_simple(&mut stream, 404, "Not Found", "")?;
        return Ok(());
    };
    let Ok(mut file) = File::open(&file_path) else {
        write_simple(&mut stream, 404, "Not Found", "")?;
        return Ok(());
    };
    let len = file.metadata()?.len();
    let range_header = request
        .lines()
        .skip(1)
        .take_while(|l| !l.is_empty())
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            if name.trim().eq_ignore_ascii_case("range") {
                Some(value.trim().to_string())
            } else {
                None
            }
        });

    let (status_line, start, end, content_range) = match range_header {
        Some(rh) => match parse_range(&rh, len) {
            RangeRequest::Full => ("HTTP/1.1 200 OK", 0u64, len.saturating_sub(1), None),
            RangeRequest::Partial(s, e) => (
                "HTTP/1.1 206 Partial Content",
                s,
                e,
                Some(format!("bytes {}-{}/{}", s, e, len)),
            ),
            RangeRequest::Unsatisfiable => {
                let header = format!(
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    len
                );
                stream.write_all(header.as_bytes())?;
                return Ok(());
            }
        },
        None => ("HTTP/1.1 200 OK", 0u64, len.saturating_sub(1), None),
    };
    let content_length = if len == 0 { 0 } else { end - start + 1 };
    let mut headers = format!(
        "{}\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\nConnection: close\r\n",
        status_line, content_length
    );
    if let Some(cr) = content_range {
        headers.push_str(&format!("Content-Range: {}\r\n", cr));
    }
    headers.push_str("\r\n");
    stream.write_all(headers.as_bytes())?;
    if method == "GET" && content_length > 0 {
        file.seek(SeekFrom::Start(start))?;
        let mut limited = file.take(content_length);
        let _ = std::io::copy(&mut limited, &mut stream);
    }
    Ok(())
}

fn write_simple(
    stream: &mut TcpStream,
    code: u16,
    reason: &str,
    body: &str,
) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        code,
        reason,
        body.len(),
        body
    );
    stream.write_all(response.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_range_handles_standard_forms() {
        assert!(matches!(
            parse_range("bytes=0-3", 10),
            RangeRequest::Partial(0, 3)
        ));
        assert!(matches!(
            parse_range("bytes=5-", 10),
            RangeRequest::Partial(5, 9)
        ));
        assert!(matches!(
            parse_range("bytes=-4", 10),
            RangeRequest::Partial(6, 9)
        ));
        assert!(matches!(
            parse_range("bytes=20-30", 10),
            RangeRequest::Unsatisfiable
        ));
        assert!(matches!(parse_range("items=0-1", 10), RangeRequest::Full));
    }

    #[test]
    fn serves_partial_content_with_range() {
        let path = std::env::temp_dir().join(format!("hongguo-proxy-{}.mp4", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"0123456789").unwrap();
        let proxy = ProxyServer::start().unwrap();
        let url = proxy.register(&path);
        let addr = url
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap()
            .to_string();
        let mut stream = TcpStream::connect(&addr).unwrap();
        let req = format!(
            "GET /stream/{} HTTP/1.1\r\nHost: {}\r\nRange: bytes=2-5\r\n\r\n",
            url.rsplit('/').next().unwrap(),
            addr
        );
        stream.write_all(req.as_bytes()).unwrap();
        let mut resp = Vec::new();
        stream.read_to_end(&mut resp).unwrap();
        let text = String::from_utf8_lossy(&resp);
        assert!(text.starts_with("HTTP/1.1 206 Partial Content"));
        assert!(text.contains("Content-Range: bytes 2-5/10"));
        assert!(text.ends_with("\r\n\r\n2345"));
        let _ = std::fs::remove_file(&path);
    }
}
