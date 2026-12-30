//! GENESIS in the repository space (RFC 0004, "GENESIS in the repository space"; NXS-426): one
//! `genesisText` object per repository space, whose body is rich text. [`copy`] writes the base
//! branch's `factory/GENESIS.md` into it, the whole file once and from then on the smallest edits
//! of the blocks each change touches, and writes edits made in the space into the working tree's
//! file; [`read`] gives it to a reader, manufakt.io among them, with
//! or without a checkout.
//!
//! The file on the base branch stays the truth: [`copy`] reads it from the local git, never from
//! the working tree, and writes nothing into git.

pub(crate) mod blocks;
mod copy;
mod error;
mod file;
pub(crate) mod mark;
mod read;
pub(crate) mod render;
mod source;
mod writer;

pub use copy::copy;
pub use error::GenesisTextError;
pub use read::read;
pub(crate) use source::utc;
pub use source::PATH;

/// The collection that holds GENESIS in the repository space.
pub(crate) const COLLECTION: &str = "genesisText";

/// GENESIS as the repository space holds it (RFC 0004, "The collection").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Genesis {
    /// The object's id, 32 lowercase hex digits, by which an editor opens the body.
    pub id: String,
    /// The body, as NoCentralDB's rendering writes it.
    pub markdown: String,
    /// The base branch's commit whose GENESIS the body last took changes from.
    pub commit: String,
    /// That commit's committer date, in UTC, `YYYY-MM-DDTHH:MM:SSZ`.
    pub committed_at: String,
    /// That commit's title.
    pub subject: String,
    /// The base branch it was read from.
    pub base: String,
    /// When nexus-flow last wrote a change from git into the body, in UTC.
    pub copied_at: String,
    /// The member that wrote that change.
    pub author: String,
    /// When the object was created, in UTC.
    pub created_at: String,
}

/// What the step from git into the space did (RFC 0004, "Output", `space`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenesisSpace {
    /// A change from git was written into the body, or the body was created.
    Written,
    /// The body already holds the base branch's GENESIS.
    Current,
    /// This member's base branch is older than the body's `commit`; nothing written.
    Behind,
    /// The base branch is missing from the local git, or has no `factory/GENESIS.md`.
    Missing,
    /// The file holds Markdown the rich text cannot hold, such as an image or HTML other than the
    /// mark; nothing written.
    Unsupported,
    /// This member does not write changes from git (RFC 0004, "One writer from git").
    NotWriter,
}

impl GenesisSpace {
    /// The state's name, as JSON writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            GenesisSpace::Written => "written",
            GenesisSpace::Current => "current",
            GenesisSpace::Behind => "behind",
            GenesisSpace::Missing => "missing",
            GenesisSpace::Unsupported => "unsupported",
            GenesisSpace::NotWriter => "not_writer",
        }
    }
}

/// What the step from the space into the local file did (RFC 0004, "Output", `file`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenesisFile {
    /// Edits made in the space were written into the working tree's file.
    Written,
    /// The working tree holds every edit made in the space, or there is none.
    Current,
    /// The working tree changed a block the space changed too; nothing written into that block.
    LocalChanges,
    /// Nothing compared: this member's git is behind the body's `commit`, or there is no body.
    Skipped,
}

impl GenesisFile {
    /// The state's name, as JSON writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            GenesisFile::Written => "written",
            GenesisFile::Current => "current",
            GenesisFile::LocalChanges => "local_changes",
            GenesisFile::Skipped => "skipped",
        }
    }
}

/// What [`copy`] reports: what each step did, and GENESIS as the space holds it afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copied {
    pub space: GenesisSpace,
    pub file: GenesisFile,
    /// `None` when the space holds no GENESIS.
    pub genesis: Option<Genesis>,
}
