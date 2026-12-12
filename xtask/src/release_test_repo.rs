//! A throwaway git repository for the release commands' tests (NXS-360): `verify-tag`, `cut`,
//! `commit-back` and `promotion-check` read commits, tags and the release branch through git, so
//! their tests build each case with git itself.

use std::fs;
use std::path::Path;
use std::process::Command;

/// The ncdb-relay version the lock of a new [`Repo`] pins.
pub const RELAY: &str = "0.5.0-beta.2";

pub struct Repo {
    dir: tempfile::TempDir,
}

/// The body a fragment of `kind` needs to pass the schema.
fn fragment_body(kind: &str) -> &'static str {
    match kind {
        "feature" => "## Problem\nP.\n\n## Use\nU.\n",
        "breaking" => "## Problem\nP.\n\n## Use\nU.\n\n## Migration\nM.\n",
        "fix" => "## Symptom\nS.\n\n## When\nW.\n\n## Cause\nC.\n\n## Fix\nF.\n",
        _ => "",
    }
}

impl Repo {
    /// A repository on `main` whose first commit holds a workspace at `workspace_version`, a
    /// lock with one inheriting member and ncdb-relay at [`RELAY`], `changes/README.md` and an
    /// empty release index.
    pub fn new(workspace_version: &str) -> Self {
        let repo = Repo {
            dir: tempfile::tempdir().unwrap(),
        };
        repo.git(&["init", "-q", "-b", "main"]);
        // The commands under test run git without `-c`, so the identity is the repository's.
        for (key, value) in [
            ("user.name", "t"),
            ("user.email", "t@example.com"),
            ("commit.gpgsign", "false"),
            ("tag.gpgsign", "false"),
        ] {
            repo.git(&["config", key, value]);
        }
        repo.write(
            "Cargo.toml",
            &format!(
                "[workspace]\nmembers = [\"crates/a\"]\n\n[workspace.package]\nversion = \
                 \"{workspace_version}\"\n"
            ),
        );
        repo.write(
            "crates/a/Cargo.toml",
            "[package]\nname = \"a\"\nversion.workspace = true\n",
        );
        repo.write(
            "Cargo.lock",
            &format!(
                "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"{workspace_version}\"\n\n\
                 [[package]]\nname = \"ncdb-relay\"\nversion = \"{RELAY}\"\nsource = \
                 \"registry+https://github.com/rust-lang/crates.io-index\"\n"
            ),
        );
        repo.write("changes/README.md", "# not a fragment\n");
        repo.write("release-notes/index.json", "{\n  \"releases\": []\n}\n");
        repo.commit("start");
        repo
    }

    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    /// Run git in the repository; panics with git's message when it fails.
    pub fn git(&self, args: &[&str]) -> String {
        let out = self.try_git(args);
        assert!(out.0, "git {args:?}: {}", out.1);
        out.1
    }

    /// Run git; `(success, stdout or stderr)`.
    pub fn try_git(&self, args: &[&str]) -> (bool, String) {
        let out = Command::new("git")
            .current_dir(self.root())
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        if out.status.success() {
            (true, String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            (false, String::from_utf8_lossy(&out.stderr).into_owned())
        }
    }

    pub fn write(&self, path: &str, text: &str) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root().join(path)).unwrap()
    }

    pub fn exists(&self, path: &str) -> bool {
        self.root().join(path).exists()
    }

    /// Pin ncdb-relay at `version` in the working tree's `Cargo.lock`.
    pub fn pin_relay(&self, version: &str) {
        let lock = self.read("Cargo.lock");
        let at = lock.find("name = \"ncdb-relay\"\nversion = \"").unwrap() + 31;
        let end = at + lock[at..].find('"').unwrap();
        self.write(
            "Cargo.lock",
            &format!("{}{version}{}", &lock[..at], &lock[end..]),
        );
    }

    pub fn remove(&self, path: &str) {
        fs::remove_file(self.root().join(path)).unwrap();
    }

    /// Write `changes/<slug>.md` of `kind` for `ticket`.
    pub fn fragment(&self, slug: &str, kind: &str, ticket: &str) {
        let introduced = if kind == "fix" {
            "introduced: cycle\n"
        } else {
            ""
        };
        self.write(
            &format!("changes/{slug}.md"),
            &format!(
                "---\ntype: {kind}\ntickets: [{ticket}]\n{introduced}---\nA summary of {slug}.\n\n{}",
                fragment_body(kind)
            ),
        );
    }

    /// Stage everything and commit; returns the new commit.
    pub fn commit(&self, message: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
        self.head()
    }

    pub fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"]).trim().to_owned()
    }

    pub fn tag(&self, tag: &str) {
        self.git(&["tag", tag]);
    }

    /// A bare repository added as the remote `origin`; keep it alive as long as the repo.
    pub fn origin(&self) -> tempfile::TempDir {
        let bare = tempfile::tempdir().unwrap();
        let out = Command::new("git")
            .args(["init", "-q", "--bare"])
            .arg(bare.path())
            .output()
            .unwrap();
        assert!(out.status.success());
        self.git(&["remote", "add", "origin", bare.path().to_str().unwrap()]);
        bare
    }

    /// The commit `branch` points at on `origin`, or `None`.
    pub fn on_origin(&self, branch: &str) -> Option<String> {
        let out = self.git(&[
            "ls-remote",
            "--heads",
            "origin",
            &format!("refs/heads/{branch}"),
        ]);
        out.split('\t')
            .next()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }

    /// Point `refs/remotes/origin/<branch>` at `commit`, as a fetch would.
    pub fn remote_branch(&self, branch: &str, commit: &str) {
        self.git(&[
            "update-ref",
            &format!("refs/remotes/origin/{branch}"),
            commit,
        ]);
    }
}
