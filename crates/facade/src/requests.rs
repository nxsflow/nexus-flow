//! The requests module on the seam (RFC 0009, "Public surfaces this RFC brings"): an open engine
//! creates, lists, shows, comments on and moves the requests of the coordination space, and links
//! tickets to them, the counterparts of `nxs request create`, `list`, `show`, `comment`, `accept`,
//! `decline`, `done`, `reopen`, `link`, `unlink` and `watch`. Every call acts for the repository a
//! caller passes, as RFC 0009 asks: `nxs` passes the checkout's, which [`Engine::repository`]
//! gives, and manufakt.io the one the person chooses from [`Engine::repositories`].

use nexus_flow_store::requests::{
    self, NewRequest, Repository, Request, RequestDetail, RequestFilter, RequestTransition,
    RequestWatch,
};
use nexus_flow_store::tickets::Ticket;

use crate::engine::{Engine, Error};

impl Engine {
    /// The record of the checkout's repository, the one `nexus-flow.toml` names, in the
    /// coordination space; [`RequestError::NotInGroup`] when the space holds none.
    ///
    /// [`RequestError::NotInGroup`]: nexus_flow_store::requests::RequestError::NotInGroup
    pub async fn repository(&self) -> Result<Repository, Error> {
        Ok(requests::own_repository(&self.opened).await?)
    }

    /// Creates `request`, asked by `repository`, `open`, with a key minted for it, as one change of
    /// the coordination space, and returns it as [`Engine::request`] does (RFC 0009, "The
    /// request"). A request to a repository that has left the group is refused with
    /// [`RequestError::RepositoryLeft`], one asked by a repository that has left with
    /// [`RequestError::ActingRepositoryLeft`], and a role session with [`RequestError::RoleSession`]. A
    /// refusal writes nothing.
    ///
    /// [`RequestError::RepositoryLeft`]: nexus_flow_store::requests::RequestError::RepositoryLeft
    /// [`RequestError::ActingRepositoryLeft`]: nexus_flow_store::requests::RequestError::ActingRepositoryLeft
    /// [`RequestError::RoleSession`]: nexus_flow_store::requests::RequestError::RoleSession
    pub async fn request_create(
        &self,
        repository: &Repository,
        request: NewRequest,
    ) -> Result<RequestDetail, Error> {
        Ok(requests::create_request(&self.opened, repository, request).await?)
    }

    /// The requests `filter` names, as `repository` sees them, from the local copy: by default its
    /// incoming and outgoing requests that are `open` or `accepted`; those that serve a goal in
    /// focus first, then oldest first (RFC 0009, "Learning of a request", "Goals and ranking").
    pub async fn requests(
        &self,
        repository: &Repository,
        filter: &RequestFilter,
    ) -> Result<Vec<Request>, Error> {
        Ok(requests::list_requests(&self.opened, repository, filter).await?)
    }

    /// The request `request` names, by key or object id, as `repository` sees it: with its body,
    /// its thread in order, and the tickets of the repository space whose `request` names it.
    pub async fn request(
        &self,
        repository: &Repository,
        request: &str,
    ) -> Result<RequestDetail, Error> {
        Ok(requests::show_request(&self.opened, repository, request).await?)
    }

    /// Adds the comment `body` to the thread of the request `request` names, and returns the
    /// request as [`Engine::request`] does (RFC 0009, "The thread"). A thread entry is never
    /// changed after it is written. A repository that has left the group is refused with
    /// [`RequestError::ActingRepositoryLeft`].
    ///
    /// [`RequestError::ActingRepositoryLeft`]: nexus_flow_store::requests::RequestError::ActingRepositoryLeft
    pub async fn request_comment(
        &self,
        repository: &Repository,
        request: &str,
        body: &str,
    ) -> Result<RequestDetail, Error> {
        Ok(requests::comment_request(&self.opened, repository, request, body).await?)
    }

    /// Takes `transition` on the request `request` names, by key or object id, as `repository`,
    /// with `text` as its reason or comment, and returns the request as [`Engine::request`] does
    /// (RFC 0009, "Status"). The request's status and a thread entry of kind `status` are written
    /// in one change. A transition `nxs`'s rule has no row for, or one the other side takes, is
    /// refused with [`RequestError::TransitionNotAllowed`]; a decline or a reopen without a
    /// reason with [`RequestError::Missing`]; any transition acted for a repository that has left
    /// the coordination with [`RequestError::ActingRepositoryLeft`]. A refusal writes nothing.
    ///
    /// [`RequestError::ActingRepositoryLeft`]: nexus_flow_store::requests::RequestError::ActingRepositoryLeft
    /// [`RequestError::TransitionNotAllowed`]: nexus_flow_store::requests::RequestError::TransitionNotAllowed
    /// [`RequestError::Missing`]: nexus_flow_store::requests::RequestError::Missing
    pub async fn request_transition(
        &self,
        repository: &Repository,
        request: &str,
        transition: RequestTransition,
        text: Option<&str>,
    ) -> Result<RequestDetail, Error> {
        Ok(
            requests::transition_request(&self.opened, repository, request, transition, text)
                .await?,
        )
    }

    /// Links the ticket `ticket` of the repository space to the request `request`, each by key or
    /// object id, as `repository`, replacing the request it named before, and returns the ticket
    /// as [`Engine::ticket`] does (RFC 0009, "From a request to tickets"). The ticket's `request`
    /// tells by its `relation` whether it serves the request or waits for it. When the request
    /// names a goal and the ticket serves none, the same change makes the ticket serve it.
    ///
    /// [`Engine::ticket`]: crate::Engine::ticket
    pub async fn request_link(
        &self,
        repository: &Repository,
        request: &str,
        ticket: &str,
    ) -> Result<Ticket, Error> {
        Ok(requests::link_request(&self.opened, repository, request, ticket).await?)
    }

    /// Clears the request of the ticket `ticket`, by key or object id, and returns the ticket as
    /// [`Engine::ticket`] does. A ticket linked to no request is refused with
    /// [`RequestError::NotLinked`], writing nothing.
    ///
    /// [`Engine::ticket`]: crate::Engine::ticket
    /// [`RequestError::NotLinked`]: nexus_flow_store::requests::RequestError::NotLinked
    pub async fn request_unlink(&self, ticket: &str) -> Result<Ticket, Error> {
        Ok(requests::unlink_request(&self.opened, ticket).await?)
    }

    /// Watches the requests of `repository` (RFC 0009, "Learning of a request"): a stream of the
    /// events `nxs request watch` prints. It starts with one [`RequestChange::Snapshot`] event per
    /// request of the repository that is `open` or `accepted`, then gives one event per change to
    /// a request or thread entry of the repository, or to the request a ticket of it names, as the
    /// change reaches the local database: written through this engine (origin local), or brought
    /// by sync (origin remote). The engine keeps syncing while it is open, so the watch learns of
    /// a remote change without asking the network.
    ///
    /// [`RequestChange::Snapshot`]: nexus_flow_store::requests::RequestChange::Snapshot
    pub async fn request_watch(&self, repository: &Repository) -> Result<RequestWatch<'_>, Error> {
        Ok(requests::watch_requests(&self.opened, repository).await?)
    }
}
