//! What `exists(name)` resolves with (NXS-586), tested natively: `null` where the browser holds
//! no database under the name, else the database's kind as a string, `account` for one that
//! created or recovered its account, `paired` and `waiting` for one opened for pairing, so that a
//! page compares it with a string in TypeScript.

use nexus_flow_browser::database_kind;
use nexus_flow_facade::DatabaseKind;
use serde_json::{json, Value};

fn shown(kind: Option<DatabaseKind>) -> Value {
    serde_json::to_value(database_kind(kind)).unwrap()
}

#[test]
fn nothing_under_the_name_resolves_with_null() {
    assert_eq!(shown(None), Value::Null);
}

#[test]
fn each_kind_resolves_with_a_string_of_its_own() {
    assert_eq!(shown(Some(DatabaseKind::Account)), json!("account"));
    assert_eq!(shown(Some(DatabaseKind::Paired)), json!("paired"));
    assert_eq!(shown(Some(DatabaseKind::Waiting)), json!("waiting"));
}
