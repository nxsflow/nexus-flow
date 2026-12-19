//! The recovery code of an account the browser created, on the seam (NXS-572; RFC 0012, "When
//! the browser creates the account"). The browser package reaches it only through this.

use nexus_flow_store::memory_recovery::{self, RecoveryCode};

use crate::engine::{Engine, Error};

impl Engine {
    /// The recovery code of the account this engine's database created, while the person has not
    /// confirmed they stored it: its twelve words and the two positions the person types back to
    /// [`RecoveryCode::confirm`], after which the database forgets it and this is `None`. A
    /// database opened for pairing holds none: the account's first device holds it.
    pub async fn recovery_code(&self) -> Result<Option<RecoveryCode>, Error> {
        Ok(memory_recovery::recovery_code(&self.opened).await?)
    }
}
