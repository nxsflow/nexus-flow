//! Starting a role session (RFC 0001, "Starting a role session", "The local data on disk"): the
//! session's member is a sub-agent whose database and key file `start` creates under
//! `sessions/<session id>/` in the data directory, and its invitation holds its member id's
//! public keys only, nothing secret.

mod common;

use std::fs;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::member_select::{RunAs, SessionFiles};
use nexus_flow_store::opened;
use nexus_flow_store::session::{self, SessionError};
use nexus_flow_store::space::init;
use nocentraldb::Invitation;

/// The standard and URL-safe base64 alphabets, the one an invitation's text is written in last.
const STANDARD: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL_SAFE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// `bytes` in `alphabet`, without padding.
fn base64(bytes: &[u8], alphabet: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - chunk.len()));
        for i in 0..=chunk.len() {
            out.push(alphabet[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

/// `text`, unpadded base64url, as bytes.
fn unbase64(text: &str) -> Vec<u8> {
    let mut bits = 0u32;
    let mut held = 0;
    let mut out = Vec::new();
    for c in text.bytes() {
        let value = URL_SAFE.iter().position(|a| *a == c).expect("base64url") as u32;
        bits = bits << 6 | value;
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held) as u8);
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn starting_creates_the_sessions_database_and_key_file_and_runs_it() {
    let base = scratch("session-start-files");
    let data = data_dir(&base.join("data"));
    block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();

    let started = block_on(session::start(&base.join("repo"), &data)).unwrap();

    let files = SessionFiles::of(&data, &started.session);
    assert_eq!(
        files.folder,
        data.root().join("sessions").join(started.session.as_str())
    );
    assert!(files.running(), "{files:?}");
    assert!(started.invitation.starts_with("ncdb-invite-1:"));
    let invitation: Invitation = started.invitation.parse().unwrap();
    assert_eq!(
        started.member.as_deref(),
        Some(invitation.member().to_string().as_str()),
        "the session knows its member id before pm adds it (R16)"
    );
    let opened = block_on(opened::repository_as(
        &base.join("repo"),
        &data,
        RunAs::Session(started.session.clone()),
    ));
    assert!(opened.is_ok(), "the started session does not run");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn two_starts_are_two_sessions_with_two_invitations() {
    let base = scratch("session-start-two");
    let data = data_dir(&base.join("data"));
    block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();

    let first = block_on(session::start(&base.join("repo"), &data)).unwrap();
    let second = block_on(session::start(&base.join("repo"), &data)).unwrap();

    assert_ne!(first.session, second.session);
    assert_ne!(first.invitation, second.invitation);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_invitation_holds_no_key_material() {
    let base = scratch("session-start-secret");
    let data = data_dir(&base.join("data"));
    block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();

    let started = block_on(session::start(&base.join("repo"), &data)).unwrap();

    // A key file of format 2: 16 bytes of magic, the format byte, then the member's signing
    // secret and agreement secret, 32 bytes each.
    let record = fs::read(SessionFiles::of(&data, &started.session).keys).unwrap();
    let secrets = [&record[17..49], &record[49..81]];
    let text = &started.invitation;
    let bytes = unbase64(text.strip_prefix("ncdb-invite-1:").unwrap());
    for secret in secrets {
        assert!(
            !bytes.windows(32).any(|w| w == secret),
            "a secret in the invitation's bytes"
        );
        for encoded in [
            hex(secret),
            base64(secret, STANDARD),
            base64(secret, URL_SAFE),
        ] {
            assert!(
                !text.contains(&encoded[..40]),
                "a secret in the invitation's text"
            );
        }
    }
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_data_directory_inside_the_repository_is_refused_and_nothing_is_created() {
    let base = scratch("session-start-inside");
    let outside = data_dir(&base.join("data"));
    block_on(init(&base.join("repo"), &outside, keys(&outside))).unwrap();
    let data = data_dir(&base.join("repo").join("data"));

    let started = block_on(session::start(&base.join("repo"), &data));

    assert!(matches!(started, Err(SessionError::Open(_))), "{started:?}");
    assert!(!data.root().exists());
    fs::remove_dir_all(&base).unwrap();
}
