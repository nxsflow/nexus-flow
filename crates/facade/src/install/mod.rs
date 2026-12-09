//! Installing the shipped defaults (RFC 0006, "Installing the shipped defaults"; RFC 0004,
//! "Installing the template"): the states of a shipped file, the CODEOWNERS report, the install
//! of the factory's defaults, and the `nxs prime` line in `AGENTS.md` with its import into
//! `CLAUDE.md` (RFC 0001, "Creating and finding a space"). It touches only files, never
//! NoCentralDB, and never writes CODEOWNERS.

pub mod agents_md;
pub mod codeowners;
mod embedded;
pub mod factory;
pub mod shipped;
