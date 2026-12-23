//! Stand-ins of a stack for the unit tests.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use anyhow::Result;

/// A server that answers each request with what `answer` says of its method and path: a status and
/// a body. It lives until the test process ends.
pub fn answering(
    answer: impl Fn(&str, &str) -> (u16, String) + Send + Sync + 'static,
) -> Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}", listener.local_addr()?);
    let answer = Arc::new(answer);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let answer = Arc::clone(&answer);
            std::thread::spawn(move || serve(stream, answer.as_ref()));
        }
    });
    Ok(url)
}

fn serve(mut stream: std::net::TcpStream, answer: &dyn Fn(&str, &str) -> (u16, String)) {
    let mut request = Vec::new();
    let mut buf = [0_u8; 4096];
    loop {
        match stream.read(&mut buf) {
            Ok(n) if n > 0 => request.extend_from_slice(&buf[..n]),
            _ => return,
        }
        let text = String::from_utf8_lossy(&request);
        let Some((head, body)) = text.split_once("\r\n\r\n") else {
            continue;
        };
        let length = head
            .lines()
            .filter_map(|l| {
                l.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .map(str::to_string)
            })
            .find_map(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(0);
        if body.len() >= length {
            break;
        }
    }
    let text = String::from_utf8_lossy(&request);
    let mut first = text.split_whitespace();
    let method = first.next().unwrap_or_default();
    let path = first.next().unwrap_or_default();
    let (status, body) = answer(method, path);
    // The client may be gone: nothing to do about it.
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// A server that takes connections and never answers.
pub fn silent() -> Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}", listener.local_addr()?);
    std::thread::spawn(move || {
        // Kept open, so that the client waits for its own limit.
        let _open: Vec<_> = listener.incoming().collect();
    });
    Ok(url)
}
