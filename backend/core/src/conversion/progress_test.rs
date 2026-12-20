//! Testes de `progress.rs`.

use super::*;
use std::sync::Mutex;

#[test]
fn cancel_is_shared() {
    let t = CancelToken::new();
    let clone = t.with_timeout(None);
    assert!(clone.check().is_ok());
    t.cancel();
    assert_eq!(clone.check().unwrap_err().code(), "cancelled");
}

#[test]
fn timeout_expires() {
    let t = CancelToken::new().with_timeout(Some(Duration::from_millis(0)));
    std::thread::sleep(Duration::from_millis(2));
    assert_eq!(t.check().unwrap_err().code(), "timeout");
}

#[test]
fn closures_are_sinks() {
    let seen = Mutex::new(Vec::new());
    let sink = |p: Progress| seen.lock().unwrap().push(p.done);
    sink.report(Progress {
        stage: Stage::Writing,
        done: 3,
        total: 5,
    });
    assert_eq!(*seen.lock().unwrap(), vec![3]);
}
