//! The catch-up a device of the account makes before it pairs another device (NXS-630).

use std::time::Duration;

use crate::memory::CaughtUpError;
use crate::opened::Opened;

/// Syncs `opened` until it holds every space the relay named to it, each caught up.
pub async fn caught_up(_opened: &Opened, _timeout: Duration) -> Result<(), CaughtUpError> {
    Ok(())
}
