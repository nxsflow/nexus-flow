//! A repository's rules and the proposals to change them on the seam (RFC 0013, "Commands and the
//! seam"): each method the counterpart of its `nxs factory` command. Each read takes the factory
//! space from the open engine's repository space and its `spaceFactory` record, from the local
//! copy, so an engine without a checkout, such as a browser's, reads the same as `nxs`. A later read of another
//! space's factory, such as a coordination's, comes as a method of its own beside these.

use std::path::Path;

use nexus_flow_store::factory::change::{self, Changed, Edit};
use nexus_flow_store::factory::copies::{self, Copied, Mode, Report};
use nexus_flow_store::factory::export::{self, Exported};
use nexus_flow_store::factory::prime::{self, Rules};
use nexus_flow_store::factory::proposal::{
    self, NewProposal, Proposal, ProposalDetail, ProposalStatus,
};
use nexus_flow_store::factory::read::{self, History, Part, Shown};

use crate::engine::{Engine, Error};

impl Engine {
    /// FACTORY, CONFIG and GENESIS as `nxs prime` reads them (RFC 0013, "`nxs prime`"): from pm's
    /// copies in a role session's ad-hoc space once it holds a copy of FACTORY, from the
    /// repository's factory space when this member holds it and it holds a FACTORY, else from
    /// the files of the checkout's `factory/` folder, each with its source and version.
    pub async fn prime_rules(&self) -> Result<Rules, Error> {
        Ok(prime::rules(&self.opened).await?)
    }

    /// Every part of the repository's factory space that holds a text, with its version, its last
    /// change and the proposal open for it: `nxs factory list`.
    pub async fn factory_parts(&self) -> Result<Vec<Part>, Error> {
        Ok(read::parts(&self.opened).await?)
    }

    /// [`Engine::factory_parts`] with the retired roles among the roles, `factory`, `config` and
    /// GENESIS first, as the browser package lists them.
    pub async fn factory_parts_with_retired(&self) -> Result<Vec<Part>, Error> {
        Ok(read::parts_with_retired(&self.opened).await?)
    }

    /// The text of `target` as it stands, or at the version `at`, rebuilt from its history:
    /// `nxs factory show`. A role session whose ad-hoc space holds pm's copies reads the newest
    /// copy of `target`, as `nxs prime` does, and finds no earlier version. Any other database
    /// that is no member of the factory space fails with `factory_space_not_held`.
    pub async fn factory_part(&self, target: &str, at: Option<&str>) -> Result<Shown, Error> {
        Ok(read::part(&self.opened, target, at).await?)
    }

    /// pm's copies of the rules in its sessions' ad-hoc spaces: lists them, writes the copies a
    /// changed text needs, or checks them against the factory space (`nxs factory copies`; RFC
    /// 0013, "How a role session reads its rules"). A refresh refuses with `factory_files_differ`
    /// while the checkout's `factory/` folder differs from the space, unless it ignores the files.
    pub async fn factory_copies(&self, mode: Mode) -> Result<Report, Error> {
        Ok(copies::copies(&self.opened, mode).await?)
    }

    /// Writes the copies of the rules into the ad-hoc space of the session `member` that this
    /// member added, guarded by the checkout's `factory/` folder as `factory_copies` refreshes
    /// them: what `nxs member add` writes once it created a role's space. `None` when it added
    /// `member` no such space, as for a role of the frame.
    pub async fn factory_session_copies(&self, member: &str) -> Result<Option<Vec<Copied>>, Error> {
        Ok(copies::for_session(&self.opened, member).await?)
    }

    /// Writes every text of the factory space into `dir` as files, where a `factory/` folder holds
    /// them, replacing a file already there: `nxs factory export`. Never read back.
    pub async fn factory_export(&self, dir: &Path) -> Result<Vec<Exported>, Error> {
        Ok(export::export(&self.opened, dir).await?)
    }

    /// The changes of `target`, newest first, with their gaps: `nxs factory history`.
    pub async fn factory_history(&self, target: &str) -> Result<History, Error> {
        Ok(read::history(&self.opened, target).await?)
    }

    /// Writes a proposal open into the repository space, against the version of its target as it
    /// stands: `nxs factory propose`. Every writer of the repository space may propose. A role
    /// session that holds pm's copies proposes against its copy's version, and only for a text it
    /// holds a copy of (NXS-637).
    pub async fn factory_propose(&self, new: NewProposal) -> Result<Proposal, Error> {
        Ok(proposal::propose(&self.opened, new).await?)
    }

    /// The repository space's proposals, oldest first; with `status`, only those in it:
    /// `nxs factory proposals`.
    pub async fn factory_proposals(
        &self,
        status: Option<ProposalStatus>,
    ) -> Result<Vec<Proposal>, Error> {
        Ok(proposal::proposals(&self.opened, status).await?)
    }

    /// The proposal `key`, with its diff against the text as it stands: `nxs factory proposal`.
    pub async fn factory_proposal(&self, key: &str) -> Result<ProposalDetail, Error> {
        Ok(proposal::proposal(&self.opened, key).await?)
    }

    /// Declines the open proposal `key` with the reason `why`, on a person's device only:
    /// `nxs factory decline`.
    pub async fn factory_decline(&self, key: &str, why: &str) -> Result<Proposal, Error> {
        Ok(proposal::decline(&self.opened, key, why).await?)
    }

    /// Withdraws the open proposal `key`, by the member that proposed it: `nxs factory withdraw`.
    pub async fn factory_withdraw(&self, key: &str) -> Result<Proposal, Error> {
        Ok(proposal::withdraw(&self.opened, key).await?)
    }

    /// Accepts the open proposal `key` on a person's device, merging it into its rule:
    /// `nxs factory accept`.
    pub async fn factory_accept(&self, key: &str) -> Result<Proposal, Error> {
        Ok(change::accept(&self.opened, key).await?)
    }

    /// Writes a person's text into a rule directly: `nxs factory edit`.
    pub async fn factory_edit(&self, edit: Edit) -> Result<Changed, Error> {
        Ok(change::edit(&self.opened, edit).await?)
    }
}
