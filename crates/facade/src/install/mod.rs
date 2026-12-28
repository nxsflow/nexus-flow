//! Installing the shipped defaults (RFC 0006, "Installing the shipped defaults"; RFC 0004,
//! "Installing the template"): the states of a shipped file, the CODEOWNERS report, the install
//! of the factory's defaults, and the `nxs prime` line in `AGENTS.md` with its import into
//! `CLAUDE.md` (RFC 0001, "Creating and finding a space"). It never writes CODEOWNERS. Only
//! [`space`] writes into NoCentralDB: the factory's defaults into the repository's factory space
//! (RFC 0013, "Installing the shipped defaults"); the rest touches only files.

pub mod agents_md;
pub mod codeowners;
mod embedded;
pub mod factory;
pub mod shipped;
pub mod space;
