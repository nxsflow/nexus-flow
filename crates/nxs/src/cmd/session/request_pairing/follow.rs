//! Following the session's request on manufakt.io's page (RFC 0012, "A cloud session starts a
//! project"; NXS-606): the lines the request's events print, and, for a checkout whose
//! `nexus-flow.toml` names an account, the watch for the account the page signs while the request
//! waits.
//!
//! With a committed account the request is posted at once, so the person can still accept it in a
//! terminal with `nxs member requests` (RFC 0011's way), and the link is printed as well. The
//! session goes on asking manufakt.io's backend for the account the page signs. A signed account
//! other than the committed one withdraws the request and ends with `forbidden`. The same account
//! makes the run the page's: `paired` names the spaces the page added the session to, and no
//! `confirm` line follows. Without a
//! signed account, RFC 0011's `paired` and `confirm` lines follow, as before.

use std::future::{poll_fn, Future};
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::task::{Poll, Waker};
use std::time::SystemTime;

use nexus_flow_facade::{Engine, Error, PairingEvent, PairingRequested};

use super::challenged;
use super::left_open::LeftOpen;
use super::page::{asked, Line, Signed, POLL};
use super::write;
use crate::error::{CliError, Kind};
use crate::interrupt::Held;
use crate::manufaktio::Host;
use crate::output::Format;

/// The account the page signed, handed from the thread that asks the backend to the one that
/// follows the request.
#[derive(Default)]
pub struct Watch {
    found: Mutex<Option<String>>,
    waker: Mutex<Option<Waker>>,
    stop: AtomicBool,
}

impl Watch {
    /// Asks the backend for the account the page signed every [`POLL`] until it holds, `until`
    /// passes, the backend refuses, or [`Watch::stop`] is called; hands a signed account on.
    pub fn run(&self, host: &dyn Host, signed: &Signed<'_>, until: SystemTime) {
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return;
            }
            match asked(signed) {
                Ok(Some(identity)) => {
                    *self.found.lock().unwrap_or_else(|e| e.into_inner()) = Some(identity);
                    if let Some(waker) = self.waker.lock().unwrap_or_else(|e| e.into_inner()).take()
                    {
                        waker.wake();
                    }
                    return;
                }
                Ok(None) => {}
                // A terminal can still accept the request: a backend that refuses only ends the
                // watch.
                Err(_) => return,
            }
            if host.now() + POLL > until {
                return;
            }
            host.sleep(POLL);
        }
    }

    /// Ends the watch at its next question.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// What came first: the request's next event, the account the page signed, or a signal.
enum Step<T> {
    Event(Option<T>),
    Signed(String),
    Interrupted,
}

/// Prints the lines of `requested`, posted to `identity`, as its events come. `watch` is the watch
/// of a committed account (see the module); `None` when the page signed `identity` already. Gives
/// the session's member once it was paired on the page, whose `paired` line the caller prints when
/// the spaces the page added it to have arrived ([`super::page`]); RFC 0011's `paired` and
/// `confirm` lines it prints itself.
///
/// The request is recorded in `left_open` while it waits. A signal `held` takes withdraws it and
/// ends with `pairing_expired`, which says so ([`crate::interrupt`]; NXS-632).
pub async fn follow(
    engine: &Engine,
    mut requested: PairingRequested<'_>,
    (session, identity): (&str, &str),
    (watch, held, left_open): (Option<&Watch>, &Held, &LeftOpen),
    (format, out): (Format, &mut dyn std::io::Write),
) -> Result<Option<String>, CliError> {
    let mut on_the_page = watch.is_none();
    let mut watch = watch;
    let mut paired = None;
    loop {
        let step = {
            let mut next = pin!(requested.next());
            poll_fn(|cx| {
                if held.asked(cx) {
                    return Poll::Ready(Step::Interrupted);
                }
                if let Some(w) = watch {
                    *w.waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(cx.waker().clone());
                    if let Some(signed) = w.found.lock().unwrap_or_else(|e| e.into_inner()).take() {
                        return Poll::Ready(Step::Signed(signed));
                    }
                }
                next.as_mut().poll(cx).map(Step::Event)
            })
            .await
        };
        let event = match step {
            Step::Signed(signed) if signed == identity => {
                on_the_page = true;
                watch = None;
                continue;
            }
            Step::Signed(_) => {
                requested.withdraw().await;
                return Err(CliError {
                    kind: Kind::Forbidden,
                    msg: "you confirmed this session on manufakt.io's page with another account than the one this project uses ([sync] account in nexus-flow.toml), so this session withdrew its request: it joins only the project's account. On the page, choose \"Sign in with another account\" and sign in with the project's account, then run nxs session request-pairing again".to_owned(),
                });
            }
            Step::Interrupted => {
                requested.withdraw().await;
                return Err(CliError {
                    kind: Kind::PairingExpired,
                    msg: "stopped by a signal while it waited: this session withdrew its pairing request at the relay, so nxs session request-pairing can ask again at once".to_owned(),
                });
            }
            Step::Event(None) => break,
            Step::Event(Some(event)) => event.map_err(|e| CliError::from(Error::Pairing(e)))?,
        };
        match event {
            PairingEvent::Waiting(w) => {
                left_open.open(&w.until);
                write(
                    out,
                    &Line::Waiting {
                        session: w.session.to_string(),
                        state: "waiting",
                        account_identity: identity.to_owned(),
                        until: w.until,
                    },
                )
            }
            PairingEvent::Challenged { session, challenge } => {
                let line = challenged::line(format, &session.to_string(), &challenge);
                // A reader that went away still leaves the request to be answered here.
                let _ = out.write_all(line.as_bytes()).and_then(|()| out.flush());
            }
            PairingEvent::Paired(p) => paired = Some(p),
        }
    }
    drop(requested);
    let Some(paired) = paired else {
        return Ok(None);
    };
    if on_the_page {
        return Ok(Some(paired.member));
    }
    write(
        out,
        &super::Line::Paired {
            session: paired.session.to_string(),
            state: "paired",
            member: paired.member,
            invitation: paired.invitation,
        },
    );
    write(out, &super::confirm(engine, session.to_owned(), identity)?);
    Ok(None)
}
