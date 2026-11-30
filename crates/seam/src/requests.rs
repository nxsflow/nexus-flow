//! The requests module on the seam (RFC 0009, "Public surfaces this RFC brings"): an open engine
//! creates, lists, shows and comments on the requests of the coordination space, the counterparts
//! of `nxs request create`, `list`, `show` and `comment`. Every call acts for the repository a
//! caller passes, as RFC 0009 asks: `nxs` passes the checkout's, which [`Engine::repository`]
//! gives, and manufakt.io the one the person chooses from [`Engine::repositories`].

use nexus_flow_store::requests::{
    self, NewRequest, Repository, Request, RequestDetail, RequestFilter,
};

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
    /// request"). A repository that has left the group is refused with
    /// [`RequestError::RepositoryLeft`], and a role session with [`RequestError::RoleSession`]. A
    /// refusal writes nothing.
    ///
    /// [`RequestError::RepositoryLeft`]: nexus_flow_store::requests::RequestError::RepositoryLeft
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
    /// changed after it is written.
    pub async fn request_comment(
        &self,
        repository: &Repository,
        request: &str,
        body: &str,
    ) -> Result<RequestDetail, Error> {
        Ok(requests::comment_request(&self.opened, repository, request, body).await?)
    }
}
