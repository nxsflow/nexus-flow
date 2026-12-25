//! SIGINT and SIGTERM while a command holds something it must end itself before the process
//! ends, such as `nxs session request-pairing`'s open request at the relay (NXS-632).

/// Asks the command that holds the signal to stop, as the signal handler does for `signal`:
/// `true` when a command holds it; `false` when the process is to end as the signal would have
/// ended it.
pub fn ask(_signal: i32) -> bool {
    false
}
