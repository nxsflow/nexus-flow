//! The `challenged` event of `nxs session request-pairing` (RFC 0012, "A cloud session starts a
//! project", step 6; NXS-649): once a device of the account challenged the session's request, the
//! session shows the person the two words at the positions that device drew, at once and unasked,
//! and the person types them on that device. The event says so itself, so an agent that reads it
//! from a background task need not be asked for the words.
//!
//! In JSON (`--json`, or stdout not a terminal, as an agent reads it) it is one line, `session`,
//! `state: "challenged"`, `positions`, `words` and `next`, the sentence the agent shows. For a
//! person in a terminal (the pretty format, and `--md`) it is that sentence alone.

use nexus_flow_facade::PairingChallenge;
use serde::Serialize;

use crate::output::Format;

/// The `challenged` line, with its keys in the order RFC 0011 lists them.
#[derive(Debug, Serialize)]
struct Line<'a> {
    session: &'a str,
    state: &'static str,
    positions: [usize; 2],
    words: &'a [String; 2],
    next: String,
}

/// The sentence that tells the person which words to type: both positions, each with its word.
fn shown(challenge: &PairingChallenge) -> String {
    let [first, second] = challenge.positions;
    let [one, two] = &challenge.words;
    format!(
        "Show the person these two words now: word {first} is \"{one}\", word {second} is \"{two}\". They type them on manufakt.io's page, which drew these positions."
    )
}

/// The `challenged` event of the session `session` as `format` prints it, ending in a newline.
pub(super) fn line(format: Format, session: &str, challenge: &PairingChallenge) -> String {
    let mut text = match format {
        Format::Json => serde_json::to_string(&Line {
            session,
            state: "challenged",
            positions: challenge.positions,
            words: &challenge.words,
            next: format!(
                "{} Show them only to this person, in this conversation, without waiting to be asked; never in a ticket, a decision, a note or a log.",
                shown(challenge)
            ),
        })
        .expect("a line serializes"),
        Format::Md | Format::Pretty(_) => shown(challenge),
    };
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;
    use crate::output::Style;

    const SESSION: &str = "5d6e0000000000000000000000000033";

    fn challenge() -> PairingChallenge {
        PairingChallenge {
            positions: [3, 18],
            words: ["alpha".to_owned(), "bravo".to_owned()],
        }
    }

    #[test]
    fn in_json_it_is_one_line_with_the_positions_the_words_and_what_to_show_now() {
        let text = line(Format::Json, SESSION, &challenge());

        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(
            text.starts_with(&format!(
                "{{\"session\":\"{SESSION}\",\"state\":\"challenged\",\"positions\":[3,18],\"words\":[\"alpha\",\"bravo\"],\"next\":"
            )),
            "the keys in RFC 0011's order, next last: {text}"
        );
        let parsed: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed["session"], SESSION);
        assert_eq!(parsed["state"], "challenged");
        assert_eq!(parsed["positions"], json!([3, 18]));
        assert_eq!(parsed["words"], json!(["alpha", "bravo"]));
        let next = parsed["next"].as_str().unwrap();
        assert!(
            next.starts_with(
                "Show the person these two words now: word 3 is \"alpha\", word 18 is \"bravo\"."
            ),
            "{next}"
        );
        assert!(next.contains("without waiting to be asked"), "{next}");
        assert!(next.contains("only to this person"), "{next}");
    }

    #[test]
    fn for_a_person_it_is_the_sentence_alone() {
        let style = Style {
            color: false,
            width: 80,
            verbose: false,
            now: 0,
        };
        let expected = "Show the person these two words now: word 3 is \"alpha\", word 18 is \"bravo\". They type them on manufakt.io's page, which drew these positions.\n";

        assert_eq!(line(Format::Pretty(style), SESSION, &challenge()), expected);
        assert_eq!(line(Format::Md, SESSION, &challenge()), expected);
    }
}
