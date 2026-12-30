//! `nxs prime`'s budget (RFC 0013, "`nxs prime`", "The budget"): it prints within 64 KiB of
//! Markdown, or the role's `prime` block's `budget` in KiB. When the parts exceed it, it lowers
//! them one step at a time, in this order, until the output fits or nothing more can be lowered:
//!
//! 1. the decisions: with the role's topics they are already cut to those and `all`; without, to
//!    the newest that fit beside the other parts, with a line naming how many are printed;
//! 2. the goals from `full` to `outline`;
//! 3. GENESIS from `full` to `outline`, then to `pointer`;
//! 4. the tickets to their first three.
//!
//! The usage, the role, FACTORY and CONFIG are never lowered. The decisions, cut first, take what
//! the later steps free, and a later step is taken only while the output exceeds the budget with
//! no decision at all, never to make room for more decisions. A cut after which every decision is
//! printed is not reported. Every step taken is listed under "# Budget", with where the full text
//! is; when the parts left alone still exceed the budget, the list says so. The list counts toward
//! the budget.
//!
//! In JSON, `budget` is `{limit, used, fits, lowered: [{part, from, to}]}`, `used` being the bytes
//! of the Markdown rendering, the list included.

use nexus_flow_facade::{Engine, PrimeMode, PrimeTickets, SessionRole};
use serde::Serialize;

use super::{tickets, Prime};
use crate::cmd::decision::record::Line;
use crate::error::CliError;
use crate::output::{Render, Style};

/// The budget and what fitting into it did.
#[derive(Debug, Serialize)]
pub struct Budget {
    /// The budget in bytes.
    limit: usize,
    /// The bytes of the Markdown rendering.
    used: usize,
    /// Whether `used` is within `limit`.
    fits: bool,
    lowered: Vec<Lowered>,
}

/// One step the budget took.
#[derive(Debug, Serialize)]
struct Lowered {
    part: &'static str,
    from: &'static str,
    to: &'static str,
    /// The report's line for it: what changed and where the rest is; not in JSON.
    #[serde(skip)]
    line: String,
}

/// The decisions the budget left out: the newest `shown` of `of` are printed.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct DecisionsCut {
    pub shown: usize,
    pub of: usize,
}

impl DecisionsCut {
    /// The line under "# Decisions in force".
    pub fn line(&self) -> String {
        format!(
            "Only the newest {} of {} decisions in force fit the budget; `nxs decision list --current` lists every one.\n",
            self.shown, self.of
        )
    }
}

impl Budget {
    /// A budget of `kib` KiB that nothing was fitted into yet.
    pub fn new(kib: u16) -> Budget {
        Budget {
            limit: usize::from(kib) * 1024,
            used: 0,
            fits: true,
            lowered: Vec::new(),
        }
    }

    /// The "# Budget" part, or nothing when nothing was lowered and it fits.
    pub fn markdown(&self) -> String {
        match self.report() {
            Some(report) => format!("# Budget\n\n{report}"),
            None => String::new(),
        }
    }

    /// The part for a person.
    pub fn pretty(&self, style: &Style) -> String {
        match self.report() {
            Some(report) => format!("Budget\n{}\n", style.dim(report.trim_end())),
            None => String::new(),
        }
    }

    fn report(&self) -> Option<String> {
        if self.lowered.is_empty() && self.fits {
            return None;
        }
        let kib = self.limit / 1024;
        let mut text = String::new();
        if !self.lowered.is_empty() {
            text.push_str(&format!(
                "This prime holds to {kib} KiB of Markdown. To fit, it lowered:\n\n"
            ));
            for step in &self.lowered {
                text.push_str(&format!("- {}\n", step.line));
            }
        }
        if !self.fits {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&format!(
                "The usage, the role, FACTORY and CONFIG alone exceed the budget of {kib} KiB, and are printed in full all the same.\n"
            ));
        }
        Some(text)
    }
}

/// Fits `prime` into its budget, as the module says. `topics` is whether the decisions are
/// already cut to the role's topics; `role` reads the tickets again when they are cut.
pub fn fit(
    prime: &mut Prime,
    engine: &Engine,
    role: Option<&SessionRole>,
    topics: bool,
) -> Result<(), CliError> {
    let limit = prime.budget.limit;
    if size(prime) > limit {
        let cut = !topics && !prime.decisions.decisions.is_empty();
        let all: Vec<Line> = if cut {
            std::mem::take(&mut prime.decisions.decisions)
        } else {
            Vec::new()
        };
        let of = all.len();
        // With the decisions cut, whether the rest fits with none of them, the cut and its report
        // line included: only then are the other parts left alone.
        let fits = |prime: &mut Prime| {
            if cut {
                with_cut(prime, of, of, |prime| size(prime) <= limit)
            } else {
                size(prime) <= limit
            }
        };
        for step in [Step::Goals, Step::Genesis, Step::Genesis, Step::Tickets] {
            if fits(prime) {
                break;
            }
            if let Some(done) = step.take(prime, engine, role)? {
                prime.budget.lowered.push(done);
            }
        }
        if cut {
            let shown = newest(prime, &all, limit);
            prime.decisions.decisions = all.into_iter().skip(of - shown).collect();
            if shown < of {
                prime.decisions_cut = Some(DecisionsCut { shown, of });
                prime.budget.lowered.insert(0, decisions_step(shown, of));
            }
        }
    }
    prime.budget.used = size(prime);
    prime.budget.fits = prime.budget.used <= limit;
    if !prime.budget.fits {
        // The report now says so, which the size counts too.
        prime.budget.used = size(prime);
    }
    Ok(())
}

/// The decisions' step: the newest `shown` of `of`.
fn decisions_step(shown: usize, of: usize) -> Lowered {
    Lowered {
        part: "decisions",
        from: "all",
        to: "newest",
        line: format!(
            "decisions: all → the newest {shown} of {of}; `nxs decision list --current` lists every one."
        ),
    }
}

/// `measure` on `prime` with its decisions cut to the newest `shown` of `of`, their line and their
/// step in the report; `prime` holds none of the decisions. A count of `of` shown measures the
/// longest such lines.
fn with_cut<T>(
    prime: &mut Prime,
    shown: usize,
    of: usize,
    measure: impl FnOnce(&mut Prime) -> T,
) -> T {
    prime.decisions_cut = Some(DecisionsCut { shown, of });
    prime.budget.lowered.insert(0, decisions_step(shown, of));
    let measured = measure(prime);
    prime.budget.lowered.remove(0);
    prime.decisions_cut = None;
    measured
}

/// The bytes of `prime`'s Markdown.
fn size(prime: &Prime) -> usize {
    prime.markdown().len()
}

/// How many of the newest of `all` fit within `limit` beside the rest of `prime`, which holds none
/// of them.
fn newest(prime: &mut Prime, all: &[Line], limit: usize) -> usize {
    let sizes: Vec<usize> = all.iter().map(|line| line.markdown().len()).collect();
    // A blank line separates the decisions from what precedes them.
    let whole = size(prime) + 1 + sizes.iter().sum::<usize>();
    if whole <= limit {
        return all.len();
    }
    let mut used = with_cut(prime, all.len(), all.len(), |prime| size(prime));
    let mut shown = 0;
    for size in sizes.iter().rev() {
        let gap = usize::from(shown == 0);
        if used + gap + size > limit {
            break;
        }
        used += gap + size;
        shown += 1;
    }
    shown
}

/// A lowering after the decisions'.
#[derive(Clone, Copy)]
enum Step {
    Goals,
    Genesis,
    Tickets,
}

impl Step {
    /// Takes the step on `prime`, when it can be taken, and reports it.
    fn take(
        self,
        prime: &mut Prime,
        engine: &Engine,
        role: Option<&SessionRole>,
    ) -> Result<Option<Lowered>, CliError> {
        Ok(match self {
            Step::Goals => lower(&mut prime.goals, "goals", PrimeMode::Full),
            Step::Genesis => lower(&mut prime.genesis, "genesis", PrimeMode::Full)
                .or_else(|| lower(&mut prime.genesis, "genesis", PrimeMode::Outline)),
            Step::Tickets => {
                let (Some(role), Some(tickets::Tickets::Next { limit, .. })) =
                    (role, &prime.tickets)
                else {
                    return Ok(None);
                };
                if *limit <= 3 {
                    return Ok(None);
                }
                let from = *limit;
                prime.tickets = Some(tickets::Tickets::read(
                    engine,
                    PrimeTickets::Next { limit: 3 },
                    role,
                )?);
                Some(Lowered {
                    part: "tickets",
                    from: "next",
                    to: "first three",
                    line: format!(
                        "tickets: the next {from} → the first three; `nxs ticket next --limit {from}` lists them all."
                    ),
                })
            }
        })
    }
}

/// Lowers `part` one mode when it is printed in `from`: `full` to `outline`, `outline` to
/// `pointer`.
fn lower(
    part: &mut Option<super::factory_text::FactoryText>,
    name: &'static str,
    from: PrimeMode,
) -> Option<Lowered> {
    let text = part.take()?;
    if text.mode() != from {
        *part = Some(text);
        return None;
    }
    let (to, from_name, to_name) = match from {
        PrimeMode::Full => (PrimeMode::Outline, "full", "outline"),
        _ => (PrimeMode::Pointer, "outline", "pointer"),
    };
    let lowered = text.in_mode(to);
    let line = format!("{name}: {from_name} → {to_name}; {}.", lowered.full_at());
    *part = Some(lowered);
    Some(Lowered {
        part: name,
        from: from_name,
        to: to_name,
        line,
    })
}
