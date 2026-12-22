//! A merge of a second copy stopped half way (RFC 0012, "Nothing is lost if it stops"; NXS-554),
//! for the tests of `nxs sync` that carry it on.

use std::path::Path;

use crate::data_dir::DataDir;
use crate::open::DeviceKeys;
use crate::space_merge::{self, MergeError};

/// Runs the merge of the copy at or above `dir` into `into` and stops it after `after` changes;
/// whether it stopped before it was complete.
pub async fn stop_merge(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
    into: &str,
    after: usize,
) -> bool {
    matches!(
        space_merge::run_with(dir, data, keys, into, Some(after)).await,
        Err(MergeError::Stopped)
    )
}
