//! Ending a session refuses to delete a database whose writes no relay has confirmed. A session's
//! member holds a space only once sync brings it one, and it has no relay setting to sync with yet
//! (NXS-230), so the refusal runs here on the device's database, which holds the space `init` wrote, in island
//! mode: its writes stay unconfirmed.

use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use super::{finish, SessionError};
use crate::data_dir::{DataDir, Platform};
use crate::members;
use crate::opened;
use crate::space::{init, DeviceKeys};

fn block_on<F: Future>(future: F) -> F::Output {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => thread::park(),
        }
    }
}

fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nxs-store-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("repo")).unwrap();
    dir.canonicalize().unwrap()
}

#[test]
fn ending_refuses_to_delete_while_writes_are_unconfirmed_and_no_relay_takes_them() {
    let base = scratch("session-end-unconfirmed");
    let path = base.join("data");
    let data = DataDir::resolve(Platform::Linux, |name| {
        (name == "NXS_DATA_DIR").then(|| path.clone().into_os_string())
    })
    .unwrap();
    let keys = DeviceKeys::File(data.root().join("device.keys"));
    block_on(init(&base.join("repo"), &data, keys.clone())).unwrap();
    let folder = base.join("session");
    fs::create_dir_all(&folder).unwrap();
    let opened = block_on(opened::repository(&base.join("repo"), &data, keys.clone())).unwrap();

    let refused = block_on(finish(opened, &folder));

    let Err(SessionError::Unconfirmed { unconfirmed, .. }) = &refused else {
        panic!("not refused: {refused:?}");
    };
    assert!(*unconfirmed > 0);
    let message = refused.unwrap_err().to_string();
    assert!(message.contains("unconfirmed"), "{message}");
    assert!(message.contains("relay"), "{message}");
    assert!(folder.exists(), "the database was deleted");
    let reopened = block_on(opened::repository(&base.join("repo"), &data, keys)).unwrap();
    let listed = block_on(members::list(&reopened)).unwrap();
    assert_eq!(listed.len(), 1, "the member left: {listed:?}");
    fs::remove_dir_all(&base).unwrap();
}
