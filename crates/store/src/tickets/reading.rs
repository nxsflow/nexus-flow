//! What one read of a space's tickets has read already (NXS-595): the stored tickets by object
//! id, each ticket's key as `nxs` shows it, and each ticket's derivation (`done`, "on main" and
//! its work links), with the checkout's git as [`Main`] reads it. A read that derives many tickets,
//! such as `list` and the lanes, reads each of them once, however many tickets depend on it, name
//! it as their epic or walk it for a cycle; without it, every dependency was read and derived
//! again for each ticket that names it, and the walk for a cycle read every ticket it reached, so
//! a board's reads grew with the depth of its dependencies and not with its size.
//!
//! A reading serves one read of one space, and holds what that read saw: it is dropped with the
//! read, so the next read sees every change.

use std::cell::RefCell;
use std::collections::HashMap;

use nocentraldb::{Object, ObjectId};

use super::keys::TICKETS;
use super::summary::{derive, shown_key, Derivation};
use super::TicketError;
use crate::derived::on_main::Main;
use crate::id::SpaceId;
use crate::opened::Opened;

/// What one read of a space's tickets has read already.
pub(crate) struct Reading {
    /// "On main", as the checkout's git gives it.
    main: Main,
    /// The stored tickets read so far, by object id; `None` for one the local copy does not hold.
    tickets: RefCell<HashMap<ObjectId, Option<Object>>>,
    /// The keys, as `nxs` shows them, of the tickets read so far.
    keys: RefCell<HashMap<ObjectId, String>>,
    /// The derivations of the tickets derived so far.
    derived: RefCell<HashMap<ObjectId, Derivation>>,
}

impl Reading {
    /// A new read of the tickets of `opened`, which has read nothing yet.
    pub(crate) fn of(opened: &Opened) -> Reading {
        Reading {
            main: Main::of(opened),
            tickets: RefCell::default(),
            keys: RefCell::default(),
            derived: RefCell::default(),
        }
    }

    /// Keeps the stored tickets `objects`, which the read has already read, so that it does not
    /// read them again by id.
    pub(crate) fn hold<'a>(&self, objects: impl IntoIterator<Item = &'a Object>) {
        let mut tickets = self.tickets.borrow_mut();
        for object in objects {
            tickets.insert(object.id(), Some(object.clone()));
        }
    }

    /// The stored ticket `id` of the open space `space`; `None` when the local copy does not
    /// hold it. Read once per read.
    pub(crate) async fn ticket(
        &self,
        opened: &Opened,
        space: &SpaceId,
        id: ObjectId,
    ) -> Result<Option<Object>, TicketError> {
        if let Some(held) = self.tickets.borrow().get(&id) {
            return Ok(held.clone());
        }
        let object = opened.get(space, TICKETS, id).await?;
        self.tickets.borrow_mut().insert(id, object.clone());
        Ok(object)
    }

    /// The key of the stored ticket `object` as `nxs` shows it ([`shown_key`]), read once per
    /// read.
    pub(crate) async fn key(
        &self,
        opened: &Opened,
        space: &SpaceId,
        object: &Object,
    ) -> Result<String, TicketError> {
        if let Some(key) = self.keys.borrow().get(&object.id()) {
            return Ok(key.clone());
        }
        let key = shown_key(opened, space, object).await?;
        self.keys.borrow_mut().insert(object.id(), key.clone());
        Ok(key)
    }

    /// The key as `nxs` shows it and the stored ticket that the link `id` names; `None` when the
    /// local copy does not hold it.
    pub(crate) async fn linked(
        &self,
        opened: &Opened,
        space: &SpaceId,
        id: ObjectId,
    ) -> Result<Option<(String, Object)>, TicketError> {
        let Some(object) = self.ticket(opened, space, id).await? else {
            return Ok(None);
        };
        let key = self.key(opened, space, &object).await?;
        Ok(Some((key, object)))
    }

    /// The derivation of the stored ticket `object` ([`derive`]), derived once per read.
    pub(crate) async fn derived(
        &self,
        opened: &Opened,
        space: &SpaceId,
        object: &Object,
    ) -> Result<Derivation, TicketError> {
        if let Some(derived) = self.derived.borrow().get(&object.id()) {
            return Ok(derived.clone());
        }
        let derived = derive(opened, space, object, &self.main).await?;
        self.derived
            .borrow_mut()
            .insert(object.id(), derived.clone());
        Ok(derived)
    }
}
