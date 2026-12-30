//! The panic hook of `pai_ipc::stop_note`, in a process of its own: it
//! keeps where a panic happened, and the hook before it still runs, but
//! never the panic's message.
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[test]
fn a_panic_keeps_its_place_and_not_its_message() {
    let folder = tempfile::tempdir().unwrap();
    let before_ran = Arc::new(AtomicBool::new(false));
    let ran = before_ran.clone();
    std::panic::set_hook(Box::new(move |_| ran.store(true, Ordering::SeqCst)));
    pai_ipc::stop_note::on_panic_in(Some(folder.path().to_owned()));
    let line = line!() + 3;
    let thread = std::thread::Builder::new()
        .name("Alice's worker".into())
        .spawn(|| panic!("s3cret HomeWiFi-5G at 192.168.1.42"))
        .unwrap();
    assert!(thread.join().is_err());
    assert!(
        before_ran.load(Ordering::SeqCst),
        "the hook before still runs"
    );
    let kept = std::fs::read_to_string(folder.path().join(pai_ipc::stop_note::FILE)).unwrap();
    for secret in ["s3cret", "HomeWiFi", "192.168", "Alice"] {
        assert!(!kept.contains(secret), "{kept}");
    }
    let note = pai_ipc::stop_note::read(folder.path(), std::process::id()).unwrap();
    assert_eq!(note.kind, pai_ipc::stop_note::PANIC);
    let at = note.at.unwrap();
    assert_eq!(
        (at.file.as_str(), at.line),
        ("crates/ipc/tests/stop_note_panic.rs", line)
    );
    assert_eq!(note.main_thread, Some(false));
}
