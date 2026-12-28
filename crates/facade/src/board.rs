//! The owner's board on the seam (RFC 0014, "On the seam"): an open engine posts to, reads,
//! replies to and changes the board of the coordination space `nexus-flow.toml` names, watches
//! it, and sets a repository's ticket link, the counterparts of `nxs needs-owner post`, `list`,
//! `show`, `reply`, `done`, `reopen`, `close`, `priority` and `watch`, and of
//! `nxs repository set --ticket-link`. A call that acts for the posting side takes the repository
//! it acts for, as RFC 0009's calls do: `nxs` passes the checkout's, which
//! [`Engine::repository`] gives.

use nexus_flow_store::board::{
    self, BoardChange, BoardDetail, BoardEntry, BoardFilter, BoardPost, BoardWatch,
};
use nexus_flow_store::coordination_default;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::requests::{Coordination, Repository};

use crate::engine::{Engine, Error};

impl Engine {
    /// The entries `filter` names, in the board's order, as `repository` sees them: by default
    /// the open entries with the owner's turn (RFC 0014, "Whether an entry is shown"); `mine`
    /// gives `repository`'s entries, and none without it.
    pub async fn board(
        &self,
        repository: Option<&Repository>,
        filter: &BoardFilter,
    ) -> Result<Vec<BoardEntry>, Error> {
        Ok(board::list(&self.opened, repository, filter).await?)
    }

    /// The entry `entry` names, by key or object id, with its thread.
    pub async fn board_entry(&self, entry: &str) -> Result<BoardDetail, Error> {
        Ok(board::show(&self.opened, entry).await?)
    }

    /// The open entries that name the ticket `ticket` of the repository named `repository`, in
    /// the board's order.
    pub async fn board_for_ticket(
        &self,
        repository: &str,
        ticket: &str,
    ) -> Result<Vec<BoardEntry>, Error> {
        Ok(board::for_ticket(&self.opened, repository, ticket).await?)
    }

    /// Posts `post` for `repository`, with a key minted for it, and returns it with its thread
    /// (RFC 0014, "An entry"). A refusal writes nothing.
    pub async fn board_post(
        &self,
        repository: &Repository,
        post: BoardPost,
    ) -> Result<BoardDetail, Error> {
        Ok(board::post(&self.opened, repository, post).await?)
    }

    /// Adds the reply `body` to the entry `entry`'s thread, on the person's side for a person's
    /// device and on pm's for an agent, which gives the turn to the other side (RFC 0014, "The
    /// reply").
    pub async fn board_reply(
        &self,
        repository: Option<&Repository>,
        entry: &str,
        body: &str,
    ) -> Result<BoardDetail, Error> {
        Ok(board::reply(&self.opened, repository, entry, body).await?)
    }

    /// Marks the open entry `entry` done, with `comment` in its `state` reply.
    pub async fn board_done(
        &self,
        repository: Option<&Repository>,
        entry: &str,
        comment: Option<&str>,
    ) -> Result<BoardDetail, Error> {
        let change = BoardChange::Done {
            comment: comment.map(str::to_owned),
        };
        Ok(board::change(&self.opened, repository, entry, change).await?)
    }

    /// Opens the done entry `entry` again, for `reason`; a person's device alone may.
    pub async fn board_reopen(
        &self,
        repository: Option<&Repository>,
        entry: &str,
        reason: &str,
    ) -> Result<BoardDetail, Error> {
        let change = BoardChange::Reopen {
            reason: reason.to_owned(),
        };
        Ok(board::change(&self.opened, repository, entry, change).await?)
    }

    /// Closes the open entry `entry`, for `reason`.
    pub async fn board_close(
        &self,
        repository: Option<&Repository>,
        entry: &str,
        reason: &str,
    ) -> Result<BoardDetail, Error> {
        let change = BoardChange::Close {
            reason: reason.to_owned(),
        };
        Ok(board::change(&self.opened, repository, entry, change).await?)
    }

    /// Gives the entry `entry` the priority `priority`, `0` to `4`, with `reason`; a person's
    /// device alone may.
    pub async fn board_priority(
        &self,
        repository: Option<&Repository>,
        entry: &str,
        priority: i64,
        reason: Option<&str>,
    ) -> Result<BoardDetail, Error> {
        let change = BoardChange::Priority {
            priority,
            reason: reason.map(str::to_owned),
        };
        Ok(board::change(&self.opened, repository, entry, change).await?)
    }

    /// Watches the board (RFC 0014, "`nxs needs-owner watch`"): one snapshot event per open
    /// entry, then one event per post, reply and change of state or priority, as it reaches the
    /// local database; with `mine`, only `repository`'s entries.
    pub async fn board_watch(
        &self,
        repository: Option<&Repository>,
        mine: bool,
    ) -> Result<BoardWatch<'_>, Error> {
        Ok(board::watch(&self.opened, repository, mine).await?)
    }

    /// Sets the ticket link of `repository` to `template`, an `https://` URL with `{ticket}`, or
    /// clears it with an empty one, and returns the repository (RFC 0014, "The ticket link").
    pub async fn repository_set_ticket_link(
        &self,
        repository: &Repository,
        template: &str,
    ) -> Result<Repository, Error> {
        Ok(board::set_ticket_link(&self.opened, repository, template).await?)
    }

    /// The account's default coordination space among the coordination spaces the database
    /// holds: the one with a `coordinationDefault` record, the earliest of two; `None` without
    /// one (RFC 0014, "The default coordination"). `spaces()` in the browser marks it `isDefault`.
    pub async fn default_coordination(&self) -> Result<Option<SpaceId>, Error> {
        Ok(coordination_default::find(&self.opened).await?)
    }

    /// Joins the checkout's repository to the account's default coordination space, which it
    /// creates when the database holds none, under `name` or the name of the git remote `origin`,
    /// else the folder's: the counterpart of `nxs space join-coordination --default`. Only a
    /// person's device may; run it once the account's spaces are synced, so the default another
    /// device created is seen.
    pub async fn coordination_join_default(
        &mut self,
        name: Option<&str>,
    ) -> Result<Coordination, Error> {
        Ok(coordination_default::join(&mut self.opened, name).await?)
    }
}
