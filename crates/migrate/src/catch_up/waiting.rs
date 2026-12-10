//! The links the catch-up cannot write yet (RFC 0008, "Catching up"): a ticket can link only to a
//! ticket that exists, so a late op's link or parent to an item whose ticket a later late op
//! creates waits, as in the replay. The change that creates that ticket also writes the links
//! that waited for it, one ticket change per waiting item. A link to an item that never gets a
//! ticket stays out, and the op's record keeps it.

use std::collections::{BTreeMap, BTreeSet};

use super::Aspect;
use crate::replay::fold::ItemState;

/// The aspects that wait, by the v1 id of the item whose ticket they wait for, each with the v1
/// id of the item whose ticket they change.
#[derive(Default)]
pub(super) struct Waiting(BTreeMap<String, BTreeSet<(String, Aspect)>>);

impl Waiting {
    /// Lets `aspect` of `item`, as `full` holds it, wait when it names an item `has` does not
    /// name. Returns whether it waits.
    pub fn wait(
        &mut self,
        item: &str,
        aspect: &Aspect,
        full: Option<&ItemState>,
        has: &impl Fn(&str) -> bool,
    ) -> bool {
        let Some(target) = named(aspect, full).filter(|t| !has(t)) else {
            return false;
        };
        self.0
            .entry(target)
            .or_default()
            .insert((item.to_owned(), aspect.clone()));
        true
    }

    /// Lets every link and the parent of `item` in `full` wait that name an item `has` does not.
    pub fn wait_all(&mut self, item: &str, full: &ItemState, has: &impl Fn(&str) -> bool) {
        for aspect in super::of_state(Some(full)).into_keys() {
            self.wait(item, &aspect, Some(full), has);
        }
    }

    /// What waited for the ticket of `item`, which now exists.
    pub fn take(&mut self, item: &str) -> BTreeSet<(String, Aspect)> {
        self.0.remove(item).unwrap_or_default()
    }
}

/// The item a link or the parent names, when `full` holds that link or parent; `None` for any other aspect.
fn named(aspect: &Aspect, full: Option<&ItemState>) -> Option<String> {
    match aspect {
        Aspect::Link(_, id) => super::of_state(full)
            .contains_key(aspect)
            .then(|| id.clone()),
        Aspect::Parent => full?.parent.clone(),
        _ => None,
    }
}
