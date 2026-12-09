//! `nxs ticket list` (RFC 0002, "Commands, JSON and the seam"; RFC 0005, "Ranking", for
//! `--focus` and `--goal`): the tickets `Engine::tickets` returns for the query the flags give,
//! each as a [`Row`]. Without `--limit` it prints them as
//! an array; with it, as an object with the items and the total, and with `--paginate` also the
//! next page's token and whether the token given restarted, as v1's `list` printed them, in v1's
//! key order (the owner, NEX-256). The Markdown is a table of the tickets, with the total, the
//! token and the restart below it when the JSON has them. In a terminal it prints aligned columns
//! ([`pretty`]).

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, NextPage, Options, TicketQuery};
use serde::Serialize;

use super::record::Row;
use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::{Render, Style};

mod next;
mod pretty;

pub use next::Next;
pub(super) use pretty::shown;

/// The arguments of `nxs ticket list`.
#[derive(Debug, Args)]
pub struct ListArgs {
    /// Only this status: open, in_progress or closed.
    #[arg(long)]
    status: Option<String>,
    /// Only this type; repeat it for several.
    #[arg(long = "type")]
    types: Vec<String>,
    /// Only the children of this epic, by key or object id.
    #[arg(long = "in")]
    within: Option<String>,
    /// Only the tickets carrying this label.
    #[arg(long)]
    label: Option<String>,
    /// Only the tickets this identity holds, as stored, such as member:<member id>.
    #[arg(long)]
    assignee: Option<String>,
    /// Only the owner's queue: the open questions, and the open tickets the owner's account holds
    /// (status open, as v1's --status open).
    #[arg(long)]
    owner: bool,
    /// Only the tickets in a goal's focus, directly or through an epic or a dependency, in the
    /// order of their goals.
    #[arg(long)]
    focus: bool,
    /// Only the tickets that serve this goal, by key or object id.
    #[arg(long, value_name = "goal")]
    goal: Option<String>,
    /// id (key order, the default) or rank (the order of next).
    #[arg(long)]
    sort: Option<String>,
    /// At most this many tickets, with the total besides.
    #[arg(long)]
    limit: Option<usize>,
    /// Hand out a token for the next page; needs --limit.
    #[arg(long)]
    paginate: bool,
    /// The token a previous page handed out; needs --paginate.
    #[arg(long)]
    token: Option<String>,
}

/// What `list` prints.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Listed {
    /// Without `--limit`: every ticket.
    All(Vec<Row>),
    /// With `--limit`.
    Page(Page),
}

/// The keys in v1's order, which v1 printed sorted: `items`, then `next_token` and `restarted`
/// with `--paginate`, then `total`.
#[derive(Debug, Serialize)]
pub struct Page {
    items: Vec<Row>,
    /// With `--paginate` only.
    #[serde(flatten)]
    paging: Option<Paging>,
    total: usize,
}

#[derive(Debug, Serialize)]
struct Paging {
    next_token: Option<String>,
    restarted: bool,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ListArgs,
) -> Result<Listed, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let (limited, paginate) = (args.limit.is_some(), args.paginate);
    let query = TicketQuery {
        status: args.status,
        types: args.types,
        within: args.within,
        label: args.label,
        assignee: args.assignee,
        owner: args.owner,
        focus: args.focus,
        goal: args.goal,
        sort: args.sort,
        limit: args.limit,
        paginate: args.paginate,
        token: args.token,
        ..TicketQuery::default()
    };
    let page = block_on(engine.tickets(query))?;
    Ok(listed(page, limited, paginate))
}

/// What a page prints as: an array without a limit; with it, the items and the total, and with
/// `paginate` also the token and the restart.
pub fn listed(page: NextPage, limited: bool, paginate: bool) -> Listed {
    let items = page.items.iter().map(Row::from).collect();
    if !limited {
        return Listed::All(items);
    }
    Listed::Page(Page {
        items,
        total: page.total,
        paging: paginate.then_some(Paging {
            next_token: page.next_token,
            restarted: page.restarted,
        }),
    })
}

impl Listed {
    /// The tickets, of every ticket or of the page.
    fn rows(&self) -> &[Row] {
        match self {
            Listed::All(rows) => rows,
            Listed::Page(page) => &page.items,
        }
    }
}

impl Render for Listed {
    /// The tickets in aligned columns, with a footer that counts them by status.
    fn pretty(&self, style: &Style) -> String {
        pretty::screen(self, style)
    }

    /// A table of the tickets: key, type, status, priority and title; below it, as a list, the
    /// total, the next page's token and whether the token restarted, those the JSON has.
    fn markdown(&self) -> String {
        let rows = match self {
            Listed::All(rows) => rows,
            Listed::Page(page) => &page.items,
        };
        let mut text = String::from(
            "| key | type | status | priority | title |\n| --- | --- | --- | --- | --- |\n",
        );
        for row in rows {
            let priority = row
                .priority
                .map_or_else(|| "-".to_owned(), |p| format!("P{p}"));
            text.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                row.key,
                row.kind,
                row.status,
                priority,
                row.title.replace('|', "\\|")
            ));
        }
        if let Listed::Page(page) = self {
            text.push_str(&format!("\n- Total: {}\n", page.total));
            if let Some(paging) = &page.paging {
                let token = paging.next_token.as_deref().unwrap_or("-");
                text.push_str(&format!(
                    "- Next token: {token}\n- Restarted: {}\n",
                    paging.restarted
                ));
            }
        }
        text
    }
}
