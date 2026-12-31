//! Whether a file and a text of the factory space say the same (NXS-639): rich text keeps a
//! table's cells, not the padding a file may give its columns, so `| Part          |` reads back
//! as `| Part |`. Two texts are the same when they are equal once every table row is written
//! unpadded: `| a | b |`, and `| --- | --- |` under the header (decided by pm on 2026-12-30).

/// Whether `a` and `b` are the same text once their tables are unpadded.
pub fn same_rendered(a: &str, b: &str) -> bool {
    a == b || unpadded(a) == unpadded(b)
}

/// `markdown` with its tables' rows unpadded.
pub fn unpadded(markdown: &str) -> String {
    markdown
        .split_inclusive('\n')
        .map(|line| {
            let row = line.trim_end_matches('\n');
            if !(row.starts_with('|') && row.ends_with('|') && row.len() > 1) {
                return line.to_owned();
            }
            let cells: Vec<&str> = row[1..row.len() - 1].split('|').map(str::trim).collect();
            let rule = cells
                .iter()
                .all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':'));
            let cells: Vec<&str> = if rule {
                cells.iter().map(|_| "---").collect()
            } else {
                cells
            };
            let end = if line.ends_with('\n') { "\n" } else { "" };
            format!("| {} |{end}", cells.join(" | "))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_padded_table_is_the_same_as_its_unpadded_form() {
        let padded = "# T\n\n| Part      | Who |\n| --------- | --- |\n| factory   | people |\n";
        let plain = "# T\n\n| Part | Who |\n| --- | --- |\n| factory | people |\n";
        assert!(same_rendered(padded, plain));
    }

    #[test]
    fn a_changed_cell_or_line_is_not_the_same() {
        let a = "| Part | Who |\n| --- | --- |\n| factory | people |\n";
        assert!(!same_rendered(
            a,
            "| Part | Who |\n| --- | --- |\n| config | people |\n"
        ));
        assert!(!same_rendered("# A\n\nOne.\n", "# A\n\nTwo.\n"));
    }
}
