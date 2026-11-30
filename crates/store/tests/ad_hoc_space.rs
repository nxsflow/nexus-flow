//! The ad-hoc space pm gives a role session (RFC 0009, "Members and roles") takes copies of
//! requests and the session's `spaceMember` record, which pm writes there (decided by the owner,
//! NXS-225), and refuses every other collection with the code of the kind it needs (RFC 0001).

mod common;

use std::fs;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::opened;
use nexus_flow_store::space;
use nexus_flow_store::space_kind::SpaceKind;
use nexus_flow_store::write::WriteError;
use nocentraldb::Value;

#[test]
fn a_space_member_record_is_written_into_an_ad_hoc_space_and_a_ticket_is_refused() {
    let base = scratch("ad-hoc-member");
    let data = data_dir(&base.join("data"));
    let space = block_on(space::create(&data, keys(&data), SpaceKind::AdHoc)).unwrap();
    let opened = block_on(opened::space(space, None, &data, keys(&data))).unwrap();

    let written = block_on(opened.write(&space, |w| {
        w.create(
            "spaceMember",
            [
                ("member", Value::from("11".repeat(32))),
                ("role", Value::from("coder")),
            ],
        )
        .map(drop)
    }))
    .unwrap();
    assert_eq!(written.ids.len(), 1);
    let read = block_on(opened.get(&space, "spaceMember", written.ids[0]))
        .unwrap()
        .expect("the record is read back");
    assert_eq!(read.get::<&str>("role").unwrap(), Some("coder"));

    let err = block_on(opened.write(&space, |w| {
        w.create(
            "ticketsTicket",
            [("key", Value::from("ka.1")), ("type", Value::from("chore"))],
        )
        .map(drop)
    }))
    .unwrap_err();
    let WriteError::WrongSpace(err) = err else {
        panic!("a wrong-kind refusal, got {err:?}");
    };
    assert_eq!(err.space, Some(SpaceKind::AdHoc));
    assert_eq!(err.code(), Some("not_a_ticket_space"));
    fs::remove_dir_all(&base).unwrap();
}
