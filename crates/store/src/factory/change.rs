//! Changing a rule (RFC 0013, "Changing a rule"): [`accept`] takes an open proposal into the
//! factory space, and [`edit`] writes a person's text directly. Both run on a person's device only
//! and write the text and its `factoryChange` into the factory space in one transaction, the text
//! as the smallest anchored edit of the blocks it touches.
//!
//! **The merge.** `accept` runs a three-way merge of the proposal's body onto the target as it
//! stands, block by block, with the text at the proposal's base version as the common base, on
//! the blocks RFC 0004 reads. A block of the base that both the proposal and a change since its
//! base change, differently, is a conflict, and so are two insertions at one place; changes to
//! different blocks, even neighbouring ones, both land. GENESIS's copy from git merges by regions
//! and lets git win, so it does not serve here. A conflict: `accept` refuses with `conflict`, names the blocks,
//! and changes nothing. A role's `prime` field merges as one block of its own. A text the proposal
//! was written against that is gone is a conflict too.
//!
//! **Times.** A change's `at` is to the microsecond, as a note's `createdAt` is, so the changes of
//! one second keep the order they were written in when the history sorts them by `at`.
//!
//! **The proposal's status.** It is set to `accepted` after the factory space's transaction, in
//! the repository space. Should that fail, [`repair`] sets it on the next listing of the
//! proposals on a person's device, from the `factoryChange` that names the proposal.

use nocentraldb::{ErrorCode, MemberId, ObjectId, Reference, RichText, Space, Value};

use super::diff;
use super::guard::CHANGE;
use super::proposal::{
    self, needs_a_person, Proposal, ProposalError, ProposalStatus, Proposed, COLLECTION,
};
use super::read::{self, ReadError};
use super::text::{self, field, file_form, holds_table, Target, Text};
use super::version;
use crate::genesis_text::blocks::{anchored, blocks, matches, plan, Edit as Planned};
use crate::genesis_text::mark::into_space;
use crate::members::prime_block;
use crate::opened::Opened;
use crate::tickets::keys;
use crate::tickets::time;
use crate::write::WriteError;

/// A person's direct change, as `nxs factory edit` gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// A part, `genesis` or `role:<name>` (a new role when none exists).
    pub target: String,
    /// The whole new text as Markdown, a role's with its `prime` block as front matter.
    pub markdown: String,
    /// Why, in one paragraph.
    pub why: String,
    /// The ticket it serves, by key or object id.
    pub ticket: Option<String>,
    /// The version the text was written against, as a change's `version`: when the target is at
    /// another version, or has no text, the edit writes nothing and is
    /// [`ProposalError::VersionMoved`] (NXS-693). `None` writes over whatever stands.
    pub base_version: Option<String>,
}

/// What a change wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub target: String,
    /// The version before; `None` for the first text.
    pub previous: Option<String>,
    pub version: String,
}

/// Accepts the open proposal `key`: merges it into its target in the factory space with its
/// `factoryChange`, then sets it `accepted`.
pub async fn accept(opened: &Opened, key: &str) -> Result<Proposal, ProposalError> {
    let (repository, space) = proposal::repository(opened)?;
    let (_, kind) = proposal::me(space).await?;
    needs_a_person(kind)?;
    let (object, open) = proposal::find_object(opened, &repository, key).await?;
    if open.status != ProposalStatus::Open {
        return Err(ProposalError::NotOpen {
            key: open.key,
            status: open.status,
        });
    }
    let proposed = Proposed::parse(&open.target)?;
    let factory = read::factory(opened).await?;
    let target = proposed.text();
    let current = text::find(opened, &factory, &target).await?;
    let ticket = object.get::<Reference>("ticket")?;
    let record = Record {
        change: open.target.clone(),
        source: "person",
        why: open.why.clone(),
        proposal: Some(Reference::new(repository.0, object.id())),
        ticket,
    };
    match proposed {
        Proposed::Retire(name) => {
            let current = current.ok_or_else(|| {
                ProposalError::Read(ReadError::PartMissing {
                    target: format!("role:{name}"),
                })
            })?;
            retire(opened, &factory, &current, record).await?;
        }
        Proposed::Text(_) => {
            let merged = match (&current, &open.base_version) {
                (None, None) => open.body.clone(),
                (None, Some(_)) => {
                    return Err(ProposalError::Conflict {
                        key: open.key,
                        blocks: vec![format!("the whole of {target}, which no longer exists")],
                    })
                }
                (Some(current), base) => {
                    let base = match base {
                        None => String::new(),
                        Some(base) if *base == current.version() => current.markdown.clone(),
                        Some(base) => {
                            read::part(opened, &target.to_string(), Some(base))
                                .await?
                                .markdown
                        }
                    };
                    let role = matches!(target, Target::Role(_));
                    merge_texts(role, &base, &current.markdown, &open.body).map_err(|blocks| {
                        ProposalError::Conflict {
                            key: open.key.clone(),
                            blocks,
                        }
                    })?
                }
            };
            write(opened, &factory, &target, current.as_ref(), &merged, record).await?;
        }
    }
    proposal::set_status(opened, key, ProposalStatus::Accepted, None, |_, _| Ok(())).await
}

/// Writes the person's text `edit` into its target in the factory space, with its
/// `factoryChange` and no proposal.
pub async fn edit(opened: &Opened, edit: Edit) -> Result<Changed, ProposalError> {
    let why = edit.why.trim();
    if why.is_empty() {
        return Err(ProposalError::Validation {
            message: "an edit says why, with --why".to_owned(),
        });
    }
    let target = Target::parse(&edit.target).ok_or_else(|| {
        ProposalError::Read(ReadError::TargetInvalid {
            target: edit.target.clone(),
        })
    })?;
    let markdown = file_form(&edit.markdown);
    if markdown.is_empty() {
        return Err(ProposalError::Empty {
            target: edit.target.clone(),
        });
    }
    if matches!(target, Target::Role(_)) {
        prime_block::parse(&edit.target, &markdown)
            .map_err(|e| ProposalError::InvalidPrime { message: e.message })?;
    }
    proposal::no_html(&target, &markdown)?;
    let (repository, space) = proposal::repository(opened)?;
    let (_, kind) = proposal::me(space).await?;
    needs_a_person(kind)?;
    let factory = read::factory(opened).await?;
    let ticket = match &edit.ticket {
        Some(text) => Some(Reference::new(
            repository.0,
            keys::resolve(opened, &repository, text).await?,
        )),
        None => None,
    };
    // The version is read last, right before the write, while this handle is the database's one
    // writer (nxs holds the database lock, NXS-668; the browser package its engine): no write of
    // this device comes between. A change of another device the sync folds meanwhile can, as can
    // one not synced yet; NoCentralDB has no write that checks a field first (NXS-693).
    let current = text::find(opened, &factory, &target).await?;
    if let Some(base) = &edit.base_version {
        let now = current.as_ref().map(Text::version);
        if now.as_deref() != Some(base.as_str()) {
            return Err(ProposalError::VersionMoved {
                target: target.to_string(),
                base: base.clone(),
                current: now,
            });
        }
    }
    let record = Record {
        change: target.to_string(),
        source: "person",
        why: why.to_owned(),
        proposal: None,
        ticket,
    };
    write(
        opened,
        &factory,
        &target,
        current.as_ref(),
        &markdown,
        record,
    )
    .await
}

/// Sets every open proposal of the repository space that a `factoryChange` of the factory space
/// names to `accepted`, on a person's device that holds the factory space: an accept whose last
/// step did not land. Elsewhere it does nothing.
pub(crate) async fn repair(opened: &Opened) -> Result<(), ProposalError> {
    let (repository, space) = proposal::repository(opened)?;
    if proposal::me(space).await?.1 != crate::members::MemberKind::Device {
        return Ok(());
    }
    let factory = match read::factory(opened).await {
        Ok(factory) => factory,
        Err(ReadError::SpaceMissing | ReadError::SpaceNotHeld { .. }) => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    let open = opened
        .find(
            &repository,
            COLLECTION,
            "byStatus",
            vec![Value::from("open")],
        )
        .await?;
    if open.is_empty() {
        return Ok(());
    }
    let named: Vec<ObjectId> = opened
        .find_in(&factory, CHANGE, "byAt", Vec::new())
        .await?
        .iter()
        .filter_map(|c| c.get::<Reference>("proposal").ok().flatten())
        .filter(|r| r.space == repository.0)
        .map(|r| r.id)
        .collect();
    for object in open.iter().filter(|o| named.contains(&o.id())) {
        let key = field(object, "key");
        proposal::set_status(opened, &key, ProposalStatus::Accepted, None, |_, _| Ok(())).await?;
    }
    Ok(())
}

/// What the `factoryChange` of a change records besides the texts.
pub(crate) struct Record {
    /// The change's `target`, as on the proposal.
    pub(crate) change: String,
    /// `person`, or `shipped-default` for a default `install` wrote.
    pub(crate) source: &'static str,
    pub(crate) why: String,
    pub(crate) proposal: Option<Reference>,
    pub(crate) ticket: Option<Reference>,
}

/// The three-way merge of `new` onto `current` from `base`, each a whole text in its file form;
/// a role's `prime` field merges as a block of its own. The blocks in conflict, each by its first
/// line, when there are any.
fn merge_texts(role: bool, base: &str, current: &str, new: &str) -> Result<String, Vec<String>> {
    if !role {
        return merge_blocks(base, current, new);
    }
    let (base_prime, base) = version::split_prime(base);
    let (current_prime, current) = version::split_prime(current);
    let (new_prime, new) = version::split_prime(new);
    let mut conflicts = Vec::new();
    let prime = if current_prime == base_prime || current_prime == new_prime {
        new_prime
    } else if new_prime == base_prime {
        current_prime
    } else {
        conflicts.push("the prime block".to_owned());
        current_prime
    };
    match merge_blocks(&base, &current, &new) {
        Ok(body) if conflicts.is_empty() => Ok(version::with_prime(&prime, &body)),
        Ok(_) => Err(conflicts),
        Err(blocks) => {
            conflicts.extend(blocks);
            Err(conflicts)
        }
    }
}

/// [`merge_texts`] for a text without front matter, block by block: each side's changes are the
/// regions of the base it replaces, and two regions conflict when they share a block of the base,
/// or both insert at one place, unless both make the same change.
fn merge_blocks(base: &str, current: &str, new: &str) -> Result<String, Vec<String>> {
    let base = blocks(base);
    let ours = changes(&base, &blocks(current));
    let theirs = changes(&base, &blocks(new));
    let mut conflicts = Vec::new();
    for t in &theirs {
        for o in &ours {
            if t != o && overlap(t, o) {
                conflicts.push(named(&base, o));
            }
        }
    }
    if !conflicts.is_empty() {
        return Err(conflicts);
    }
    let mut all: Vec<&Region> = ours.iter().collect();
    for t in &theirs {
        if !ours.contains(t) {
            all.push(t);
        }
    }
    // By where they start in the base, an insertion before a replacement that starts there.
    all.sort_by_key(|r| (r.start, r.end > r.start));
    let mut out = Vec::new();
    let mut at = 0;
    for region in all {
        out.extend_from_slice(&base[at..region.start]);
        out.extend(region.blocks.iter().cloned());
        at = region.end;
    }
    out.extend_from_slice(&base[at..]);
    Ok(file_form(&out.join("\n\n")))
}

/// One side's change: the base's blocks `start..end` become `blocks`.
#[derive(Debug, PartialEq, Eq)]
struct Region {
    start: usize,
    end: usize,
    blocks: Vec<String>,
}

/// The regions of `base` that `side` replaces, in order: the gaps between the blocks both hold.
fn changes(base: &[String], side: &[String]) -> Vec<Region> {
    let mut out = Vec::new();
    let (mut b, mut s) = (0, 0);
    let ends = matches(base, side)
        .into_iter()
        .chain(std::iter::once((base.len(), side.len())));
    for (mb, ms) in ends {
        if mb > b || ms > s {
            out.push(Region {
                start: b,
                end: mb,
                blocks: side[s..ms].to_vec(),
            });
        }
        (b, s) = (mb + 1, ms + 1);
    }
    out
}

/// Whether two changes touch the same blocks of the base, or insert at the same place.
fn overlap(a: &Region, b: &Region) -> bool {
    match (a.start == a.end, b.start == b.end) {
        (true, true) => a.start == b.start,
        (true, false) => b.start < a.start && a.start < b.end,
        (false, true) => a.start < b.start && b.start < a.end,
        (false, false) => a.start < b.end && b.start < a.end,
    }
}

/// The change `region` names, by the first line of each block it writes, or of the base's
/// blocks it removes.
fn named(base: &[String], region: &Region) -> String {
    let shown = if region.blocks.is_empty() {
        &base[region.start..region.end]
    } else {
        &region.blocks[..]
    };
    shown
        .iter()
        .map(|b| format!("\"{}\"", first_line(b)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn first_line(block: &str) -> &str {
    block.lines().next().unwrap_or_default()
}

/// Writes `markdown`, in its file form, as the text of `target` in the held factory space
/// `factory`, over `current`, with its `factoryChange`, in one transaction. The change records
/// `markdown` as the space gives it back (NXS-674): a padded table, as a person's editor writes
/// it, is stored without its padding, and a version of the padded form would lead the history
/// to a text the space never held.
pub(crate) async fn write(
    opened: &Opened,
    factory: &Space,
    target: &Target,
    current: Option<&Text>,
    markdown: &str,
    record: Record,
) -> Result<Changed, ProposalError> {
    let markdown = &text::rendered(target, markdown);
    let version = version::of_text(markdown);
    let previous = current.map(Text::version);
    let diff = diff::unified(current.map(|t| t.markdown.as_str()).unwrap_or(""), markdown);
    let collection = target.collection();
    let (prime, body) = match target {
        Target::Role(_) => version::split_prime(markdown),
        Target::Genesis => (String::new(), into_space(markdown)),
        Target::Part(_) => (String::new(), markdown.to_owned()),
    };
    let by = member(factory).await?.to_string();
    let now = time::now_micros();
    // An edit inside a table, one whose quote holds a table, is written whole: the text's object is
    // replaced by a new one with the whole text, in the same change as its record. Anchored, two
    // devices that change one cell at once merge their edits character by character, as the core
    // merges any text, into a value neither wrote; written whole, the text is one device's, and
    // the change that lost shows in the history, which is the chain of the part's changes. Every
    // other edit stays anchored, also in a text that holds a table: written whole, it would drop
    // what another device wrote in another paragraph at the same time.
    let in_place = match current {
        None => Ok(Some(RichText::from_markdown(body.as_str()))),
        Some(current) => {
            let reading = factory
                .read_rich_text(collection, current.object.id(), "body")
                .await?;
            let planned = plan(reading.markdown(), &body);
            if planned.iter().any(inside_table) {
                Err(current)
            } else {
                Ok((!planned.is_empty()).then(|| Value::from(anchored(&reading, &planned))))
            }
        }
    };
    let written = match in_place {
        Err(current) => Err(current),
        Ok(body_value) => {
            let written = commit(
                opened,
                factory,
                target,
                Replace::Field(current),
                &version,
                &prime,
                body_value,
                &record,
                previous.as_deref(),
                &diff,
                &by,
                &now,
            )
            .await;
            match (written, current) {
                // The core edits no body that holds HTML from Markdown: written whole too.
                (Err(WriteError::Database(e)), Some(current))
                    if matches!(
                        e.code(),
                        ErrorCode::AnchorInsideMarkup | ErrorCode::EditNotSupported
                    ) =>
                {
                    Err(current)
                }
                (written, _) => Ok(written?),
            }
        }
    };
    if let Err(current) = written {
        commit(
            opened,
            factory,
            target,
            Replace::Object(current),
            &version,
            &prime,
            Some(RichText::from_markdown(body.as_str())),
            &record,
            previous.as_deref(),
            &diff,
            &by,
            &now,
        )
        .await?;
    }
    Ok(Changed {
        target: target.to_string(),
        previous,
        version,
    })
}

/// Whether the planned edit's quote, the Markdown it replaces, holds a table.
fn inside_table(edit: &Planned) -> bool {
    match edit {
        Planned::Replace { quote, .. } => holds_table(quote),
        Planned::Append { .. } => false,
    }
}

/// How [`commit`] writes over the text as it stands.
#[derive(Clone, Copy)]
enum Replace<'t> {
    /// Into its body field, or as a new object where there is none.
    Field(Option<&'t Text>),
    /// As a new object, the one that holds it deleted.
    Object(&'t Text),
}

/// Writes the text of `target` with `body`, the field's new value or edit, and its
/// `factoryChange`, in one transaction.
#[allow(clippy::too_many_arguments)]
async fn commit(
    opened: &Opened,
    factory: &Space,
    target: &Target,
    replace: Replace<'_>,
    version: &str,
    prime: &str,
    body: Option<Value>,
    record: &Record,
    previous: Option<&str>,
    diff: &str,
    by: &str,
    now: &str,
) -> Result<(), WriteError> {
    let collection = target.collection();
    opened
        .write_held(factory, |w| {
            let mut values = vec![("version", Value::from(version))];
            values.extend(body.map(|body| ("body", body)));
            let current = match replace {
                Replace::Field(current) => current,
                Replace::Object(old) => {
                    w.delete(collection, old.object.id())?;
                    None
                }
            };
            if let Target::Role(name) = target {
                values.push(("prime", Value::from(prime)));
                if current.is_none() {
                    values.push(("name", Value::from(name.as_str())));
                }
            }
            match current {
                Some(current) => w.update(collection, current.object.id(), values)?,
                None => {
                    values.push(("createdAt", Value::from(now)));
                    match target {
                        Target::Part(part) => values.push(("part", Value::from(*part))),
                        Target::Genesis => values.push(("author", Value::from(by))),
                        Target::Role(_) => {}
                    }
                    w.create(collection, values).map(drop)?;
                }
            }
            w.create(
                CHANGE,
                change_values(record, previous, version, diff, by, now),
            )
            .map(drop)
        })
        .await
        .map(drop)
}

/// Retires the role `current` in the held factory space `factory`, with its `factoryChange`.
async fn retire(
    opened: &Opened,
    factory: &Space,
    current: &Text,
    record: Record,
) -> Result<(), ProposalError> {
    let version = current.version();
    let by = member(factory).await?.to_string();
    let now = time::now_micros();
    let id = current.object.id();
    opened
        .write_held(factory, |w| {
            w.update(text::ROLE, id, [("retired", Value::from(true))])?;
            w.create(
                CHANGE,
                change_values(&record, Some(&version), &version, "", &by, &now),
            )
            .map(drop)
        })
        .await?;
    Ok(())
}

/// The fields of a `factoryChange`.
fn change_values<'v>(
    record: &Record,
    previous: Option<&str>,
    version: &str,
    diff: &str,
    by: &str,
    at: &str,
) -> Vec<(&'v str, Value)> {
    let mut values = vec![
        ("target", Value::from(record.change.as_str())),
        ("version", Value::from(version)),
        ("diff", Value::from(diff)),
        ("why", Value::from(record.why.as_str())),
        ("source", Value::from(record.source)),
        ("by", Value::from(by)),
        ("at", Value::from(at)),
    ];
    if let Some(previous) = previous {
        values.push(("previous", Value::from(previous)));
    }
    if let Some(proposal) = record.proposal {
        values.push(("proposal", Value::from(proposal)));
    }
    if let Some(ticket) = record.ticket {
        values.push(("ticket", Value::from(ticket)));
    }
    values
}

/// This database's member in the held space `space`.
async fn member(space: &Space) -> Result<MemberId, ProposalError> {
    space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .map(|m| m.id)
        .ok_or_else(|| ProposalError::Database {
            message: "this database's member is not a member of the factory space".to_owned(),
        })
}

#[cfg(test)]
mod tests {
    use super::{merge_blocks, merge_texts};

    #[test]
    fn changes_to_neighbouring_blocks_both_land() {
        assert_eq!(
            merge_blocks(
                "# A\n\nOne.\n\nTwo.\n",
                "# A\n\nOne.\n\nDos.\n",
                "# A\n\nUno.\n\nTwo.\n"
            ),
            Ok("# A\n\nUno.\n\nDos.\n".to_owned())
        );
    }

    #[test]
    fn the_same_change_on_both_sides_is_no_conflict() {
        assert_eq!(
            merge_blocks("# A\n\nOne.\n", "# A\n\nUno.\n", "# A\n\nUno.\n"),
            Ok("# A\n\nUno.\n".to_owned())
        );
    }

    #[test]
    fn a_block_changed_both_ways_and_two_insertions_at_one_place_conflict() {
        assert_eq!(
            merge_blocks("# A\n\nOne.\n", "# A\n\nEins.\n", "# A\n\nUno.\n"),
            Err(vec!["\"Eins.\"".to_owned()])
        );
        assert!(merge_blocks("# A\n", "# A\n\nB.\n", "# A\n\nC.\n").is_err());
    }

    #[test]
    fn an_insertion_beside_a_change_lands_with_it() {
        assert_eq!(
            merge_blocks("# A\n\nOne.\n", "# A\n\nZero.\n\nOne.\n", "# A\n\nUno.\n"),
            Ok("# A\n\nZero.\n\nUno.\n".to_owned())
        );
    }

    #[test]
    fn a_role_merges_its_prime_block_as_a_block_of_its_own() {
        let base = "---\nprime:\n  genesis: full\n---\n\n# Role\n\nOne.\n";
        let current = "---\nprime:\n  genesis: none\n---\n\n# Role\n\nOne.\n";
        let new = "---\nprime:\n  genesis: full\n---\n\n# Role\n\nUno.\n";
        assert_eq!(
            merge_texts(true, base, current, new),
            Ok("---\nprime:\n  genesis: none\n---\n\n# Role\n\nUno.\n".to_owned())
        );
    }
}
