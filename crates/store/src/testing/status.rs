//! A line of a kind this version does not know, as a later version of nexus-flow writes one (RFC
//! 0007, "`statusItem`": "an old reader shows an unknown kind as written"). The model refuses a
//! kind it does not declare, so the line is written under a lock one version on, whose `kind`
//! takes one more option. The database is then opened again with this version's lock until its
//! view is folded by it: while that rebuild runs, a read still meets the view the later lock
//! folded, and reads the kind's name.

use nocentraldb::{Db, ObjectId, OpenOptions, Value};

use crate::data_dir::DataDir;
use crate::id::SpaceId;
use crate::model;
use crate::open::DeviceKeys;

const KINDS: &str = r#""options": ["changed", "works", "waits", "decided", "blocked"]"#;

/// This version's lock one version on, with `kind` one more option of `statusItem.kind`.
fn later_lock(kind: &str) -> String {
    let version = model_version();
    assert!(
        model::LOCK.contains(KINDS),
        "the lock declares the five kinds"
    );
    model::LOCK
        .replacen(
            KINDS,
            &format!(r#""options": ["changed", "works", "waits", "decided", "blocked", "{kind}"]"#),
            1,
        )
        .replacen(
            &format!(r#""version": {version}"#),
            &format!(r#""version": {}"#, version + 1),
            1,
        )
}

/// The model's version in this version's lock.
fn model_version() -> u32 {
    let model = &model::LOCK[model::LOCK
        .rfind(r#""model""#)
        .expect("the lock names its model")..];
    let start = model
        .find(r#""version": "#)
        .expect("the model has a version")
        + 11;
    let digits: String = model[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().expect("the version is a number")
}

/// Writes a line of `kind`, which this version does not know, into the note `note` of the space
/// `space`, in the device's database in `data`, as a later version would: at `position`, with the
/// string `fields` (`text`, `label`, `pr`, …) and the note's `date`. The database must not be
/// open elsewhere.
pub async fn line_of_a_later_kind(
    data: &DataDir,
    keys: DeviceKeys,
    space: &str,
    note: &str,
    kind: &str,
    position: i64,
    fields: &[(&str, &str)],
) {
    let lock = later_lock(kind);
    let db = Db::open(device(data, &keys, &lock))
        .await
        .expect("the later lock opens the database");
    rebuilt(&db);
    let space: SpaceId = space.parse().expect("a space id");
    let space = db.spaces().get(space.0).await.expect("the space is held");
    let note: ObjectId = note.parse().expect("an object id");
    let held = space
        .get("statusNote", note)
        .await
        .expect("the note reads")
        .expect("the space holds the note");
    let date = held
        .get::<&str>("date")
        .expect("a date")
        .unwrap_or_default()
        .to_owned();
    let mut values = vec![
        ("note", Value::from(note)),
        ("kind", Value::from(kind)),
        ("position", Value::from(position)),
        ("date", Value::from(date.as_str())),
    ];
    values.extend(
        fields
            .iter()
            .map(|(name, value)| (*name, Value::from(*value))),
    );
    space
        .create("statusItem", values)
        .await
        .expect("the later lock writes the line");
    drop(db);
    let db = Db::open(device(data, &keys, model::LOCK))
        .await
        .expect("this version's lock opens the database again");
    rebuilt(&db);
}

/// The options that open the device's database in `data` with `lock`.
fn device(data: &DataDir, keys: &DeviceKeys, lock: &str) -> OpenOptions {
    let database = data.device();
    match keys.of(&database) {
        DeviceKeys::KeyStore => OpenOptions::new(lock).path(database),
        DeviceKeys::File(file) => OpenOptions::new(lock).path(database).key_file(file),
    }
}

/// Waits until the view of `db` is folded by the lock it was opened with.
fn rebuilt(db: &Db) {
    for _ in 0..500 {
        if db.view().current().rebuild.is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the view was not rebuilt");
}
