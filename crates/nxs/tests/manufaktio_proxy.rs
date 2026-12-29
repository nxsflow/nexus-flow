//! NXS-514: `nxs` reaches manufakt.io, its broker and the release origin through the proxy the
//! environment names, as a Claude Code cloud session needs: there, every connection out goes
//! through the CONNECT proxy in `HTTPS_PROXY`, and no name resolves directly.
//!
//! The proxy here is a local one that records the request line of every connection and answers
//! `502`, so no test touches the network: the hosts are under `.invalid`, which never resolves, so
//! a call that bypassed the proxy fails on its name and leaves no line behind.
//!
//! `nxs` reads the proxy from the environment once per process, so every test in this file shares
//! the one environment [`proxy`] sets up.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use nxs::manufaktio::broker::{self, BrokerError, Endpoints};
use nxs::manufaktio::{backend, device_code, Stage};
use nxs::self_update::Updater;

/// The host the environment exempts in `NO_PROXY`.
const DIRECT: &str = "direct.nxs-514.invalid";

/// The request lines the proxy received, in order.
type Lines = Arc<Mutex<Vec<String>>>;

/// The proxy's request lines, after pointing `HTTPS_PROXY` and `HTTP_PROXY` at it and exempting
/// [`DIRECT`] in `NO_PROXY`.
fn proxy() -> &'static Lines {
    static LINES: OnceLock<Lines> = OnceLock::new();
    LINES.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind the proxy");
        let address = format!("http://{}", listener.local_addr().expect("its address"));
        let lines: Lines = Arc::default();
        let seen = Arc::clone(&lines);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let seen = Arc::clone(&seen);
                thread::spawn(move || answer(stream, &seen));
            }
        });
        for name in [
            "ALL_PROXY",
            "all_proxy",
            "https_proxy",
            "http_proxy",
            "no_proxy",
        ] {
            std::env::remove_var(name);
        }
        std::env::set_var("HTTPS_PROXY", &address);
        std::env::set_var("HTTP_PROXY", &address);
        std::env::set_var("NO_PROXY", DIRECT);
        lines
    })
}

/// Records the request line of `stream` and refuses it, as a proxy that cannot reach the host.
fn answer(stream: TcpStream, seen: &Lines) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    seen.lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(line.trim_end().to_owned());
    let mut header = String::new();
    while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
        header.clear();
    }
    let _ = reader
        .get_mut()
        .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
}

/// The request lines the proxy received so far.
fn seen() -> Vec<String> {
    proxy().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Whether the proxy was asked to connect to `host` on port 443.
fn tunnelled(host: &str) -> bool {
    let wanted = format!("CONNECT {host}:443 ");
    seen().iter().any(|line| line.starts_with(&wanted))
}

/// A stage whose every endpoint is on `host`.
fn stage(host: &str) -> Stage {
    Stage {
        name: "staging".to_owned(),
        issuer: format!("https://{host}"),
        client_id: "manufaktio-desktop".to_owned(),
        resource: format!("https://{host}/api"),
        backend: format!("https://{host}/aws-blocks/api"),
        connect: format!("https://{host}/connect"),
        relay: format!("wss://{host}/"),
    }
}

/// Endpoints whose every URL is on `host`.
fn endpoints(host: &str) -> Endpoints {
    Endpoints {
        authorization_endpoint: format!("https://{host}/authorize"),
        token_endpoint: format!("https://{host}/token"),
        revocation_endpoint: Some(format!("https://{host}/revoke")),
        device_authorization_endpoint: Some(format!("https://{host}/device")),
    }
}

#[test]
fn the_broker_s_discovery_goes_through_https_proxy() {
    proxy();
    let host = "id.discover.nxs-514.invalid";
    let result = broker::discover(&stage(host));
    assert!(
        matches!(result, Err(BrokerError::Unreachable(_))),
        "{result:?}"
    );
    assert!(tunnelled(host), "the proxy saw {:?}", seen());
}

#[test]
fn the_device_code_and_the_token_endpoint_go_through_https_proxy() {
    proxy();
    let host = "id.device.nxs-514.invalid";
    let _ = device_code::authorize(&stage(host), &endpoints(host), "coder", None);
    assert!(tunnelled(host), "the proxy saw {:?}", seen());

    let host = "id.token.nxs-514.invalid";
    let _ = broker::refresh(&stage(host), &endpoints(host), "a refresh token");
    assert!(tunnelled(host), "the proxy saw {:?}", seen());

    let host = "id.revoke.nxs-514.invalid";
    let _ = broker::revoke_as(&endpoints(host), "nexus-flow-agent", "a refresh token");
    assert!(tunnelled(host), "the proxy saw {:?}", seen());
}

#[test]
fn the_backend_call_goes_through_https_proxy() {
    proxy();
    let host = "app.backend.nxs-514.invalid";
    let _ = backend::call(&stage(host), "an access token", "relayApi.token", &[]);
    assert!(tunnelled(host), "the proxy saw {:?}", seen());
}

#[test]
fn self_update_asks_the_release_origin_through_https_proxy() {
    proxy();
    let host = "updates.nxs-514.invalid";
    let dir = std::env::temp_dir().join(format!("nxs-514-{}", std::process::id()));
    let updater = Updater {
        base_url: format!("https://{host}"),
        config_dir: dir.join("config"),
        install_dir: PathBuf::from(&dir),
        public_key: None,
        current_version: "0.701.0".to_owned(),
    };
    let result = updater.run(None, true);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(result.is_err(), "{result:?}");
    assert!(tunnelled(host), "the proxy saw {:?}", seen());
}

#[test]
fn a_host_in_no_proxy_is_reached_without_the_proxy() {
    proxy();
    let result = broker::discover(&stage(DIRECT));
    assert!(
        matches!(result, Err(BrokerError::Unreachable(_))),
        "{result:?}"
    );
    let lines = seen();
    assert!(
        !lines.iter().any(|line| line.contains(DIRECT)),
        "the proxy saw {lines:?}"
    );
}

#[test]
fn a_loopback_broker_is_reached_without_the_proxy() {
    proxy();
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind the broker");
    let address = format!("http://{}", listener.local_addr().expect("its address"));
    let issuer = address.clone();
    thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else {
            return;
        };
        let mut reader = BufReader::new(stream);
        let mut header = String::new();
        while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
            header.clear();
        }
        let body = format!(
            r#"{{"authorization_endpoint":"{issuer}/authorize","token_endpoint":"{issuer}/token"}}"#
        );
        let _ = write!(
            reader.get_mut(),
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    });
    let mut local = stage("unused.nxs-514.invalid");
    local.issuer = address.clone();
    let found = broker::discover(&local).expect("the loopback broker answers directly");
    assert_eq!(found.token_endpoint, format!("{address}/token"));
}
