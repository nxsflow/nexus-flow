//! What lies around a v1 workspace that can hold work stored nowhere else (RFC 0008, "What the
//! move reports", "The installed base"):
//!
//! - `parked_work`: every row of v1's `parked_work` that was never resumed (RFC 0006);
//! - `second_working_copy`: `<repository root>-v2/`, when it exists and `git status` finds it not
//!   clean;
//! - `other_replicas`: every site of the log other than the replica's own, with the prefix of the
//!   items it created and the wall clock of its last op;
//! - `v1_workspace_elsewhere`: every workspace v1's registry, `~/.nexusflow/workspaces.toml`,
//!   lists, and v1's default MCP workspace, that holds a database and no marker, other than this
//!   one;
//! - `v1_binary`: every `nxf`, `nxm`, `nxc` and `nxs` on `PATH` other than the running binary,
//!   with the version its `--version` prints;
//! - `v1_service`: whether v1's registry, which its sync service sweeps, lists this workspace.
//!
//! Each probe reads only: it writes nothing, and a file it cannot read counts as absent.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::Report;
use crate::v1_reader::{self, V1Op, V1Workspace, DB_FILE};

/// v1's service home in the user's home (`ServiceHome` in v1's service crate).
const SERVICE_HOME: &str = ".nexusflow";
/// v1's registry of workspaces in its service home.
const REGISTRY: &str = "workspaces.toml";
/// The folder of v1's default MCP workspace in the platform's data directory.
const MCP_HOME: &str = "com.nxsflow.nxs";
/// A v1 workspace's folder.
const WORKSPACE: &str = ".nxs";
/// The marker of a moved workspace.
const MARKER: &str = "migrated.toml";
/// The names v1 installs its binaries under.
const BINARIES: [&str; 4] = ["nxc", "nxf", "nxm", "nxs"];

/// Where the probes look outside the workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Surroundings {
    /// The user's home, which holds v1's service home `.nexusflow/`.
    pub home: Option<PathBuf>,
    /// The platform's data directory, which holds v1's default MCP workspace.
    pub data_home: Option<PathBuf>,
    /// `PATH`.
    pub path: Option<OsString>,
    /// The running binary, which is never a v1 binary.
    pub exe: Option<PathBuf>,
}

impl Surroundings {
    /// The surroundings of this process: its home, its platform's data directory, its `PATH`
    /// and its binary.
    pub fn from_env() -> Surroundings {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let home = if cfg!(windows) {
            var("USERPROFILE")
        } else {
            var("HOME")
        };
        let data_home = if cfg!(windows) {
            var("APPDATA")
        } else if cfg!(target_os = "macos") {
            home.as_ref().map(|h| h.join("Library/Application Support"))
        } else {
            var("XDG_DATA_HOME").or_else(|| home.as_ref().map(|h| h.join(".local/share")))
        };
        Surroundings {
            home,
            data_home,
            path: std::env::var_os("PATH"),
            exe: std::env::current_exe().ok(),
        }
    }
}

/// The reports about what lies around the workspace of the repository at `root`.
///
/// Without a workspace, for a run that moves decision files only, it reports what lies around the
/// repository alone: a second working copy, the v1 workspaces elsewhere and the v1 binaries.
pub fn probe(
    root: &Path,
    workspace: Option<&V1Workspace>,
    ops: &[V1Op],
    around: &Surroundings,
) -> Result<Vec<Report>, v1_reader::Error> {
    let mut reports = Vec::new();
    if let Some(workspace) = workspace {
        reports.extend(
            workspace
                .parked_work()?
                .into_iter()
                .map(|(branch, commit)| Report::ParkedWork { branch, commit }),
        );
        reports.extend(other_replicas(workspace.replica().site_id, ops));
    }
    reports.extend(second_working_copy(root));
    let registered = registry(around);
    let own = workspace.map(|w| canonical(w.dir()));
    reports.extend(elsewhere(&registered, around, own.as_deref()));
    reports.extend(binaries(around));
    if let Some(own) = &own {
        reports.push(Report::V1Service {
            registered: registered
                .iter()
                .any(|root| canonical(&root.join(WORKSPACE)) == *own),
        });
    }
    Ok(reports)
}

/// `<root>-v2/`, when it exists and is not clean.
fn second_working_copy(root: &Path) -> Option<Report> {
    let name = root.file_name()?.to_str()?;
    let copy = root.with_file_name(format!("{name}-v2"));
    if !copy.is_dir() {
        return None;
    }
    let clean = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&copy)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|out| out.status.success() && out.stdout.is_empty());
    (!clean).then(|| Report::SecondWorkingCopy {
        path: format!("../{name}-v2"),
        clean,
    })
}

/// Every site of `ops` other than `own`, by site.
fn other_replicas(own: i64, ops: &[V1Op]) -> Vec<Report> {
    #[derive(Default)]
    struct Site {
        prefix: Option<String>,
        last: String,
    }
    let mut sites: BTreeMap<i64, Site> = BTreeMap::new();
    for op in ops.iter().filter(|op| op.site != own) {
        let site = sites.entry(op.site).or_default();
        if site.prefix.is_none() && op.target_kind == "item" {
            site.prefix = op.target_id.split_once('.').map(|(p, _)| p.to_owned());
        }
        if let Some(at) = &op.wall_clock {
            if *at > site.last {
                site.last.clone_from(at);
            }
        }
    }
    sites
        .into_iter()
        .map(|(site, s)| Report::OtherReplicas {
            site,
            prefix: s.prefix.unwrap_or_default(),
            last_op_at: s.last,
        })
        .collect()
}

#[derive(Deserialize, Default)]
struct RegistryFile {
    #[serde(default)]
    workspace: Vec<RegistryEntry>,
}

#[derive(Deserialize)]
struct RegistryEntry {
    path: PathBuf,
}

/// The workspace roots v1's registry lists; none when it cannot be read.
fn registry(around: &Surroundings) -> Vec<PathBuf> {
    let Some(home) = &around.home else {
        return Vec::new();
    };
    std::fs::read_to_string(home.join(SERVICE_HOME).join(REGISTRY))
        .ok()
        .and_then(|text| toml::from_str::<RegistryFile>(&text).ok())
        .map(|file| file.workspace.into_iter().map(|e| e.path).collect())
        .unwrap_or_default()
}

/// The registered and default workspaces that hold a database and no marker, other than `own`.
fn elsewhere(registered: &[PathBuf], around: &Surroundings, own: Option<&Path>) -> Vec<Report> {
    let default = around.data_home.as_ref().map(|d| d.join(MCP_HOME));
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for root in registered.iter().chain(default.as_ref()) {
        let dir = root.join(WORKSPACE);
        let real = canonical(&dir);
        if Some(real.as_path()) == own || !seen.insert(real) {
            continue;
        }
        if dir.join(DB_FILE).is_file() && !dir.join(MARKER).exists() {
            out.push(Report::V1WorkspaceElsewhere {
                path: dir.display().to_string(),
            });
        }
    }
    out
}

/// Every v1 binary on `PATH`, with its version.
fn binaries(around: &Surroundings) -> Vec<Report> {
    let Some(path) = &around.path else {
        return Vec::new();
    };
    let exe = around.exe.as_deref().map(canonical);
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for dir in std::env::split_paths(path) {
        for name in BINARIES {
            let file = dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
            if !file.is_file() {
                continue;
            }
            let real = canonical(&file);
            if Some(&real) == exe.as_ref() || !seen.insert(file.clone()) {
                continue;
            }
            out.push(Report::V1Binary {
                version: version(&file),
                path: file.display().to_string(),
            });
        }
    }
    out
}

/// How long a binary's `--version` may take before it is stopped.
const VERSION_TIMEOUT: Duration = Duration::from_secs(2);
/// How much of a binary's `--version` output is read.
const VERSION_CAP: u64 = 4096;

/// The version `file --version` prints: its first line's last word. `None` when the binary fails,
/// prints nothing, or does not finish within [`VERSION_TIMEOUT`], after which it is killed; only
/// the first [`VERSION_CAP`] bytes of its output are read.
fn version(file: &Path) -> Option<String> {
    let mut child = Command::new(file)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let (send, read) = std::sync::mpsc::channel();
    // The reader is never joined: a process the binary started can hold its output open after the
    // binary is killed, and the move does not wait for it.
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.take(VERSION_CAP).read_to_end(&mut out);
        let _ = send.send(out);
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if started.elapsed() < VERSION_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(Some(_)) => return None,
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let left = VERSION_TIMEOUT.saturating_sub(started.elapsed());
    let out = read.recv_timeout(left).ok()?;
    String::from_utf8_lossy(&out)
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().last())
        .map(str::to_owned)
}

/// `path` with every link followed, or as given when it does not exist.
fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}
