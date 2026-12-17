//! The lines the setup tells the person (RFC 0012, "The output"): one line per step, a check mark
//! once it is done and a spinner while it waits, and nothing that reads like an error when nothing
//! failed. In a terminal the person types in, a waiting step shows a spinner, the link is offered
//! on `c`, and the menu is drawn here. Without one, the lines come without the spinner, each once
//! its step ends, on stderr when stdout is no terminal.
//!
//! In the process's own terminal a thread draws the spinner and answers `c`, and another reads the
//! keys in raw mode and ends the process on Ctrl-C once the terminal is put back. A test's
//! terminal gets the spinner's first frame, and the keys the person typed are read once a wait
//! begins.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::menu::{keys, Key};
use super::raw::Raw;
use crate::output::Style;

/// The frames of the spinner.
const FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

/// How long a frame of the spinner stays.
const FRAME: Duration = Duration::from_millis(80);

/// Clears the line the cursor is on and goes to its start.
const CLEAR_LINE: &str = "\r\x1b[2K";

/// Where the lines go.
pub enum Out<'a> {
    /// The terminal, or what stands for it in a test.
    Screen(&'a mut dyn Write),
    /// stderr, when stdout is no terminal.
    Stderr(Box<dyn Write + Send>),
}

/// The lines of one setup.
pub struct Lines<'a> {
    out: Out<'a>,
    /// A person types in the terminal: the menu, the spinner and `c` for the link.
    live: bool,
    /// The terminal is the process's own, so threads draw the spinner and read the keys.
    process: bool,
    color: bool,
    /// The link `c` shows.
    link: Option<String>,
    /// The waiting step on screen, after its spinner.
    waiting: Option<String>,
    /// The thread that draws the spinner.
    ticker: Option<Ticker>,
    /// The keys the reading thread sends, while no spinner takes them.
    keys: Option<Receiver<Key>>,
    /// The terminal in raw mode while the keys are read.
    raw: Option<Raw>,
    /// A question waits for its answer: Ctrl-C answers it instead of ending the process.
    asking: Arc<AtomicBool>,
}

/// The person's answer to a question of yes or no.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    /// Ctrl-C, Ctrl-D, Esc, or the input ended.
    Stopped,
}

impl<'a> Lines<'a> {
    /// Lines to `out`; `live` when a person types in the terminal, `process` when that terminal
    /// is the process's own, and `color` when colour is on.
    pub fn new(out: Out<'a>, live: bool, process: bool, color: bool) -> Lines<'a> {
        Lines {
            out,
            live,
            process: live && process,
            color: color && live,
            link: None,
            waiting: None,
            ticker: None,
            keys: None,
            raw: None,
            asking: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Whether a person types in the terminal.
    pub fn live(&self) -> bool {
        self.live
    }

    /// The style the lines and the menu are drawn in.
    pub fn style(&self) -> Style {
        Style {
            color: self.color,
            width: crate::terminal::DEFAULT_WIDTH,
            verbose: false,
            now: 0,
        }
    }

    /// The process's terminal in raw mode, while the menu reads its keys.
    pub fn raw(&self) -> Option<Raw> {
        match self.process {
            true => Raw::enter(),
            false => None,
        }
    }

    /// A step that is done.
    pub fn done(&mut self, text: &str) {
        let mark = self.style().ok("\u{2713}");
        self.line(&format!("{mark} {text}"));
    }

    /// A step that happened, which the person may act on, such as the browser that opened.
    pub fn note(&mut self, text: &str) {
        self.line(&format!("\u{2192} {text}"));
    }

    /// A hint under a step, shown only to a person who can act on it in the terminal.
    pub fn hint(&mut self, text: &str) {
        if self.live {
            let text = self.style().dim(text);
            self.line(&format!("  {text}"));
        }
    }

    /// The link to open in a browser, on a line of its own.
    pub fn link(&mut self, url: &str) {
        self.item(url);
    }

    /// A line set in under the step above it, such as a word to type.
    pub fn item(&mut self, text: &str) {
        self.line(&format!("  {text}"));
    }

    /// The link `c` shows from now on.
    pub fn offer(&mut self, url: &str) {
        self.link = Some(url.to_owned());
    }

    /// A step that waits: its spinner in a terminal a person types in, nothing otherwise.
    pub fn wait(&mut self, text: &str) {
        if !self.live {
            return;
        }
        self.clear();
        self.waiting = Some(text.to_owned());
        match (self.process, self.keys.take()) {
            (true, Some(keys)) => {
                self.ticker = Some(Ticker::start(text, self.link.clone(), keys, self.color))
            }
            (_, keys) => {
                self.keys = keys;
                self.write(&format!("{} {text}", FRAMES[0]));
            }
        }
    }

    /// Reads the keys the person types while the setup waits: `c` shows the link, and Ctrl-C
    /// ends the process once the terminal is put back. In a test's terminal, what the person
    /// typed so far is read once.
    pub fn listen(&mut self, stdin: &mut dyn Read) {
        if !self.live || self.raw.is_some() {
            return;
        }
        if !self.process {
            let mut bytes = [0u8; 64];
            let n = stdin.read(&mut bytes).unwrap_or(0);
            if keys(&bytes[..n]).contains(&Key::Char('c')) {
                self.show_link();
            }
            return;
        }
        let Some(raw) = Raw::enter() else {
            return;
        };
        let restore = raw.restorer();
        self.raw = Some(raw);
        let (send, receive) = mpsc::channel();
        // This thread stays blocked on stdin until the process exits, once the setup no longer
        // reads keys (accepted, as for the Enter the hand-off waited for before NXS-563).
        let asking = Arc::clone(&self.asking);
        thread::spawn(move || read_keys(&send, restore, &asking));
        match self.waiting.clone() {
            Some(text) => {
                self.ticker = Some(Ticker::start(&text, self.link.clone(), receive, self.color))
            }
            None => self.keys = Some(receive),
        }
    }

    /// Asks `question`, which is answered with `y` or `n`, and waits for the answer with no
    /// timeout: Ctrl-C, Ctrl-D, Esc or the end of the input is [`Answer::Stopped`]. Only in a
    /// terminal a person types in.
    pub fn ask(&mut self, question: &str, stdin: &mut dyn Read) -> Answer {
        self.clear();
        self.write(&format!("{question} [y/n] "));
        let answer = match self.process {
            true => self.ask_process(stdin),
            false => ask_stdin(stdin),
        };
        self.write("\n");
        answer
    }

    /// [`Lines::ask`] in the process's own terminal, through the thread that reads the keys.
    fn ask_process(&mut self, stdin: &mut dyn Read) -> Answer {
        if self.keys.is_none() && self.raw.is_none() {
            self.listen(stdin);
        }
        let Some(keys) = self.keys.take() else {
            return Answer::Stopped;
        };
        self.asking.store(true, Ordering::SeqCst);
        let answer = loop {
            match keys.recv() {
                Ok(key) => match answered(key) {
                    Some(answer) => break answer,
                    None => continue,
                },
                Err(_) => break Answer::Stopped,
            }
        };
        self.asking.store(false, Ordering::SeqCst);
        self.keys = Some(keys);
        answer
    }

    /// Shows the link in a test's terminal, above the waiting step.
    fn show_link(&mut self) {
        let Some(link) = self.link.clone() else {
            return;
        };
        let waiting = self.waiting.take();
        self.clear_line(waiting.is_some());
        self.link(&link);
        if let Some(text) = waiting {
            self.write(&format!("{} {text}", FRAMES[0]));
            self.waiting = Some(text);
        }
    }

    /// Draws `lines` in place of the `drawn` lines drawn before, as the menu redraws itself.
    pub fn redraw(&mut self, drawn: usize, lines: &[String]) {
        self.erase(drawn);
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        self.write(&text);
    }

    /// Erases the `drawn` lines above the cursor.
    pub fn erase(&mut self, drawn: usize) {
        if drawn > 0 {
            self.write(&format!("\x1b[{drawn}A\r\x1b[J"));
        }
    }

    /// Writes `text` as a line of its own, in place of the waiting step's spinner.
    fn line(&mut self, text: &str) {
        self.clear();
        self.write(&format!("{text}\n"));
    }

    /// Stops the spinner and clears its line.
    fn clear(&mut self) {
        if let Some(ticker) = self.ticker.take() {
            self.keys = Some(ticker.stop());
        }
        let shown = self.waiting.take().is_some();
        self.clear_line(shown);
    }

    /// Clears the line of the spinner when one is `shown`.
    fn clear_line(&mut self, shown: bool) {
        if shown {
            self.write(CLEAR_LINE);
        }
    }

    fn write(&mut self, text: &str) {
        let out: &mut dyn Write = match &mut self.out {
            Out::Screen(out) => *out,
            Out::Stderr(err) => err.as_mut(),
        };
        let _ = out.write_all(text.as_bytes());
        let _ = out.flush();
    }
}

impl Drop for Lines<'_> {
    fn drop(&mut self) {
        self.clear();
    }
}

/// The answer `key` gives to a question of yes or no; `None` for a key that answers nothing.
fn answered(key: Key) -> Option<Answer> {
    match key {
        Key::Char('y' | 'Y') => Some(Answer::Yes),
        Key::Char('n' | 'N') => Some(Answer::No),
        Key::Interrupt | Key::Esc => Some(Answer::Stopped),
        _ => None,
    }
}

/// Reads `stdin` until a key answers a question of yes or no, or the input ends.
fn ask_stdin(stdin: &mut dyn Read) -> Answer {
    let mut bytes = [0u8; 64];
    loop {
        let n = match stdin.read(&mut bytes) {
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Ok(0) | Err(_) => return Answer::Stopped,
            Ok(n) => n,
        };
        if let Some(answer) = keys(&bytes[..n]).into_iter().find_map(answered) {
            return answer;
        }
    }
}

/// Reads the process's stdin and sends each key; on Ctrl-C, puts the terminal back with
/// `restore` and ends the process, as the signal would have, unless a question waits for its
/// answer (`asking`), which Ctrl-C then answers.
fn read_keys(send: &Sender<Key>, restore: impl Fn(), asking: &AtomicBool) {
    let mut bytes = [0u8; 64];
    loop {
        let n = match std::io::stdin().lock().read(&mut bytes) {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        for key in keys(&bytes[..n]) {
            if key == Key::Interrupt && !asking.load(Ordering::SeqCst) {
                restore();
                let _ = std::io::stdout().write_all(b"\n");
                let _ = std::io::stdout().flush();
                std::process::exit(130);
            }
            if send.send(key).is_err() {
                return;
            }
        }
    }
}

/// The thread that draws the spinner on the process's stdout and shows the link on `c`.
struct Ticker {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Receiver<Key>>,
}

impl Ticker {
    fn start(text: &str, link: Option<String>, keys: Receiver<Key>, color: bool) -> Ticker {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let text = text.to_owned();
        let style = Style {
            color,
            width: crate::terminal::DEFAULT_WIDTH,
            verbose: false,
            now: 0,
        };
        let thread = thread::spawn(move || {
            let mut out = std::io::stdout();
            let mut frame = 0;
            while !stopped.load(Ordering::SeqCst) {
                while let Ok(key) = keys.try_recv() {
                    if let (Key::Char('c'), Some(link)) = (key, &link) {
                        let _ = writeln!(out, "{CLEAR_LINE}  {link}");
                    }
                }
                let spinner = style.dim(&FRAMES[frame % FRAMES.len()].to_string());
                let _ = write!(out, "{CLEAR_LINE}{spinner} {text}");
                let _ = out.flush();
                frame += 1;
                thread::sleep(FRAME);
            }
            keys
        });
        Ticker { stop, thread }
    }

    /// Stops the spinner, and gives back the keys it read from.
    fn stop(self) -> Receiver<Key> {
        self.stop.store(true, Ordering::SeqCst);
        self.thread.join().unwrap_or_else(|_| mpsc::channel().1)
    }
}
