//! Every v1 item is a ticket with the same fields, parent, links, labels and deletion (RFC 0008,
//! "Verifying"), by RFC 0002's mapping as the fold names them. A link is compared only where it
//! can be held: to an item v1 holds, which has a ticket.

use std::collections::{BTreeMap, BTreeSet};

use nexus_flow_store::migration::replay::{self, Field, MovedTicket, MovedTickets, ReplayError};
use nexus_flow_store::opened::Opened;

use super::{Mismatch, KIND_TICKET};
use crate::replay::fold::{Fold, ItemState, Value};

/// A ticket the space does not hold.
const FIELD_TICKET: &str = "ticket";

/// The tickets' mismatches.
pub(super) async fn check(
    opened: &Opened,
    fold: &Fold,
    moved: &MovedTickets,
) -> Result<Vec<Mismatch>, ReplayError> {
    let space = replay::moved(opened, moved).await?;
    let items: BTreeSet<String> = fold.items().into_iter().collect();
    let mut found = Vec::new();
    for id in &items {
        let Some(state) = fold.state(id) else {
            continue;
        };
        let expected = values_of_fold(&held(state, &items));
        match space.get(id) {
            Some(ticket) => {
                let actual = values_of_space(ticket);
                let names: BTreeSet<&String> = expected.keys().chain(actual.keys()).collect();
                for name in names {
                    let (v1, space) = (expected.get(name), actual.get(name));
                    if v1 != space {
                        found.push(Mismatch::new(
                            KIND_TICKET,
                            id,
                            name,
                            v1.cloned(),
                            space.cloned(),
                        ));
                    }
                }
            }
            None => found.push(Mismatch::new(
                KIND_TICKET,
                id,
                FIELD_TICKET,
                Some(id.clone()),
                None,
            )),
        }
    }
    for (id, ticket) in &space {
        if !items.contains(id) {
            found.push(Mismatch::new(
                KIND_TICKET,
                id,
                FIELD_TICKET,
                None,
                Some(ticket.key.clone()),
            ));
        }
    }
    Ok(found)
}

/// `state` with only the links to items in `items`.
fn held(mut state: ItemState, items: &BTreeSet<String>) -> ItemState {
    for set in [
        &mut state.depends_on,
        &mut state.contributes_to,
        &mut state.mentions,
    ] {
        set.retain(|to| items.contains(to));
    }
    state.parent = state.parent.filter(|p| items.contains(p));
    state
}

/// The values of an item, by the ticket's field names; an unset field or empty set is absent.
fn values_of_fold(state: &ItemState) -> BTreeMap<String, String> {
    let mut values: BTreeMap<String, String> = state
        .fields
        .iter()
        .map(|(name, value)| {
            let text = match value {
                Value::Text(text) => text.clone(),
                Value::Int(n) => n.to_string(),
            };
            ((*name).to_owned(), text)
        })
        .collect();
    links(
        &mut values,
        state.parent.as_ref(),
        &state.depends_on,
        &state.contributes_to,
        &state.mentions,
        &state.labels,
        state.deleted,
    );
    values
}

/// The values of a moved ticket, named as [`values_of_fold`] names them.
fn values_of_space(ticket: &MovedTicket) -> BTreeMap<String, String> {
    let mut values: BTreeMap<String, String> = ticket
        .fields
        .iter()
        .map(|(name, value)| {
            let text = match value {
                Field::Text(text) => text.clone(),
                Field::Int(n) => n.to_string(),
            };
            (name.clone(), text)
        })
        .collect();
    links(
        &mut values,
        ticket.parent.as_ref(),
        &ticket.depends_on,
        &ticket.contributes_to,
        &ticket.mentions,
        &ticket.labels,
        ticket.deleted,
    );
    values
}

fn links(
    values: &mut BTreeMap<String, String>,
    parent: Option<&String>,
    depends_on: &BTreeSet<String>,
    contributes_to: &BTreeSet<String>,
    mentions: &BTreeSet<String>,
    labels: &BTreeSet<String>,
    deleted: bool,
) {
    if let Some(parent) = parent {
        values.insert("parent".to_owned(), parent.clone());
    }
    for (name, set) in [
        ("dependsOn", depends_on),
        ("contributesTo", contributes_to),
        ("mentions", mentions),
        ("labels", labels),
    ] {
        if !set.is_empty() {
            let joined: Vec<&str> = set.iter().map(String::as_str).collect();
            values.insert(name.to_owned(), joined.join(", "));
        }
    }
    if deleted {
        values.insert("deleted".to_owned(), "true".to_owned());
    }
}
