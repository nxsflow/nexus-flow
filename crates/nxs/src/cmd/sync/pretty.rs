//! The screen of `nxs sync` (NXS-333, card B8): a first line like a traffic light, the member's
//! fields aligned, then each space whose changes the relay refused, with what to do, and each
//! space the member is not in, which the sync did not wait for (NXS-652).

use super::{Refused, Status};
use crate::cmd::pretty::{count, fields, short, space};
use crate::output::Style;

/// The indent of a refusal's second line, under its first's text.
const UNDER_REFUSED: &str = "           ";

/// The indent of a space not added's second line, under its first's text.
const UNDER_NOT_ADDED: &str = "             ";

/// `status` as the pretty format prints it.
pub fn status(status: &Status, style: &Style) -> String {
    let mut text = light(status, style);
    text.push_str("\n\n");
    let none = |what: &str| style.dim(what);
    text.push_str(&fields(
        style,
        &[
            (
                "member",
                status
                    .member
                    .as_deref()
                    .map_or_else(|| none("none yet"), |m| short(style, m)),
            ),
            (
                "relay",
                status.relay.clone().unwrap_or_else(|| none("none")),
            ),
            (
                "last sync",
                status
                    .synced_at
                    .as_deref()
                    .map_or_else(|| none("never"), |at| style.ago(at)),
            ),
            ("unconfirmed", status.unconfirmed.to_string()),
        ],
    ));
    if status.sign_in == Some("required") {
        text.push_str(&format!(
            "\n  sign-in  {}\n",
            style.dim("gone: run nxs sign-in again, so the relay takes your changes")
        ));
    }
    if let Some(admission) = &status.admission {
        text.push_str(&format!(
            "\n  admission  {}\n",
            style.dim(&format!("manufakt.io's relayApi.admission {admission}"))
        ));
    }
    if !status.refused.is_empty() {
        text.push('\n');
    }
    for refused in &status.refused {
        text.push_str(&format!(
            "  refused  space {}  {}, first with {}{}\n",
            space(style, &refused.space),
            count(refused.changes, "change", "changes"),
            refused.code,
            refused
                .reason
                .map(|why| format!(": {why}"))
                .unwrap_or_default()
        ));
        text.push_str(&format!(
            "{UNDER_REFUSED}{}\n",
            style.dim(&what_to_do(refused))
        ));
    }
    if !status.not_added.is_empty() {
        text.push('\n');
    }
    for not_added in &status.not_added {
        text.push_str(&format!(
            "  not added  space {}  {}\n{UNDER_NOT_ADDED}{}\n",
            space(style, &not_added.space),
            not_added.kind,
            style.dim(&not_added.hint)
        ));
    }
    if let Some(stale) = &status.coordination_file_stale {
        text.push_str(&format!(
            "\n  coordination  space {}  nexus-flow.toml named {}\n{UNDER_NOT_ADDED}{}\n",
            space(style, &stale.record),
            stale.file.as_deref().unwrap_or("none"),
            style.dim(&stale.hint)
        ));
    }
    text
}

/// The first line: red when the relay refused changes, dim in an island, yellow while changes
/// wait to be confirmed, and green in sync.
fn light(status: &Status, style: &Style) -> String {
    let refused: u64 = status.refused.iter().map(|r| r.changes).sum();
    if refused > 0 {
        style.failed(&format!(
            "✗ {} refused by the relay",
            count(refused, "change", "changes")
        ))
    } else if status.relay.is_none() {
        style.dim("island — no relay set")
    } else if status.unconfirmed > 0 {
        style.caution(&format!(
            "○ {} not confirmed yet",
            count(status.unconfirmed, "change", "changes")
        ))
    } else {
        style.ok("✓ in sync")
    }
}

/// What a person does about a refusal, by the relay's code.
fn what_to_do(refused: &Refused) -> String {
    let next = match refused.code.as_str() {
        "not_a_member" => "; ask pm to add this member",
        "not_allowed" => "; add the account to the relay's allowlist: nxs account identity",
        "admission_failed" | "admission_invalid" | "admission_refused" => {
            "; the next nxs sync asks for an admission again"
        }
        _ => "",
    };
    format!("they stay on this device{next}")
}
