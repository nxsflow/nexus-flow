//! The store's clock (NXS-398): the wall clock, the moments of a wait's deadline, and the sleep
//! between a wait's polls, behind one module so that the source can be swapped. Natively they are
//! `SystemTime`, `std::time::Instant` and a sleep of the thread, as before. On wasm32, where
//! `SystemTime::now` and `Instant::now` panic and a worker's thread must not block, they are the
//! global's `Date.now()`, `performance.now()` and `setTimeout`, in a window or a worker, through
//! `js_sys`, as the SDK's own timers are.

use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use std::time::Instant;

#[cfg(target_arch = "wasm32")]
pub(crate) use browser::Instant;

/// The time since the Unix epoch by the wall clock, or zero for a clock set before it.
pub(crate) fn since_epoch() -> Duration {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
    }
    #[cfg(target_arch = "wasm32")]
    {
        Duration::from_secs_f64(js_sys::Date::now().max(0.0) / 1000.0)
    }
}

/// Waits for at least `duration`: natively by sleeping the thread, in the browser on a timer that
/// leaves the thread to the event loop.
pub(crate) async fn sleep(duration: Duration) {
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::sleep(duration);
    #[cfg(target_arch = "wasm32")]
    browser::sleep(duration).await;
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::ops::Add;
    use std::time::Duration;

    use js_sys::{Function, Promise, Reflect};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    /// A moment on the global's monotonic clock, `performance.now()`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub(crate) struct Instant(Duration);

    impl Instant {
        /// Now.
        pub(crate) fn now() -> Instant {
            Instant(Duration::from_secs_f64(now_millis().max(0.0) / 1000.0))
        }

        /// How long ago this was, or zero when it is still ahead.
        pub(crate) fn elapsed(&self) -> Duration {
            Instant::now().0.saturating_sub(self.0)
        }
    }

    impl Add<Duration> for Instant {
        type Output = Instant;

        fn add(self, duration: Duration) -> Instant {
            Instant(self.0 + duration)
        }
    }

    /// `performance.now()` in milliseconds, or `Date.now()` where the global has no
    /// `performance`.
    fn now_millis() -> f64 {
        let global = js_sys::global();
        let performance = Reflect::get(&global, &JsValue::from_str("performance")).ok();
        let now = performance.as_ref().and_then(|performance| {
            let now = Reflect::get(performance, &JsValue::from_str("now")).ok()?;
            now.dyn_into::<Function>()
                .ok()?
                .call0(performance)
                .ok()?
                .as_f64()
        });
        now.unwrap_or_else(js_sys::Date::now)
    }

    /// Waits until `duration` has passed by [`Instant`]. A timer may fire a little before its
    /// delay by `performance.now()`, so the wait goes on until the time has passed.
    pub(crate) async fn sleep(duration: Duration) {
        let deadline = Instant::now() + duration;
        loop {
            let left = deadline.0.saturating_sub(Instant::now().0);
            if left.is_zero() {
                return;
            }
            timer(left).await;
        }
    }

    /// One timer of the global's `setTimeout` for `duration`, rounded up to whole milliseconds.
    async fn timer(duration: Duration) {
        let millis = duration.as_micros().div_ceil(1000).min(i32::MAX as u128) as f64;
        let promise = Promise::new(&mut |resolve, _| {
            let global = js_sys::global();
            let set_timeout = Reflect::get(&global, &JsValue::from_str("setTimeout"))
                .ok()
                .and_then(|f| f.dyn_into::<Function>().ok());
            match set_timeout {
                Some(set_timeout) => {
                    let _ = set_timeout.call2(&global, &resolve, &JsValue::from_f64(millis));
                }
                None => {
                    let _ = resolve.call0(&JsValue::UNDEFINED);
                }
            }
        });
        let _ = JsFuture::from(promise).await;
    }
}

#[cfg(test)]
mod tests;
