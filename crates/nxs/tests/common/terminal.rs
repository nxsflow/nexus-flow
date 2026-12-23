//! A person at a terminal, for the tests of commands that ask: `nxs` writes its questions to a
//! shared buffer, and the person answers each new one with a line on stdin, such as the two words
//! `nxs member requests` asks for once it challenged a request.

#![allow(dead_code)]

use std::cell::RefCell;
use std::io::{self, Read, Write};
use std::rc::Rc;

use nexus_flow_facade::testing::pairing::Asking;
use nxs::Outcome;

/// What the person types in answer to the question `nxs` asked last.
pub type Person<'a> = &'a dyn Fn(&str) -> String;

/// Runs `run` with a stdin the person answers and an out the questions go to, and returns the
/// outcome with every question asked.
pub fn in_terminal(
    person: Person<'_>,
    run: impl FnOnce(&mut dyn Read, &mut dyn Write) -> Outcome,
) -> (Outcome, String) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let mut out = Shared(Rc::clone(&asked));
    let mut stdin = Answers {
        asked: Rc::clone(&asked),
        answered: 0,
        pending: Vec::new(),
        person,
    };
    let outcome = run(&mut stdin, &mut out);
    let questions = String::from_utf8_lossy(&asked.borrow()).into_owned();
    (outcome, questions)
}

/// Where `nxs` writes its questions, shared with the person who reads them.
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// stdin: a line from the person each time `nxs` asked something new.
struct Answers<'a> {
    asked: Rc<RefCell<Vec<u8>>>,
    answered: usize,
    pending: Vec<u8>,
    person: Person<'a>,
}

impl Read for Answers<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pending.is_empty() {
            let asked = self.asked.borrow();
            if asked.len() == self.answered {
                return Ok(0);
            }
            let question = String::from_utf8_lossy(&asked[self.answered..]).into_owned();
            self.answered = asked.len();
            self.pending = format!("{}\n", (self.person)(&question)).into_bytes();
            self.pending.reverse();
        }
        let mut n = 0;
        while n < buf.len() {
            match self.pending.pop() {
                Some(byte) => {
                    buf[n] = byte;
                    n += 1;
                }
                None => break,
            }
        }
        Ok(n)
    }
}

/// The two positions a question "Type word <n> and word <m> …" asks for.
pub fn positions(question: &str) -> [usize; 2] {
    let after = question.rsplit("Type word ").next().expect("a question");
    let numbers: Vec<usize> = after
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .take(2)
        .map(|s| s.parse().unwrap())
        .collect();
    [numbers[0], numbers[1]]
}

/// A person who answers the request (Enter), and then types the two words `asking` shows once it
/// was challenged.
pub fn typing(asking: &Asking) -> impl Fn(&str) -> String + '_ {
    move |question| match question.contains("Type word ") {
        true => {
            let challenge = asking.challenged();
            assert_eq!(challenge.positions, positions(question), "{question}");
            challenge.words.join(" ")
        }
        false => String::new(),
    }
}
