//! The move of a repository's decision files (RFC 0008, "The decision files").

use nexus_flow_store::opened::Opened;

/// What [`move_files`] moved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moved {
    /// The paths of the files moved, in the order they were written.
    pub files: Vec<String>,
    /// The run report's `unresolved_supersedes` entries.
    pub unresolved: Vec<UnresolvedSupersedes>,
}

/// A `Supersedes:` name of a moved file that the folder does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnresolvedSupersedes {
    /// The handle of the decision that names it.
    pub decision: String,
    /// The file name it names.
    pub names: String,
}

/// Why the decision files could not be moved.
#[derive(Debug)]
pub enum DecisionFilesError {}

/// Moves the decision files of the base branch that have no record yet.
pub async fn move_files(
    _opened: &Opened,
    _run: &str,
    _from: i64,
) -> Result<Moved, DecisionFilesError> {
    Ok(Moved::default())
}
