//! The import of a Linear team's tickets into the repository space (NXS-427): `nxs migrate
//! --from-linear <snapshot> --tag <tag>`. It reads only the snapshot `cargo xtask linear-export`
//! wrote ([`snapshot`]), maps it onto RFC 0002's ticket model ([`plan`]), reports what it would
//! write and what it cannot carry ([`report`]), and writes it through an import member of its own
//! ([`command`]).

pub mod command;
pub mod plan;
pub mod report;
pub mod snapshot;
mod text;

#[cfg(test)]
mod tests;
