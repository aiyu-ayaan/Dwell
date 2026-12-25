//! A tiny HTTP server, so that tests go over a real connection.
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

pub struct Asked { pub path: String, pub key: String, pub etag: Option<String>, pub body: Value }

pub struct Server { pub url: String, pub asked: Arc<Mutex<Vec<Asked>>> }

impl Server {
    /// `answer` gives the whole answer. An empty one cuts the connection.
    pub fn start(answer: impl Fn(&Asked) -> String + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let list = asked.clone();
        std::thread::spawn(move || for stream in listener.incoming() {
            let mut read = BufReader::new(stream.unwrap());
            let (mut line, mut length) = (String::new(), 0);
            read.read_line(&mut line).unwrap();
            let mut a = Asked { path: line.split(' ').nth(1).unwrap_or("").into(), key: String::new(), etag: None, body: Value::Null };
            loop {
                let mut header = String::new();
                read.read_line(&mut header).unwrap();
                let Some((name, value)) = header.trim().split_once(": ") else { break };
                match name.to_lowercase().as_str() {
                    "content-length" => length = value.parse().unwrap(),
                    "x-app-key" => a.key = value.into(),
                    "if-none-match" => a.etag = Some(value.into()),
                    _ => {}
                }
            }
            let mut body = vec![0; length];
            read.read_exact(&mut body).unwrap();
            a.body = serde_json::from_slice(&body).unwrap_or_default();
            let text = answer(&a);
            list.lock().unwrap().push(a);
            let _ = read.into_inner().write_all(text.as_bytes());
        });
        Self { url, asked }
    }

    pub fn paths(&self) -> Vec<String> { self.asked.lock().unwrap().iter().map(|a| a.path.clone()).collect() }
}

pub fn answer(status: u16, headers: &str, body: &str) -> String { format!("HTTP/1.1 {status} X\r\n{headers}connection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len()) }

/// What Dwell answers when all is well.
pub fn good(a: &Asked) -> String {
    let body = match a.path.as_str() {
        "/v1/batch" => serde_json::json!({ "batch": a.body["batch"], "accepted": a.body["events"].as_array().unwrap().len(), "refused": [] }),
        "/v1/identify" => serde_json::json!({ "visitor": a.body["visitor"] }),
        "/v1/consent" => serde_json::json!({ "install": a.body["install"], "refused_purposes": [] }),
        "/v1/feedback" => serde_json::json!({ "id": a.body["id"] }),
        _ => serde_json::json!({ "values": {} }),
    };
    answer(200, "", &body.to_string())
}
