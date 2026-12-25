//! SIGINT and SIGTERM while a command holds something it must end itself before the process
//! ends, such as `nxs session request-pairing`'s open request at the relay (NXS-632).
//!
//! While a [`Held`] lives, the first SIGINT or SIGTERM asks the command to stop instead of ending
//! the process: the command sees it through [`Held::asked`], ends what it holds and returns. A
//! command that has not ended [`BOUND`] after the signal is ended as the signal asked, with exit
//! code 128 plus the signal's number, and a line on stderr. A second signal, and any signal while
//! nothing is held, ends the process as it would have without `nxs`. On Windows nothing is
//! installed, and Ctrl-C ends the process as before.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::task::{Context, Waker};
use std::time::{Duration, Instant};

/// How long a command may take to end what it holds after the signal, before the process ends.
pub const BOUND: Duration = Duration::from_secs(5);

/// How often the watch looks whether a signal arrived, since a signal handler may not wake a
/// task itself.
const LOOK: Duration = Duration::from_millis(50);

/// Whether a command holds the signals.
static HELD: AtomicBool = AtomicBool::new(false);
/// The signal that asked the holding command to stop; 0 while none did.
static ASKED: AtomicI32 = AtomicI32::new(0);
/// Which hold the watch thread serves, so a watch of an earlier hold ends.
static HOLD: AtomicU64 = AtomicU64::new(0);
/// The task that waits on [`Held::asked`].
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

/// Asks the command that holds the signals to stop, as the signal handler does for `signal`:
/// `true` when a command holds them and no signal asked yet; `false` when the process is to end
/// as the signal would have ended it. It only touches atomics, so a signal handler may call it.
pub fn ask(signal: i32) -> bool {
    HELD.load(Ordering::SeqCst)
        && ASKED
            .compare_exchange(0, signal, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
}

/// The signals held from now on, until the guard drops (see the module).
pub(crate) fn hold() -> Held {
    install();
    ASKED.store(0, Ordering::SeqCst);
    let hold = HOLD.fetch_add(1, Ordering::SeqCst) + 1;
    HELD.store(true, Ordering::SeqCst);
    let watch = std::thread::Builder::new()
        .name("nxs-signal-watch".to_owned())
        .spawn(move || watch(hold));
    // Without its watch a held signal still stops the command at its next look, only not woken.
    drop(watch);
    Held { hold }
}

/// The signals held, from [`hold`].
#[derive(Debug)]
pub(crate) struct Held {
    hold: u64,
}

impl Held {
    /// Whether a signal asked the command to stop; the task of `cx` is woken once one does.
    pub fn asked(&self, cx: &Context<'_>) -> bool {
        *WAKER.lock().unwrap_or_else(|e| e.into_inner()) = Some(cx.waker().clone());
        self.asked_now()
    }

    /// Whether a signal asked the command to stop.
    pub fn asked_now(&self) -> bool {
        ASKED.load(Ordering::SeqCst) != 0
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if HOLD.load(Ordering::SeqCst) == self.hold {
            HELD.store(false, Ordering::SeqCst);
            WAKER.lock().unwrap_or_else(|e| e.into_inner()).take();
        }
    }
}

/// Wakes the holding task once a signal asked, and ends the process when the command has not
/// ended [`BOUND`] after it; returns once the hold `hold` ended.
fn watch(hold: u64) {
    let mut since: Option<Instant> = None;
    loop {
        std::thread::sleep(LOOK);
        if !HELD.load(Ordering::SeqCst) || HOLD.load(Ordering::SeqCst) != hold {
            return;
        }
        let signal = ASKED.load(Ordering::SeqCst);
        if signal == 0 {
            continue;
        }
        match since {
            None => {
                since = Some(Instant::now());
                if let Some(waker) = WAKER.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    waker.wake();
                }
            }
            Some(at) if at.elapsed() >= BOUND => {
                eprintln!("nxs: stopped by signal {signal} before it could end what it holds; a pairing request it leaves open at the relay lapses on its own, and the next nxs session request-pairing says until when");
                std::process::exit(128 + signal);
            }
            Some(_) => {}
        }
    }
}

/// Installs the handler of SIGINT and SIGTERM once: a signal [`ask`] takes stops the holding
/// command; any other ends the process as the signal's default action does.
#[cfg(unix)]
fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        for signal in [libc::SIGINT, libc::SIGTERM] {
            // SAFETY: the action touches only atomics, then resets the signal to its default
            // action and raises it again, which are async-signal-safe.
            let installed = unsafe {
                signal_hook_registry::register(signal, move || {
                    if !ask(signal) {
                        libc::signal(signal, libc::SIG_DFL);
                        libc::raise(signal);
                    }
                })
            };
            // A handler that could not be installed leaves the signal's default action.
            drop(installed);
        }
    });
}

#[cfg(not(unix))]
fn install() {}
