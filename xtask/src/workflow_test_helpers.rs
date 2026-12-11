//! What the workflow tests share (NXS-429): they read a workflow from the file GitHub runs and
//! look up its jobs, steps and the shell each step runs. `alpha_workflow_tests` and
//! `release_workflow_tests` both use it.

use std::path::Path;

use serde_yaml::Value;

/// A dry run's jobs and steps: the condition a step that must never run in one carries, and the one
/// a dry run's own steps carry.
pub const NOT_DRY: &str = "needs.meta.outputs.dry_run != 'true'";
pub const DRY: &str = "needs.meta.outputs.dry_run == 'true'";

/// The release secret key and its password, which no dry run reads.
pub const RELEASE_SECRETS: &[&str] = &[
    "secrets.NXF_MINISIGN_PRIVATE_KEY",
    "secrets.NXF_MINISIGN_KEY_PASSWORD",
];

/// A file of the repository, by its path from the root.
pub fn read(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"))
}

/// `.github/workflows/<file>`, parsed.
pub fn workflow(file: &str) -> Value {
    serde_yaml::from_str(&read(&format!(".github/workflows/{file}"))).unwrap()
}

pub fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

pub fn steps(job: &Value) -> Vec<Value> {
    job["steps"].as_sequence().cloned().unwrap_or_default()
}

/// The `env` of a job or a step, as YAML text.
pub fn env_text(v: &Value) -> String {
    serde_yaml::to_string(&v["env"]).unwrap_or_default()
}

/// The index and step of the first step of `job` whose `run` contains `needle`.
pub fn step_running(job: &Value, needle: &str) -> Option<(usize, Value)> {
    steps(job)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["run"]).contains(needle))
}

/// The index and step of the first step of `job` that uses `action` (any version).
pub fn step_using(job: &Value, action: &str) -> Option<(usize, Value)> {
    steps(job)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["uses"]).starts_with(action))
}

/// Every step's `run` block of `wf` that `bash -n` refuses, named by job, index and step name.
pub fn run_blocks_bash_refuses(wf: &Value) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let mut broken = Vec::new();
    for (id, job) in wf["jobs"].as_mapping().unwrap() {
        for (i, s) in steps(job).into_iter().enumerate() {
            let run = text(&s["run"]);
            if run.is_empty() {
                continue;
            }
            let file = dir.path().join(format!("{}-{i}.sh", text(id)));
            std::fs::write(&file, &run).unwrap();
            let out = std::process::Command::new("bash")
                .arg("-n")
                .arg(&file)
                .output()
                .unwrap();
            if !out.status.success() {
                broken.push(format!(
                    "{} step {i} ({}): {}",
                    text(id),
                    text(&s["name"]),
                    String::from_utf8_lossy(&out.stderr)
                ));
            }
        }
    }
    broken
}
