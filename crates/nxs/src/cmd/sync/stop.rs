//! The person's Ctrl-C while the setup holds something it must end itself before the run ends,
//! such as its own pairing wait with the page's hand-off still open (RFC 0012, "Neither is a device
//! yet"; NXS-573). While a [`Stop`] is held, Ctrl-C asks it to stop instead of ending the process,
//! and the setup withdraws the wait, answers the page and ends the run with the pairing's code.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

/// Whether Ctrl-C is held, and whether the person pressed it while it was.
#[derive(Debug, Default)]
pub struct Stop {
    held: AtomicBool,
    asked: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

impl Stop {
    /// Holds Ctrl-C from now on, until the guard drops.
    pub fn hold(self: &Arc<Self>) -> Held {
        self.asked.store(false, Ordering::SeqCst);
        self.held.store(true, Ordering::SeqCst);
        Held(Arc::clone(self))
    }

    /// Takes the person's Ctrl-C: `true` when it is held, which then asks to stop; `false` when the
    /// process is to end as the signal would have ended it.
    pub fn take(&self) -> bool {
        if !self.held.load(Ordering::SeqCst) {
            return false;
        }
        self.asked.store(true, Ordering::SeqCst);
        if let Some(waker) = self.waker.lock().unwrap_or_else(|e| e.into_inner()).take() {
            waker.wake();
        }
        true
    }
}

/// Ctrl-C held, as a future that resolves once the person pressed it.
#[derive(Debug)]
pub struct Held(Arc<Stop>);

impl Future for Held {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let stop = &self.0;
        *stop.waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(cx.waker().clone());
        match stop.asked.load(Ordering::SeqCst) {
            true => Poll::Ready(()),
            false => Poll::Pending,
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.0.held.store(false, Ordering::SeqCst);
    }
}
