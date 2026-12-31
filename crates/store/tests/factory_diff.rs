//! A factory text's version and history (RFC 0013, "The factory texts" and "Changing a rule"): a
//! version is the first 16 hex digits of the SHA-256 of the Markdown with LF line endings, a
//! role's computed from its `prime` block and its body together; a change records the unified diff
//! from the text before to the text after, with three lines of context; and an earlier text is
//! rebuilt by applying the diffs backwards, refusing a diff that does not fit the text it is applied
//! to instead of guessing.

use nexus_flow_store::factory::diff::{self, DiffError};
use nexus_flow_store::factory::version;

#[test]
fn a_version_is_the_first_16_hex_digits_of_the_sha256_of_the_markdown() {
    assert_eq!(version::of_text("# Config\n"), "7272859c56ec6dc9");
    assert_eq!(version::of_text(""), "e3b0c44298fc1c14");
}

#[test]
fn a_version_reads_crlf_as_lf() {
    assert_eq!(
        version::of_text("# Config\r\n"),
        version::of_text("# Config\n")
    );
}

#[test]
fn a_roles_version_is_computed_from_its_prime_block_and_its_body_together() {
    assert_eq!(
        version::of_role("prime:\n  factory: full\n", "# Role: coder\n"),
        "91612c048de8642a",
        "the prime block as front matter before the body"
    );
    assert_ne!(
        version::of_role("prime:\n  factory: full\n", "# Role: coder\n"),
        version::of_role("prime:\n  factory: summary\n", "# Role: coder\n"),
        "a change of the prime block alone is a new version"
    );
    assert_eq!(
        version::of_role("", "# Role: coder\n"),
        version::of_text("# Role: coder\n"),
        "a role without a prime block is its body alone, as its file is"
    );
}

#[test]
fn a_diff_has_three_lines_of_context() {
    let old = "a\nb\nc\nd\ne\nf\ng\nh\ni\n";
    let new = "a\nb\nc\nd\nE\nf\ng\nh\ni\n";
    assert_eq!(
        diff::unified(old, new),
        "@@ -2,7 +2,7 @@\n b\n c\n d\n-e\n+E\n f\n g\n h\n"
    );
}

#[test]
fn the_same_text_has_an_empty_diff() {
    assert_eq!(diff::unified("# Config\n", "# Config\n"), "");
}

#[test]
fn the_text_before_is_rebuilt_from_the_text_after_and_the_diff() {
    let pairs = [
        ("", "# Config\n"),
        ("# Config\n", ""),
        ("# Config\n\nOne.\n", "# Config\n\nTwo.\n"),
        ("no newline", "no newline at the end"),
        ("ends\n", "ends"),
        ("ends", "ends\n"),
        (
            "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n",
            "1\nII\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\nXIX\n20\n21\n",
        ),
    ];
    for (before, after) in pairs {
        let d = diff::unified(before, after);
        assert_eq!(
            diff::revert(after, &d).as_deref(),
            Ok(before),
            "{before:?} -> {after:?} with\n{d}"
        );
    }
}

#[test]
fn a_diff_that_does_not_fit_the_text_is_refused() {
    let d = diff::unified("a\nb\nc\n", "a\nB\nc\n");
    assert!(
        matches!(
            diff::revert("x\ny\nz\n", &d),
            Err(DiffError::DoesNotFit { .. })
        ),
        "the context and the added lines must stand in the text"
    );
    assert!(
        matches!(
            diff::revert("a\nB\nc\n", "@@ nonsense\n"),
            Err(DiffError::Malformed { .. })
        ),
        "a hunk header that is no header"
    );
}

#[test]
fn restore_puts_a_change_s_lines_back_into_a_text_that_holds_them_in_another_form() {
    let before = "# Config\n\nOne.\n";
    let padded = "# Config\n\nOne.\n\n| a   | b |\n|-----|---|\n| 1   | 2 |\n";
    let unpadded = "# Config\n\nOne.\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n";
    let change = diff::unified(before, padded);

    assert!(diff::revert(unpadded, &change).is_err());
    assert_eq!(
        diff::restore(unpadded, &change),
        Ok((padded.to_owned(), before.to_owned()))
    );
    assert!(
        diff::restore("# Config\n", &change).is_err(),
        "a hunk past the text's end does not stand in it"
    );
}
