//! Installing the shipped defaults into a repository's factory space (RFC 0013, "Installing the
//! shipped defaults"): [`installed`] reads the text each part holds, and [`write_default`]
//! writes a shipped default into a part with a `factoryChange` of source `shipped-default`. Both
//! run on a person's device only, as every write into the factory space does; [`texts`] reads the
//! same for anyone. Which part gets
//! which state, and so which default is written, is the seam's: it holds the shipped list.

use super::change::{self, Changed, Record};
use super::proposal::{self, needs_a_person, ProposalError};
use super::read::{self, ReadError};
use super::text::{self, file_form, Target};

/// The text a part holds, as a shipped file would hold it: a role with its `prime` block as front
/// matter, LF line endings and one newline at the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub markdown: String,
    /// Whether the part is a retired role, which `install` never writes over.
    pub retired: bool,
}

/// The text of each of `targets` in the repository's factory space, in their order, `None` for a
/// part that holds none, for an install that may then write. A target that names no part is
/// refused with `factory_target_invalid`, and a member that is no person with
/// `factory_change_needs_a_person`.
pub async fn installed(
    opened: &crate::opened::Opened,
    targets: &[&str],
) -> Result<Vec<Option<Installed>>, ProposalError> {
    let (_, space) = proposal::repository(opened)?;
    needs_a_person(proposal::me(space).await?.1)?;
    texts(opened, targets).await
}

/// [`installed`] for a reader: anyone who holds the factory space may read the parts' states.
pub async fn texts(
    opened: &crate::opened::Opened,
    targets: &[&str],
) -> Result<Vec<Option<Installed>>, ProposalError> {
    let targets = parse(targets)?;
    let factory = read::factory(opened).await?;
    let mut found = Vec::with_capacity(targets.len());
    for target in &targets {
        let text = text::find_retired_too(opened, &factory, target).await?;
        found.push(text.map(|text| Installed {
            retired: text::is_retired(target, &text.object),
            markdown: text.markdown,
        }));
    }
    Ok(found)
}

/// Writes `markdown`, a shipped default as its file holds it, into the part `target` with a
/// `factoryChange` of source `shipped-default` and the reason `why`, as the smallest edit of the
/// blocks it changes. A retired role is refused with `role_retired`.
pub async fn write_default(
    opened: &crate::opened::Opened,
    target: &str,
    markdown: &str,
    why: &str,
) -> Result<Changed, ProposalError> {
    let parsed = parse(&[target])?.remove(0);
    proposal::no_html(&parsed, markdown)?;
    let (_, space) = proposal::repository(opened)?;
    needs_a_person(proposal::me(space).await?.1)?;
    let factory = read::factory(opened).await?;
    let current = text::find_retired_too(opened, &factory, &parsed).await?;
    if let (Target::Role(name), Some(text)) = (&parsed, &current) {
        if text::is_retired(&parsed, &text.object) {
            return Err(ProposalError::RoleRetired { name: name.clone() });
        }
    }
    let record = Record {
        change: parsed.to_string(),
        source: "shipped-default",
        why: why.to_owned(),
        proposal: None,
        ticket: None,
    };
    change::write(
        opened,
        &factory,
        &parsed,
        current.as_ref(),
        &file_form(markdown),
        record,
    )
    .await
}

fn parse(targets: &[&str]) -> Result<Vec<Target>, ProposalError> {
    targets
        .iter()
        .map(|t| {
            Target::parse(t).ok_or_else(|| {
                ProposalError::Read(ReadError::TargetInvalid {
                    target: (*t).to_owned(),
                })
            })
        })
        .collect()
}
