//! `Engine::release_notes` (NXS-415): the notes of a version from the files `release-notes/X.Y.Z.md`
//! embedded at build, one file from a version's first beta to its stable (NXS-359).

use nexus_flow_facade::release_notes::{Notes, ReleaseNotes, ReleaseNotesError, Ring, INSTALLED};
use nexus_flow_facade::Engine;

fn notes() -> Notes {
    Notes::from_files([
        ("0.700.0", "## New in this version\n\n- One.\n"),
        ("0.701.0", "## New in this version\n\n- Two.\n"),
    ])
}

#[test]
fn a_stable_gets_its_versions_file_on_the_stable_ring() {
    assert_eq!(
        Engine::release_notes_in(&notes(), Some("0.700.0")),
        Ok(ReleaseNotes {
            version: "0.700.0".into(),
            ring: Ring::Stable,
            markdown: "## New in this version\n\n- One.\n".into(),
        })
    );
}

#[test]
fn a_beta_gets_its_versions_file_on_the_beta_ring() {
    assert_eq!(
        Engine::release_notes_in(&notes(), Some("0.701.0-beta.2")),
        Ok(ReleaseNotes {
            version: "0.701.0-beta.2".into(),
            ring: Ring::Beta,
            markdown: "## New in this version\n\n- Two.\n".into(),
        })
    );
}

#[test]
fn an_alpha_has_no_notes() {
    assert_eq!(
        Engine::release_notes_in(&notes(), Some("0.700.0-alpha.3")),
        Err(ReleaseNotesError::Alpha {
            version: "0.700.0-alpha.3".into()
        })
    );
}

#[test]
fn a_version_without_a_file_is_not_found() {
    assert_eq!(
        Engine::release_notes_in(&notes(), Some("0.702.0")),
        Err(ReleaseNotesError::NotFound {
            version: "0.702.0".into()
        })
    );
}

#[test]
fn text_that_is_no_version_is_refused_as_such() {
    for text in ["0.700", "v0.700.0", "0.700.0-rc.1", "latest"] {
        assert_eq!(
            Engine::release_notes_in(&notes(), Some(text)),
            Err(ReleaseNotesError::NotAVersion {
                version: text.into()
            }),
            "{text}"
        );
    }
}

#[test]
fn without_a_version_the_installed_one_is_read() {
    let installed = Notes::from_files([(INSTALLED.split('-').next().unwrap(), "Installed.\n")]);
    let found = Engine::release_notes_in(&installed, None);
    if INSTALLED.contains("-alpha.") {
        assert!(
            matches!(found, Err(ReleaseNotesError::Alpha { .. })),
            "{found:?}"
        );
    } else {
        assert_eq!(found.unwrap().version, INSTALLED);
    }
}

#[test]
fn the_embedded_notes_are_the_files_under_release_notes() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../release-notes");
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let Some(version) = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .strip_suffix(".md")
        else {
            continue;
        };
        if version == "README" {
            continue;
        }
        let found = Engine::release_notes(Some(version)).unwrap();
        assert_eq!(
            found.markdown,
            std::fs::read_to_string(&path).unwrap(),
            "{version}"
        );
    }
    assert_eq!(
        Engine::release_notes(Some("0.0.1")),
        Err(ReleaseNotesError::NotFound {
            version: "0.0.1".into()
        })
    );
}
