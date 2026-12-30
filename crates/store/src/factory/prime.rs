//! What `nxs prime` reads of the rules (RFC 0013, "`nxs prime`", "Until the switch"): a
//! member that holds the repository's factory space, such as pm, reads its role, FACTORY, CONFIG
//! and GENESIS there once the space holds a FACTORY. Every other reader, and every reader of a
//! repository whose factory space holds no FACTORY yet, reads the files of the working tree:
//! `factory/roles/<role>.md`, `factory/FACTORY.md`, `factory/CONFIG.md` and
//! `factory/GENESIS.md`.
//!
//! A role session is no member of the factory space. It reads the copies pm writes into its
//! role's ad-hoc space (RFC 0013, "How a role session reads its rules"): once that space holds a
//! copy of FACTORY, the role, FACTORY, CONFIG and GENESIS are each the newest copy of its target,
//! and a part without one is missing. Until then it reads its files. A reader takes its rules
//! from one source, never from two.
//!
//! GENESIS moves into the factory space with `nxs factory import`. Until then the factory space
//! holds none, and a reader of the space reads the repository space's GENESIS (RFC 0004), as
//! `Engine::genesis` does.
//!
//! Each text carries its version, computed as the factory space computes it (see
//! [`super::version`]), from the file's content for a file, so the same text gives the same
//! version from either source.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use nocentraldb::Space;

use super::copy;
use super::read::{factory as held_factory, ReadError};
use super::text::{self, file_form, Target};
use super::version;
use crate::genesis_text;
use crate::members::ad_hoc;
use crate::members::prime_block::{self, PrimeBlock, RoleError, RoleErrorCode};
use crate::opened::Opened;

/// Where a text was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The repository's factory space: `factory_space`.
    FactorySpace,
    /// The repository space, for GENESIS before it moves: `repository_space`.
    RepositorySpace,
    /// The working tree's `factory/` folder: `files`.
    Files,
    /// The copies pm wrote into a role session's ad-hoc space: `ad_hoc_copy`.
    AdHocCopy,
}

impl Source {
    /// The source as `nxs prime` prints it.
    pub fn as_str(self) -> &'static str {
        match self {
            Source::FactorySpace => "factory_space",
            Source::RepositorySpace => "repository_space",
            Source::Files => "files",
            Source::AdHocCopy => "ad_hoc_copy",
        }
    }
}

/// One text of the rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub source: Source,
    /// The file, relative to the repository's root, when it is read from the files.
    pub path: Option<&'static str>,
    /// The text as Markdown; `None` when its source holds none.
    pub markdown: Option<String>,
    /// The text's version; `None` without a text.
    pub version: Option<String>,
}

/// FACTORY, CONFIG and GENESIS, and where the rules are read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rules {
    /// [`Source::FactorySpace`], [`Source::AdHocCopy`] or [`Source::Files`]: where the role comes
    /// from too, and the goals from the spaces unless it is the files.
    pub source: Source,
    pub factory: Rule,
    pub config: Rule,
    pub genesis: Rule,
}

/// A role's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleText {
    pub source: Source,
    /// The role's body, without its `prime` block; `None` when the role is missing.
    pub body: Option<String>,
    /// The role's version, from its `prime` block and its body together.
    pub version: Option<String>,
    /// The role's `prime` block, or why it gives none.
    pub prime: Result<Option<PrimeBlock>, RoleError>,
}

/// FACTORY, CONFIG and GENESIS as this member reads them.
pub async fn rules(opened: &Opened) -> Result<Rules, ReadError> {
    if let Some(space) = with_copies(opened).await? {
        return Ok(Rules {
            source: Source::AdHocCopy,
            factory: from_copy(opened, &space, "factory").await?,
            config: from_copy(opened, &space, "config").await?,
            genesis: from_copy(opened, &space, "genesis").await?,
        });
    }
    let Some(space) = with_factory(opened).await? else {
        let root = opened.checkout().map(|c| c.path.clone());
        let file = |path| from_file(root.as_deref(), path);
        return Ok(Rules {
            source: Source::Files,
            factory: file("factory/FACTORY.md"),
            config: file("factory/CONFIG.md"),
            genesis: file("factory/GENESIS.md"),
        });
    };
    let factory = from_space(opened, &space, &Target::Part("factory")).await?;
    let config = from_space(opened, &space, &Target::Part("config")).await?;
    let mut genesis = from_space(opened, &space, &Target::Genesis).await?;
    if genesis.markdown.is_none() {
        let copy = genesis_text::read(opened)
            .await
            .map_err(|e| ReadError::Database {
                message: e.to_string(),
            })?;
        if let Some(copy) = copy {
            let markdown = file_form(&copy.markdown);
            genesis = Rule {
                source: Source::RepositorySpace,
                path: None,
                version: Some(version::of_text(&markdown)),
                markdown: Some(markdown),
            };
        }
    }
    Ok(Rules {
        source: Source::FactorySpace,
        factory,
        config,
        genesis,
    })
}

/// The role `name` as this member reads it: from its newest copy when this member's ad-hoc space
/// holds a copy of FACTORY, from the factory space when it holds a FACTORY and this member holds
/// it, else from `factory/roles/<name>.md` in the working tree. A role missing
/// from its source is [`RoleErrorCode::RoleMissing`]; without a checkout the files give nothing
/// and no error.
pub async fn role(opened: &Opened, name: &str) -> Result<RoleText, ReadError> {
    if let Some(space) = with_copies(opened).await? {
        let target = format!("role:{name}");
        return Ok(match copy::newest(opened.db(), &space, &target).await? {
            Some(copy) => {
                let (_, body) = version::split_prime(&copy.body);
                RoleText {
                    source: Source::AdHocCopy,
                    prime: prime_block::parse(&target, &copy.body),
                    version: Some(copy.version),
                    body: Some(body),
                }
            }
            None => RoleText {
                source: Source::AdHocCopy,
                body: None,
                version: None,
                prime: Err(RoleError {
                    code: RoleErrorCode::RoleMissing,
                    message: format!("the ad-hoc space holds no copy of the role {name}"),
                }),
            },
        });
    }
    if let Some(space) = with_factory(opened).await? {
        let found = text::find(opened, &space, &Target::Role(name.to_owned())).await?;
        return Ok(match found {
            Some(found) => {
                let (_, body) = version::split_prime(&found.markdown);
                RoleText {
                    source: Source::FactorySpace,
                    prime: prime_block::parse(&format!("role:{name}"), &found.markdown),
                    version: Some(found.version()),
                    body: Some(body),
                }
            }
            None => RoleText {
                source: Source::FactorySpace,
                body: None,
                version: None,
                prime: Err(RoleError {
                    code: RoleErrorCode::RoleMissing,
                    message: format!("the factory space holds no role {name}"),
                }),
            },
        });
    }
    let path = format!("factory/roles/{name}.md");
    let Some(checkout) = opened.checkout() else {
        return Ok(RoleText {
            source: Source::Files,
            body: None,
            version: None,
            prime: Ok(None),
        });
    };
    Ok(match fs::read_to_string(checkout.path.join(&path)) {
        Ok(markdown) => {
            let markdown = markdown.replace("\r\n", "\n");
            let (_, body) = version::split_prime(&markdown);
            RoleText {
                source: Source::Files,
                prime: prime_block::parse(&path, &markdown),
                version: Some(version::of_text(&markdown)),
                body: Some(body),
            }
        }
        Err(e) => RoleText {
            source: Source::Files,
            body: None,
            version: None,
            prime: Err(RoleError {
                code: if e.kind() == ErrorKind::NotFound {
                    RoleErrorCode::RoleMissing
                } else {
                    RoleErrorCode::InvalidPrimeBlock
                },
                message: if e.kind() == ErrorKind::NotFound {
                    format!("the role file {path} is missing from the working tree")
                } else {
                    format!("the role file {path} cannot be read: {e}")
                },
            }),
        },
    })
}

/// The repository's factory space, when this member holds it and it holds a FACTORY: the rules
/// are read there. `None` when the repository names no factory space, this member is no member
/// of it, or it holds no FACTORY yet.
pub async fn with_factory(opened: &Opened) -> Result<Option<Space>, ReadError> {
    let space = match held_factory(opened).await {
        Ok(space) => space,
        Err(ReadError::SpaceMissing | ReadError::SpaceNotHeld { .. }) => return Ok(None),
        Err(e) => return Err(e),
    };
    let factory = text::find(opened, &space, &Target::Part("factory")).await?;
    Ok(factory.map(|_| space))
}

/// The ad-hoc space of this session's role, when it holds a copy of FACTORY: the rules are read
/// from the copies there. `None` for a member that is no session, a session without such a space,
/// and a space that holds no copy of FACTORY yet.
pub async fn with_copies(opened: &Opened) -> Result<Option<Space>, ReadError> {
    if opened.session().is_none() {
        return Ok(None);
    }
    let space = ad_hoc::own_space(opened)
        .await
        .map_err(|e| ReadError::Database {
            message: e.to_string(),
        })?;
    let Some(space) = space else {
        return Ok(None);
    };
    let factory = copy::newest(opened.db(), &space, "factory").await?;
    Ok(factory.map(|_| space))
}

/// The newest copy of `target` in the ad-hoc space `space`.
async fn from_copy(opened: &Opened, space: &Space, target: &str) -> Result<Rule, ReadError> {
    let found = copy::newest(opened.db(), space, target).await?;
    Ok(Rule {
        source: Source::AdHocCopy,
        path: None,
        version: found.as_ref().map(|c| c.version.clone()),
        markdown: found.map(|c| c.body),
    })
}

/// The text of `target` in the factory space `space`.
async fn from_space(opened: &Opened, space: &Space, target: &Target) -> Result<Rule, ReadError> {
    let found = text::find(opened, space, target).await?;
    Ok(Rule {
        source: Source::FactorySpace,
        path: None,
        version: found.as_ref().map(text::Text::version),
        markdown: found.map(|t| t.markdown),
    })
}

/// The file `path` under the repository's root `root`, unchanged.
fn from_file(root: Option<&Path>, path: &'static str) -> Rule {
    let markdown = root.and_then(|root| fs::read_to_string(root.join(path)).ok());
    Rule {
        source: Source::Files,
        path: Some(path),
        version: markdown.as_deref().map(version::of_text),
        markdown,
    }
}
