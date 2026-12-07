//! What the self-update tests share (NXS-355): an `/updater` and its downloads on a loopback port,
//! so that no test reaches the network, and a release tarball signed with a key made for the test,
//! as v1's tests do it, so that the production key is never needed.

#![allow(dead_code)]

use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};

/// An updater on loopback. Every request's path and query is recorded, in order.
pub struct Updater {
    pub base: String,
    pub requests: Arc<Mutex<Vec<String>>>,
}

impl Updater {
    /// The requests the updater saw, in order.
    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

/// What `/updater` answers.
#[derive(Clone)]
pub enum Offer {
    /// HTTP 204: nothing newer on the channel.
    Nothing,
    /// HTTP 200 with this version, served from `/download/nxs.tar.gz` on the same origin, with
    /// `sha256` and `signature` as the body carries them.
    Release {
        version: String,
        tarball: Vec<u8>,
        sha256: String,
        signature: String,
    },
    /// HTTP 200 with this version, its download on another origin.
    Elsewhere { version: String },
}

/// Starts an updater on a loopback port that answers `offer` to every `/updater` request.
pub fn spawn(offer: Offer) -> Updater {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&requests);
    let origin = base.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let Some(path) = request_path(&mut stream) else {
                continue;
            };
            seen.lock().unwrap().push(path.clone());
            let (status, body) = answer(&offer, &origin, &path);
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
            let _ = stream.flush();
        }
    });
    Updater { base, requests }
}

/// The request line's path, read up to the end of the headers.
fn request_path(stream: &mut std::net::TcpStream) -> Option<String> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).ok()? == 0 {
            return None;
        }
        head.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&head);
    text.lines().next()?.split(' ').nth(1).map(str::to_owned)
}

fn answer(offer: &Offer, origin: &str, path: &str) -> (&'static str, Vec<u8>) {
    match (offer, path) {
        (Offer::Nothing, p) if p.starts_with("/updater") => ("204 No Content", Vec::new()),
        (
            Offer::Release {
                version,
                sha256,
                signature,
                ..
            },
            p,
        ) if p.starts_with("/updater") => (
            "200 OK",
            body(
                version,
                &format!("{origin}/download/nxs.tar.gz"),
                sha256,
                signature,
            ),
        ),
        (Offer::Release { tarball, .. }, "/download/nxs.tar.gz") => ("200 OK", tarball.clone()),
        (Offer::Elsewhere { version }, p) if p.starts_with("/updater") => (
            "200 OK",
            body(version, "http://203.0.113.9/nxs.tar.gz", "00", "unused"),
        ),
        _ => ("404 Not Found", Vec::new()),
    }
}

fn body(version: &str, url: &str, sha256: &str, signature: &str) -> Vec<u8> {
    serde_json::json!({
        "version": version,
        "pub_date": "2026-12-07T00:00:00Z",
        "notes": "a newer build",
        "url": url,
        "sha256": sha256,
        "signature": signature,
    })
    .to_string()
    .into_bytes()
}

/// A gzip tar holding `members`.
pub fn tar_gz(members: &[(&str, &[u8])]) -> Vec<u8> {
    use flate2::{write::GzEncoder, Compression};
    let mut out = Vec::new();
    {
        let encoder = GzEncoder::new(&mut out, Compression::default());
        let mut builder = tar::Builder::new(encoder);
        for (name, bytes) in members {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, name, *bytes).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap();
    }
    out
}

/// A release tarball signed with a fresh key.
pub struct Signed {
    pub tarball: Vec<u8>,
    pub sha256: String,
    pub signature: String,
    pub public_key: String,
}

/// `tarball`, signed with a key made for this call.
pub fn sign(tarball: Vec<u8>) -> Signed {
    let minisign::KeyPair { pk, sk } = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let signature = minisign::sign(
        None,
        &sk,
        Cursor::new(&tarball),
        Some("trusted"),
        Some("untrusted"),
    )
    .unwrap()
    .into_string();
    Signed {
        sha256: sha256_hex(&tarball),
        tarball,
        signature,
        public_key: pk.to_base64(),
    }
}

/// The lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A fresh folder for one test.
pub fn scratch(test: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("nxs-v2-self-update-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}
