//! The store's clock natively: the system clock, `std::time::Instant` and a sleep of the thread,
//! as the store used them before the browser build (NXS-398).

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{since_epoch, sleep, Instant};

/// Polls `future` until it is ready. The native sleep blocks the thread, so it is ready at the
/// first poll.
fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
    }
}

fn system() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap()
}

#[test]
fn since_epoch_is_the_system_clock() {
    let before = system();
    let now = since_epoch();
    let after = system();

    assert!(
        before <= now && now <= after,
        "{before:?} <= {now:?} <= {after:?}"
    );
}

#[test]
fn sleep_waits_at_least_its_duration() {
    let start = std::time::Instant::now();

    block_on(sleep(Duration::from_millis(30)));

    assert!(start.elapsed() >= Duration::from_millis(30));
}

#[test]
fn a_deadline_is_passed_only_once_its_duration_has_elapsed() {
    let start = Instant::now();
    let deadline = start + Duration::from_millis(30);
    assert!(Instant::now() < deadline);

    block_on(sleep(Duration::from_millis(30)));

    assert!(Instant::now() >= deadline);
    assert!(start.elapsed() >= Duration::from_millis(30));
}
