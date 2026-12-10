use super::*;

const FEATURE: &str = "---
type: feature
tickets: [NXS-357]
---
Fragments are written in English, with the sections their type requires.

## Problem
Release notes were drafted from two languages.

## Use
Write `changes/<slug>.md` with a `type`, its `tickets`, and the required sections.
";

const FIX: &str = "---
type: fix
tickets: [NXS-317, NEX-22]
introduced: cycle
---
Sync confirms every change beside another open database.

## Symptom
Sync reported changes as unconfirmed.

## When
Another process held the database open.

## Cause
The SDK kept counting confirmed changes.

## Fix
Sync reopens the database.
";

fn err(text: &str) -> String {
    format!("{:#}", parse(text).unwrap_err())
}

#[test]
fn a_feature_parses_into_its_type_tickets_summary_and_sections() {
    let f = parse(FEATURE).unwrap();
    assert_eq!(f.kind, Kind::Feature);
    assert_eq!(f.tickets, vec!["NXS-357".to_string()]);
    assert_eq!(f.introduced, None);
    assert_eq!(
        f.summary,
        "Fragments are written in English, with the sections their type requires."
    );
    assert_eq!(
        f.section(Section::Problem),
        Some("Release notes were drafted from two languages.")
    );
    assert_eq!(
        f.section(Section::Use),
        Some("Write `changes/<slug>.md` with a `type`, its `tickets`, and the required sections.")
    );
    assert_eq!(f.section(Section::Migration), None);
}

#[test]
fn a_fix_parses_its_introduced_and_keeps_old_ticket_keys_as_written() {
    let f = parse(FIX).unwrap();
    assert_eq!(f.kind, Kind::Fix);
    assert_eq!(f.tickets, vec!["NXS-317".to_string(), "NEX-22".to_string()]);
    assert_eq!(f.introduced, Some(Introduced::Cycle));
    assert_eq!(
        f.section(Section::Cause),
        Some("The SDK kept counting confirmed changes.")
    );
}

#[test]
fn every_type_of_the_schema_parses_and_nothing_else() {
    for (name, kind) in [
        ("breaking", Kind::Breaking),
        ("feature", Kind::Feature),
        ("fix", Kind::Fix),
        ("deprecation", Kind::Deprecation),
        ("security", Kind::Security),
        ("internal", Kind::Internal),
    ] {
        assert_eq!(Kind::parse(name).unwrap(), kind);
        assert_eq!(kind.as_str(), name);
    }
    for old in ["added", "changed", "fixed", "removed", ""] {
        assert!(Kind::parse(old).is_err(), "{old:?} must be refused");
    }
}

#[test]
fn a_fragment_without_frontmatter_is_refused() {
    assert!(err("Just text.\n").contains("frontmatter"));
    assert!(err("---\ntype: feature\n").contains("not closed"));
}

#[test]
fn a_missing_or_unknown_type_is_refused() {
    assert!(err("---\ntickets: [NXS-1]\n---\nLine.\n").contains("`type`"));
    let e = err(&FEATURE.replace("type: feature", "type: added"));
    assert!(
        e.contains("added") && e.contains("breaking|feature|fix"),
        "{e}"
    );
}

#[test]
fn tickets_are_required_and_not_empty() {
    let e = err(&FEATURE.replace("tickets: [NXS-357]\n", ""));
    assert!(e.contains("`tickets`"), "{e}");
    let e = err(&FEATURE.replace("[NXS-357]", "[]"));
    assert!(e.contains("`tickets`"), "{e}");
    let e = err(&FEATURE.replace("[NXS-357]", "NXS-357"));
    assert!(e.contains("[NXS-1, NXS-2]"), "{e}");
    let e = err(&FEATURE.replace("[NXS-357]", "[NXS-357, ]"));
    assert!(e.contains("empty"), "{e}");
}

#[test]
fn introduced_is_required_for_a_fix() {
    let e = err(&FIX.replace("introduced: cycle\n", ""));
    assert!(e.contains("`introduced`") && e.contains("fix"), "{e}");
}

#[test]
fn introduced_is_forbidden_for_every_other_type() {
    let e = err(&FEATURE.replace(
        "tickets: [NXS-357]",
        "tickets: [NXS-357]\nintroduced: cycle",
    ));
    assert!(e.contains("`introduced`") && e.contains("feature"), "{e}");
}

#[test]
fn introduced_is_the_cycle_or_a_released_version() {
    assert_eq!(Introduced::parse("cycle").unwrap(), Introduced::Cycle);
    assert_eq!(
        Introduced::parse("0.224.0").unwrap(),
        Introduced::Version("0.224.0".into())
    );
    assert_eq!(
        Introduced::parse("0.700.0-alpha.3").unwrap(),
        Introduced::Version("0.700.0-alpha.3".into())
    );
    for bad in [
        "",
        "v0.224.0",
        "0.224",
        "soon",
        "0.224.0-",
        "0.224.0-al pha",
    ] {
        assert!(Introduced::parse(bad).is_err(), "{bad:?} must be refused");
    }
}

#[test]
fn an_unknown_frontmatter_key_is_refused() {
    let e = err(&FEATURE.replace("type: feature", "type: feature\nsecurity: true"));
    assert!(e.contains("security"), "{e}");
}

#[test]
fn the_summary_line_is_required() {
    let e = err(&FEATURE.replace(
        "Fragments are written in English, with the sections their type requires.\n",
        "",
    ));
    assert!(e.contains("summary"), "{e}");
}

#[test]
fn each_type_needs_its_sections() {
    let feature_without_use = FEATURE.split("## Use").next().unwrap().to_string();
    assert!(err(&feature_without_use).contains("## Use"));

    let breaking = FEATURE.replace("type: feature", "type: breaking");
    assert!(err(&breaking).contains("## Migration"));
    let breaking = format!("{breaking}\n## Migration\nRename the key.\n");
    assert_eq!(parse(&breaking).unwrap().kind, Kind::Breaking);

    let fix_without_when = FIX.replace("## When\nAnother process held the database open.\n", "");
    assert!(err(&fix_without_when).contains("## When"));

    for kind in ["deprecation", "security", "internal"] {
        let text = format!("---\ntype: {kind}\ntickets: [NXS-1]\n---\nOne line.\n");
        assert_eq!(parse(&text).unwrap().kind.as_str(), kind);
    }
}

#[test]
fn the_required_sections_are_named_per_type() {
    assert_eq!(
        Kind::Feature.required_sections(),
        &[Section::Problem, Section::Use]
    );
    assert_eq!(
        Kind::Breaking.required_sections(),
        &[Section::Problem, Section::Use, Section::Migration]
    );
    assert_eq!(
        Kind::Fix.required_sections(),
        &[
            Section::Symptom,
            Section::When,
            Section::Cause,
            Section::Fix
        ]
    );
    for kind in [Kind::Deprecation, Kind::Security, Kind::Internal] {
        assert!(kind.required_sections().is_empty());
    }
}

#[test]
fn an_empty_required_section_is_refused() {
    let e = err(&FEATURE.replace("Release notes were drafted from two languages.\n", ""));
    assert!(e.contains("## Problem") && e.contains("empty"), "{e}");
}

#[test]
fn an_unknown_or_repeated_section_is_refused() {
    let e = err(&format!("{FEATURE}\n## Notes\nMore.\n"));
    assert!(e.contains("## Notes"), "{e}");
    let e = err(&format!("{FEATURE}\n## Use\nAgain.\n"));
    assert!(e.contains("## Use") && e.contains("twice"), "{e}");
}

#[test]
fn a_section_another_type_needs_is_refused() {
    let e = err(&format!("{FEATURE}\n## Cause\nA cause.\n"));
    assert!(e.contains("## Cause") && e.contains("feature"), "{e}");
}

#[test]
fn the_old_bilingual_format_is_refused() {
    let old = "---\ntype: added\n---\n[en]\nEnglish.\n[de]\nDeutsch.\n";
    assert!(parse(old).is_err());
    let e = err("---\ntype: internal\ntickets: [NXS-1]\n---\n[en]\nEnglish.\n[de]\nDeutsch.\n");
    assert!(e.contains("[de]") || e.contains("English only"), "{e}");
}

#[test]
fn the_facade_verdict_is_parsed_when_given() {
    let f = parse(&FEATURE.replace("type: feature", "type: feature\nfacade: none")).unwrap();
    assert_eq!(f.facade, Some(Facade::None));
    let f = parse(&FEATURE.replace("type: feature", "type: feature\nfacade: breaking")).unwrap();
    assert_eq!(f.facade, Some(Facade::Breaking));
    assert_eq!(parse(FEATURE).unwrap().facade, None);
    assert!(parse(&FEATURE.replace("type: feature", "type: feature\nfacade: maybe")).is_err());
}
