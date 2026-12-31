//! The guide's golden test (NXS-466): every console block of v2's guide tree,
//! `content/guides/nxs/<locale>/<page>.md`, is run against `nxs`, and the output it shows must be
//! the output `nxs` prints. A page that drifts from the binary is a red test, not a stale website.
//!
//! How a page is run, so that a later page knows what it may show:
//!
//! - Each page runs on its own, in order, in a fresh world: an empty `$HOME`, and the folder
//!   `~/project` as the working directory. Every page starts there, so a page begins with the
//!   commands that make what it needs (`git init`, `nxs init`).
//! - A console block is a fence opened with ```` ```console ````. In it, a line that starts with
//!   `$ ` is a command, and the lines after it, up to the next command, are its output: stdout,
//!   then stderr. Every command must exit 0.
//! - `nxs` runs in this process through `nxs::run_hosted`, as the binary's `main` does, with its
//!   data directory where Linux keeps it (`~/.local/share/nexus-flow`). Two things differ from a
//!   developer's device: the device's keys are in a file outside `$HOME`, since a test machine has
//!   no key store, and manufakt.io is the fake in `common/manufaktio.rs`, so `nxs sign-in` signs in
//!   without a browser or the network.
//! - A space's first member gets a free tag at random, and a ticket's or a goal's key starts with
//!   it. So that a page can name what it created, the test gives the device's member the tag `ka`
//!   (with `nxs member retag`, which the page does not show) after every `nxs init` and `nxs space
//!   create-coordination`: the first ticket a page creates is `ka.1`, and so is its first goal.
//! - `git`, `ls` and `cat` run as processes with an empty environment but `PATH`: no `$HOME` and
//!   no global or system git config, so nothing outside the page's world can change what they
//!   print (`~` in an argument is expanded by this test, not by a shell). No other program may be
//!   shown.
//!   `cd <dir>` changes the working directory for the rest of the page.
//! - The output is compared line by line, with trailing spaces dropped and the scratch `$HOME`
//!   written as `~`. In the shown output, `[..]` stands for any text within one line (an id, a
//!   time), and a line `...` for any number of lines. `[$name]` matches as `[..]` does and binds
//!   the text to `name`; once bound, it matches only that text, and `$name` in a later command
//!   of the page stands for it (the coordination space's id, a request's key).
//! - A fence whose info string holds `file=<name>`, such as ```` ```json file=note.json ````, is
//!   not run: its lines are written to `<name>` in the working directory, at that point of the
//!   page, so a later command can read the file (`nxs status write note.json`), with each
//!   `$name` replaced as in a command. Both locales must write the same files.
//! - A command outside a console block is never run, so a fence of another language (`sh`, the
//!   install line) must not hold a line that starts with `$ ` or `nxs `.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use manufaktio::{FakeHost, Known, Manufaktio};
use nexus_flow_facade::{DataDir, DeviceKeys, Options, Platform};

const LOCALES: [&str; 2] = ["en", "de"];

/// The ticket tag the device holds on every page, so that the keys a page shows are `ka.1`,
/// `ka.2` and on.
const TAG: &str = "ka";

/// Whether `nxs <args>` creates a space, in which the device's member gets a tag of its own.
fn makes_a_space(args: &[String]) -> bool {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    matches!(
        words.as_slice(),
        ["init", ..] | ["space", "create-coordination", ..]
    )
}

/// The guide tree, from the crate's folder.
fn guide_tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/guides/nxs")
}

/// One command of a console block, with the output the page shows for it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Step {
    line: usize,
    command: String,
    /// For a fence opened with `file=<name>`: the file the step writes, with `output` as its
    /// lines, instead of running a command.
    file: Option<String>,
    output: Vec<String>,
}

/// The steps of every console block of `page`, in order; an error names a command found outside
/// a console block.
fn steps(page: &str) -> Result<Vec<Step>, String> {
    let mut steps: Vec<Step> = Vec::new();
    let mut fence: Option<String> = None;
    for (i, line) in page.lines().enumerate() {
        let trimmed = line.trim_start();
        if let Some(info) = trimmed.strip_prefix("```") {
            fence = match fence {
                None => {
                    let file = info
                        .split_whitespace()
                        .find_map(|w| w.strip_prefix("file="));
                    if let Some(name) = file {
                        steps.push(Step {
                            line: i + 1,
                            command: String::new(),
                            file: Some(name.to_owned()),
                            output: Vec::new(),
                        });
                        Some("file".to_owned())
                    } else {
                        Some(info.trim().to_owned())
                    }
                }
                Some(_) => None,
            };
            continue;
        }
        match fence.as_deref() {
            Some("file") => {
                if let Some(step) = steps.last_mut() {
                    step.output.push(line.trim_end().to_owned());
                }
            }
            Some("console") => {
                if let Some(command) = line.strip_prefix("$ ") {
                    steps.push(Step {
                        line: i + 1,
                        command: command.trim().to_owned(),
                        file: None,
                        output: Vec::new(),
                    });
                } else if let Some(step) = steps.last_mut() {
                    step.output.push(line.trim_end().to_owned());
                } else {
                    return Err(format!("line {}: output before any command", i + 1));
                }
            }
            Some(_) if trimmed.starts_with("$ ") || trimmed.starts_with("nxs ") => {
                return Err(format!(
                    "line {}: a command outside a console block is never run: {line}",
                    i + 1
                ));
            }
            _ => {}
        }
    }
    if fence.is_some() {
        return Err("a fence is not closed".to_owned());
    }
    Ok(steps)
}

/// The words of a command line, with `'…'` and `"…"` quoting.
fn words(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for c in command.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                started = true;
            }
            None if c.is_whitespace() => {
                if started || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                started = false;
            }
            None => word.push(c),
        }
    }
    if started || !word.is_empty() {
        words.push(word);
    }
    words
}

/// The texts the named wildcards of a page bound so far, by name.
type Vars = BTreeMap<String, String>;

/// `shown` cut at its wildcards: the literal texts, and between each two the wildcard's name,
/// `None` for `[..]`. A name `vars` already holds is its text, so it is part of a literal.
fn pieces(shown: &str, vars: &Vars) -> (Vec<String>, Vec<Option<String>>) {
    let mut literals = vec![String::new()];
    let mut names = Vec::new();
    let mut rest = shown;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("[..]") {
            names.push(None);
            literals.push(String::new());
            rest = after;
            continue;
        }
        if let Some(after) = rest.strip_prefix("[$") {
            let len = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            if len > 0 && after[len..].starts_with(']') {
                let name = &after[..len];
                match vars.get(name) {
                    Some(text) => literals.last_mut().unwrap().push_str(text),
                    None => {
                        names.push(Some(name.to_owned()));
                        literals.push(String::new());
                    }
                }
                rest = &after[len + 1..];
                continue;
            }
        }
        let c = rest.chars().next().unwrap();
        literals.last_mut().unwrap().push(c);
        rest = &rest[c.len_utf8()..];
    }
    (literals, names)
}

/// What `actual` binds if it is what `shown` shows, else `None`: `[..]` matches any text within
/// a line, and `[$name]` too, binding it to `name`, or only the text `name` holds once bound.
fn line_captures(shown: &str, actual: &str, vars: &Vars) -> Option<Vars> {
    let (literals, names) = pieces(shown, vars);
    let mut bound = vars.clone();
    let mut rest = actual.strip_prefix(literals[0].as_str())?;
    for (i, name) in names.iter().enumerate() {
        let next = literals[i + 1].as_str();
        let at = if i == names.len() - 1 {
            rest.strip_suffix(next)?.len()
        } else {
            rest.find(next)?
        };
        if let Some(name) = name {
            bound.insert(name.clone(), rest[..at].to_owned());
        }
        rest = &rest[at + next.len()..];
    }
    rest.is_empty().then_some(bound)
}

/// What the lines `actual` bind if they are what `shown` shows: a line `...` matches any number
/// of lines.
fn captures(shown: &[String], actual: &[String], vars: &Vars) -> Option<Vars> {
    match shown.split_first() {
        None => actual.is_empty().then(|| vars.clone()),
        Some((first, rest)) if first == "..." => {
            (0..=actual.len()).find_map(|skip| captures(rest, &actual[skip..], vars))
        }
        Some((first, rest)) => {
            let (a, more) = actual.split_first()?;
            let bound = line_captures(first, a, vars)?;
            captures(rest, more, &bound)
        }
    }
}

/// Whether `actual` is what `shown` shows.
fn line_matches(shown: &str, actual: &str) -> bool {
    line_captures(shown, actual, &Vars::new()).is_some()
}

/// Whether the lines `actual` are what `shown` shows.
fn lines_match(shown: &[String], actual: &[String]) -> bool {
    captures(shown, actual, &Vars::new()).is_some()
}

/// `command` with each `$name` replaced by the text the page bound to `name`.
fn expand(command: &str, vars: &Vars) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = command;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let name = &after[..len];
        let text = vars
            .get(name)
            .ok_or_else(|| format!("${name} is not bound by an earlier output"))?;
        out.push_str(text);
        rest = &after[len..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The fresh world one page runs in.
struct World {
    base: PathBuf,
    home: PathBuf,
    cwd: PathBuf,
    host: Arc<FakeHost>,
    _manufaktio: Manufaktio,
}

impl World {
    fn new(name: &str) -> World {
        let base = common::scratch(name);
        let home = base.join("home");
        let cwd = home.join("project");
        fs::create_dir_all(&cwd).unwrap();
        fs::create_dir_all(base.join("keys")).unwrap();
        let manufaktio = Manufaktio::start(Known::Unknown);
        let host = FakeHost::on(&manufaktio);
        World {
            base,
            home,
            cwd,
            host,
            _manufaktio: manufaktio,
        }
    }

    /// Nxs's options as Linux finds them from `$HOME`, with the keys in a file outside it.
    fn options(&self) -> Options {
        let home = self.home.clone();
        let data = DataDir::resolve(Platform::Linux, move |name| {
            (name == "HOME").then(|| home.clone().into_os_string())
        })
        .unwrap();
        let keys = DeviceKeys::File(self.base.join("keys").join("device.keys"));
        Options { data, keys }
    }

    /// Writes the file of a file step into the working directory, one line per output line, with
    /// each `$name` replaced by the text the page bound to it.
    fn write(&self, step: &Step, vars: &Vars) -> Result<(), String> {
        let name = step.file.as_deref().ok_or("not a file step")?;
        let mut text = expand(&step.output.join("\n"), vars)?;
        text.push('\n');
        fs::write(self.cwd.join(name), text).map_err(|e| format!("{name}: {e}"))
    }

    /// Gives the device's member the tag [`TAG`] in every space it is a member of, through `nxs
    /// member list` and `nxs member retag`, as a developer could; the page shows neither.
    fn tag_the_device(&self) -> Result<(), String> {
        let nxs = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            let host: Arc<dyn nxs::manufaktio::Host> = self.host.clone();
            let options = self.options();
            let out = nxs::run_hosted(host, &args, &self.cwd, || Ok(options));
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            match out.code {
                0 => Ok(text),
                code => Err(format!(
                    "{}: exit {code}\n{text}{}",
                    args.join(" "),
                    String::from_utf8_lossy(&out.stderr)
                )),
            }
        };
        let list = nxs(&["nxs", "member", "list", "--json"])?;
        let members: serde_json::Value = serde_json::from_str(&list).map_err(|e| e.to_string())?;
        let device = members
            .as_array()
            .and_then(|m| m.iter().find(|m| m["kind"] == "device"))
            .ok_or_else(|| format!("no device among the members: {list}"))?;
        if device["tag"] != TAG {
            let id = device["member"].as_str().ok_or("a member without an id")?;
            nxs(&["nxs", "member", "retag", id, TAG])?;
        }
        Ok(())
    }

    /// Runs one command line; returns its exit code and its output lines.
    fn run(&mut self, command: &str) -> Result<(i32, Vec<String>), String> {
        let home = self.home.to_string_lossy().into_owned();
        let args: Vec<String> = words(command)
            .into_iter()
            .map(|w| match w.strip_prefix('~') {
                Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
                _ => w,
            })
            .collect();
        let (program, rest) = args.split_first().ok_or("an empty command")?;
        let (code, stdout, stderr) = match program.as_str() {
            "nxs" => {
                let host: Arc<dyn nxs::manufaktio::Host> = self.host.clone();
                let options = self.options();
                let out = nxs::run_hosted(host, &args, &self.cwd, || Ok(options));
                if out.code == 0 && makes_a_space(rest) {
                    self.tag_the_device()?;
                }
                (out.code, out.stdout, out.stderr)
            }
            "cd" => {
                let dir = self.cwd.join(rest.first().ok_or("cd needs a folder")?);
                self.cwd = dir.canonicalize().map_err(|e| format!("cd: {e}"))?;
                (0, Vec::new(), Vec::new())
            }
            "git" | "ls" | "cat" => {
                let out = Command::new(program)
                    .args(rest)
                    .current_dir(&self.cwd)
                    .env_clear()
                    .env("PATH", std::env::var_os("PATH").unwrap_or_default())
                    .env("LC_ALL", "C")
                    .env("GIT_CONFIG_NOSYSTEM", "1")
                    .env("GIT_CONFIG_GLOBAL", "/dev/null")
                    .env("GIT_AUTHOR_NAME", "Dev")
                    .env("GIT_AUTHOR_EMAIL", "dev@example.com")
                    .env("GIT_COMMITTER_NAME", "Dev")
                    .env("GIT_COMMITTER_EMAIL", "dev@example.com")
                    .output()
                    .map_err(|e| format!("{program}: {e}"))?;
                (out.status.code().unwrap_or(-1), out.stdout, out.stderr)
            }
            other => {
                return Err(format!(
                    "the guide may run nxs, git, ls, cat and cd, not {other}"
                ))
            }
        };
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(&stderr)
        )
        .replace(&home, "~");
        let lines = text.lines().map(|l| l.trim_end().to_owned()).collect();
        Ok((code, lines))
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Every page of the guide tree in `locale`, by name.
fn pages(locale: &str) -> Vec<(String, String)> {
    let dir = guide_tree().join(locale);
    let mut pages: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .map(|p| {
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            (name, fs::read_to_string(&p).unwrap())
        })
        .collect();
    pages.sort();
    pages
}

/// Runs every console block of one page; returns what failed.
fn check_page(locale: &str, name: &str, text: &str) -> Vec<String> {
    let place = format!("content/guides/nxs/{locale}/{name}.md");
    let steps = match steps(text) {
        Ok(steps) => steps,
        Err(e) => return vec![format!("{place}: {e}")],
    };
    let mut world = World::new(&format!("guide-{locale}-{name}"));
    let mut problems = Vec::new();
    let mut vars = Vars::new();
    for step in &steps {
        if step.file.is_some() {
            if let Err(e) = world.write(step, &vars) {
                problems.push(format!("{place}:{}: {e}", step.line));
                break;
            }
            continue;
        }
        let where_ = format!("{place}:{} `{}`", step.line, step.command);
        let command = match expand(&step.command, &vars) {
            Ok(command) => command,
            Err(e) => {
                problems.push(format!("{where_}: {e}"));
                break;
            }
        };
        match world.run(&command) {
            Err(e) => {
                problems.push(format!("{where_}: {e}"));
                break;
            }
            Ok((code, actual)) => {
                if code != 0 {
                    problems.push(format!("{where_}: exit {code}\n{}", actual.join("\n")));
                    break;
                }
                if let Some(bound) = captures(&step.output, &actual, &vars) {
                    vars = bound;
                } else {
                    problems.push(format!(
                        "{where_}: the page shows\n{}\n--- nxs printed\n{}",
                        step.output.join("\n"),
                        actual.join("\n")
                    ));
                }
            }
        }
    }
    problems
}

#[test]
fn every_console_block_of_the_guide_is_what_nxs_prints() {
    let mut problems = Vec::new();
    let mut count = 0;
    for locale in LOCALES {
        for (name, text) in pages(locale) {
            count += 1;
            problems.extend(check_page(locale, &name, &text));
        }
    }
    assert!(count > 0, "the guide tree has no page");
    assert!(problems.is_empty(), "\n{}", problems.join("\n\n"));
}

#[test]
fn every_locale_shows_the_same_console_blocks() {
    let en = pages("en");
    for locale in &LOCALES[1..] {
        let other = pages(locale);
        let names = |p: &[(String, String)]| p.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
        assert_eq!(names(&other), names(&en), "{locale} has the pages en has");
        for ((name, a), (_, b)) in en.iter().zip(&other) {
            let strip = |s: Vec<Step>| {
                s.into_iter()
                    .map(|s| (s.command, s.file, s.output))
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                strip(steps(b).unwrap()),
                strip(steps(a).unwrap()),
                "{locale}/{name}.md shows the console blocks of en/{name}.md"
            );
        }
    }
}

#[test]
fn a_console_block_parses_into_its_commands_and_their_output() {
    let page = "# T\n\n```console\n$ nxs init --md\nline one\n\n$ ls\nb\n```\n";
    let parsed = steps(page).unwrap();
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].command, "nxs init --md");
    assert_eq!(parsed[0].output, vec!["line one".to_owned(), String::new()]);
    assert_eq!(parsed[1].output, vec!["b".to_owned()]);
}

#[test]
fn a_fence_with_a_file_name_becomes_a_step_that_writes_the_file() {
    let page =
        "```json file=note.json\n{\n  \"a\": 1\n}\n```\n\n```console\n$ cat note.json\n{\n```\n";
    let parsed = steps(page).unwrap();
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].file.as_deref(), Some("note.json"));
    assert_eq!(parsed[0].output, vec!["{", "  \"a\": 1", "}"]);
    assert_eq!(parsed[1].file, None);
    assert_eq!(parsed[1].command, "cat note.json");
}

#[test]
fn a_file_step_writes_its_lines_into_the_working_directory() {
    let world = World::new("guide-file-step");
    let step = Step {
        line: 1,
        command: String::new(),
        file: Some("note.json".to_owned()),
        output: vec!["{".to_owned(), "}".to_owned()],
    };
    world.write(&step, &Vars::new()).unwrap();
    assert_eq!(
        fs::read_to_string(world.cwd.join("note.json")).unwrap(),
        "{\n}\n"
    );
}

#[test]
fn a_file_step_uses_the_text_a_name_bound() {
    let world = World::new("guide-file-step-vars");
    let step = Step {
        line: 1,
        command: String::new(),
        file: Some("note.json".to_owned()),
        output: vec![r#"{ "label": "$question" }"#.to_owned()],
    };
    let mut vars = Vars::new();
    vars.insert("question".to_owned(), "ka.1".to_owned());
    world.write(&step, &vars).unwrap();
    assert_eq!(
        fs::read_to_string(world.cwd.join("note.json")).unwrap(),
        "{ \"label\": \"ka.1\" }\n"
    );
}

#[test]
fn a_command_in_a_fence_of_another_language_is_refused() {
    let page = "```sh\nnxs init\n```\n";
    assert!(steps(page).unwrap_err().contains("outside a console block"));
}

#[test]
fn the_wildcards_match_within_a_line_and_across_lines() {
    assert!(line_matches("space: [..]", "space: 0123abcd"));
    assert!(line_matches("a [..] b [..] c", "a x b y c"));
    assert!(!line_matches("space: [..]!", "space: 0123"));
    assert!(!line_matches("exact", "exact plus"));
    let lines = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(lines_match(
        &lines(&["a", "...", "z"]),
        &lines(&["a", "b", "c", "z"])
    ));
    assert!(lines_match(&lines(&["a", "...", "z"]), &lines(&["a", "z"])));
    assert!(!lines_match(&lines(&["a", "z"]), &lines(&["a", "b", "z"])));
}

#[test]
fn words_follow_quotes() {
    assert_eq!(
        words(r#"git commit -m "first commit" -q"#),
        vec!["git", "commit", "-m", "first commit", "-q"]
    );
    assert_eq!(words("nxs  init"), vec!["nxs", "init"]);
}

#[test]
fn a_named_wildcard_binds_the_text_it_matches() {
    let lines = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let none = Vars::new();
    let bound = captures(
        &lines(&["- created `[$space]` for [..]", "...", "key [$key]."]),
        &lines(&["- created `0123` for app", "x", "key ka.1."]),
        &none,
    )
    .unwrap();
    assert_eq!(bound["space"], "0123");
    assert_eq!(bound["key"], "ka.1");
    // Once bound, a name matches only its own text.
    assert!(captures(&lines(&["`[$space]`"]), &lines(&["`0123`"]), &bound).is_some());
    assert!(captures(&lines(&["`[$space]`"]), &lines(&["`9999`"]), &bound).is_none());
}

#[test]
fn a_command_uses_the_text_a_name_bound() {
    let mut vars = Vars::new();
    vars.insert("space".to_owned(), "0123".to_owned());
    assert_eq!(
        expand("nxs space join-coordination $space --md", &vars).unwrap(),
        "nxs space join-coordination 0123 --md"
    );
    assert!(expand("nxs request show $key", &vars)
        .unwrap_err()
        .contains("$key"));
}

#[test]
fn the_device_mints_keys_with_the_tag_ka_in_both_spaces() {
    let page = "# T\n\n```console\n$ git init -q\n$ nxs init --md\n...\n\
                $ nxs ticket create --type chore --title T --description D -q\nka.1\n\
                $ nxs space create-coordination --name shop --md\n...\n\
                $ nxs ticket create --type chore --title U --description E -q\nka.2\n\
                $ nxs goal add --coordination --consumer shop --title G --md\n# ka.1 [..]\n...\n```\n";
    let problems = check_page("en", "tags", page);
    assert!(problems.is_empty(), "\n{}", problems.join("\n\n"));
}
