//! GENESIS in the repository space on the seam (RFC 0004, "Public surfaces this RFC brings"):
//! [`Engine::genesis_copy`], the counterpart of `nxs genesis copy`, writes the base branch's
//! GENESIS into the space, and [`Engine::genesis`] reads it, with or without a checkout: what
//! manufakt.io calls. The seam has no write that takes a text; an editor opens the body through
//! NoCentralDB's editor binding, by the object's id.

use nexus_flow_store::genesis_text::{self, Copied, Genesis};

use crate::engine::{Engine, Error};

impl Engine {
    /// Writes the base branch's `factory/GENESIS.md` into the repository space, as far as this
    /// member writes it (RFC 0004, "From git into the space", "One writer from git"), and reports
    /// what it did with GENESIS as the space then holds it. An engine without a checkout fails
    /// with [`genesis_text::GenesisTextError::NoCheckout`].
    pub async fn genesis_copy(&self) -> Result<Copied, Error> {
        Ok(genesis_text::copy(&self.opened).await?)
    }

    /// GENESIS in the local copy of the repository space, its body as Markdown; `None` when the
    /// space holds none. It reads the local copy only, and works without a checkout.
    pub async fn genesis(&self) -> Result<Option<Genesis>, Error> {
        Ok(genesis_text::read(&self.opened).await?)
    }
}
