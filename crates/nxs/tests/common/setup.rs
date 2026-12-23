//! A repository `nxs init` set up on a device with nothing set up for sync, for the tests of the
//! sync setup (RFC 0012; NXS-536): a fake manufakt.io whose relay, NoCentralDB's test relay behind
//! a gate, admits the device's account, and a browser whose pairing database syncs through the
//! same gate.

#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use crate::common::{options, scratch, stdout};
use crate::manufaktio::{FakeHost, Known, Manufaktio};
use crate::terminal::{in_terminal, Person};
use nexus_flow_facade::testing::gate::Gate;
use nexus_flow_facade::testing::relay::Relay;
use nxs::{Outcome, Terminal};

/// A repository `nxs init` set up, on a device with nothing set up for sync, and a fake
/// manufakt.io whose relay admits the device's account.
pub struct Fresh {
    pub base: PathBuf,
    pub repo: PathBuf,
    pub fake: Manufaktio,
    pub host: Arc<FakeHost>,
    pub gate: Arc<Gate>,
    _relay: Arc<Relay>,
}

impl Fresh {
    pub fn new(test: &str) -> Fresh {
        let fresh = Fresh::bare(test);
        let init = fresh.nxs(&["init"]);
        assert_eq!(init.code, 0, "{}", stdout(&init));
        fresh
    }

    /// A repository on which no `nxs init` ran, so its checkout has no `nexus-flow.toml`, on a
    /// device with no database yet (RFC 0012, "The space, found or created").
    pub fn bare(test: &str) -> Fresh {
        let base = scratch(test);
        let repo = base.join("repo");
        let relay = Arc::new(Relay::admitting());
        let gate = Arc::new(Gate::start(&relay.url()));
        let fake = Manufaktio::with_gate(Known::Unknown, Arc::clone(&gate), Arc::clone(&relay));
        let host = FakeHost::on(&fake);
        let fresh = Fresh {
            base,
            repo,
            fake,
            host,
            gate,
            _relay: relay,
        };
        fresh.with_browser()
    }

    /// Runs `nxs <args>` with no terminal.
    pub fn nxs(&self, args: &[&str]) -> Outcome {
        let data = self.base.join("data");
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        let host: Arc<dyn nxs::manufaktio::Host> = self.host.clone();
        nxs::run_hosted(host, argv, &self.repo, || Ok(options(&data)))
    }

    /// Runs `nxs <args>` in a terminal, where `person` answers each question, and returns the
    /// outcome with everything `nxs` wrote to the terminal.
    pub fn in_terminal(&self, args: &[&str], person: Person<'_>) -> (Outcome, String) {
        let data = self.base.join("data");
        let host: Arc<dyn nxs::manufaktio::Host> = self.host.clone();
        in_terminal(person, |stdin, out| {
            let argv = std::iter::once("nxs").chain(args.iter().copied());
            let terminal = Terminal::new(true, Some(100), |_| None);
            nxs::run_hosted_in_with_io(
                host,
                terminal,
                argv,
                &self.repo,
                || Ok(options(&data)),
                stdin,
                out,
            )
        })
    }

    pub fn toml(&self) -> String {
        fs::read_to_string(self.repo.join("nexus-flow.toml")).unwrap()
    }

    pub fn device_toml(&self) -> String {
        fs::read_to_string(options(&self.base.join("data")).data.settings()).unwrap_or_default()
    }
}

impl Drop for Fresh {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A person who presses Enter at every question.
pub fn enter(_: &str) -> String {
    String::new()
}

impl Fresh {
    /// Gives the browser a pairing database in `base/browser`, syncing through the gate with a
    /// relay token of its own, so the connect page goes on to leg 2.
    fn with_browser(self) -> Fresh {
        self.gate.accept("browser");
        let url = format!("{}?access_token=browser", self.gate.url());
        *self.host.browser.lock().unwrap() = Some((self.base.join("browser"), url));
        self
    }
}

/// A second machine of the same person, with a data directory and a key store of its own, on the
/// same repository checkout and the same fake manufakt.io, whose browser is the one already paired.
pub struct Second {
    pub data: PathBuf,
    pub host: Arc<FakeHost>,
    pub repo: PathBuf,
}

impl Fresh {
    /// A second machine beside this one, which has run no `nxs init`.
    pub fn second(&self) -> Second {
        let host = FakeHost::on(&self.fake);
        *host.browser.lock().unwrap() = self.host.browser.lock().unwrap().clone();
        Second {
            data: self.base.join("data2"),
            host,
            repo: self.repo.clone(),
        }
    }
}

impl Fresh {
    /// A second machine beside this one, in a checkout `repo` of its own on which no `nxs init`
    /// ran.
    pub fn second_bare(&self, repo: &str) -> Second {
        let mut second = self.second();
        second.repo = self.base.join(repo);
        fs::create_dir_all(&second.repo).unwrap();
        second
    }
}

impl Fresh {
    /// A second machine beside this one, whose own checkout `repo` it ran `nxs init` in before any
    /// sign-in, so its database holds an account of its own with that repository's space.
    pub fn second_with_init(&self, repo: &str) -> Second {
        let mut second = self.second();
        second.repo = self.base.join(repo);
        fs::create_dir_all(&second.repo).unwrap();
        let init = second.nxs(&["init"]);
        assert_eq!(init.code, 0, "{}", stdout(&init));
        second
    }
}

impl Second {
    pub fn toml(&self) -> String {
        fs::read_to_string(self.repo.join("nexus-flow.toml")).unwrap()
    }

    /// Runs `nxs <args>` in a terminal on this machine.
    pub fn in_terminal(&self, args: &[&str], person: Person<'_>) -> (Outcome, String) {
        let host: Arc<dyn nxs::manufaktio::Host> = self.host.clone();
        let data = self.data.clone();
        in_terminal(person, |stdin, out| {
            let argv = std::iter::once("nxs").chain(args.iter().copied());
            let terminal = Terminal::new(true, Some(100), |_| None);
            nxs::run_hosted_in_with_io(
                host,
                terminal,
                argv,
                &self.repo,
                || Ok(options(&data)),
                stdin,
                out,
            )
        })
    }

    /// Runs `nxs <args>` with no terminal on this machine.
    pub fn nxs(&self, args: &[&str]) -> Outcome {
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        let host: Arc<dyn nxs::manufaktio::Host> = self.host.clone();
        let data = self.data.clone();
        nxs::run_hosted(host, argv, &self.repo, || Ok(options(&data)))
    }
}
