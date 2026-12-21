//! What pai-skills asks another program for on a private bus service in
//! place of reading its file (#10709): the owner's language and typed name
//! from the voice (`pai_voice::owner_asks`). Each is one call through
//! `pai_ipc::private_call::ask`, the parts' one pinning rule: on a lamp the
//! answer is taken only from the voice's unit as root, and the ask sent only
//! to a socket root owns. In the virtual lamp's container and on a
//! developer's machine there is no `pai` user to pin by, so the one server
//! bound answers (`pai_ipc::private_call`).
//!
//! The process keeps one caller for each service, shared by its threads;
//! the wait for it is inside the call's bound, [`VOICE_WITHIN`]. No voice
//! serving fails at once. No answer is English and no owner's name, as a
//! missing file was. Neither is ever asked on the program's main loop: the
//! language on a turn-off's own thread, the name when a read's or a task's
//! room first needs it, on its thread.
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

/// Asked as this program.
const SOURCE: &str = "skills";

/// The longest a voice's answer is waited for, the wait for this process's
/// caller included: it answers from memory.
pub const VOICE_WITHIN: Duration = Duration::from_millis(500);

/// One ask of `name` at the bus `root`, taken from the voice alone.
fn ask_voice(root: &Path, name: &'static str, type_name: &'static str) -> Option<Value> {
    pai_ipc::private_call::ask(
        root,
        name,
        type_name,
        pai_voice::owner_asks::SERVER,
        SOURCE,
        &json!({}),
        VOICE_WITHIN,
    )
    .ok()
}

/// The owner's language as the voice speaks it (`voice/language`): its
/// code, `en` for English; none when the voice doesn't answer, which is
/// English too.
pub fn language(root: &Path) -> Option<String> {
    use pai_voice::owner_asks::{LANGUAGE_SERVICE, LANGUAGE_TYPE};
    let answer = ask_voice(root, LANGUAGE_SERVICE, LANGUAGE_TYPE)?;
    answer["language"].as_str().map(str::to_owned)
}

/// The name the owner typed at setup, as the voice reads it
/// (`voice/owner_name`); none when there is none or the voice doesn't
/// answer. Kept in this program only: never in a text, an event or the
/// journal.
pub fn owner_name(root: &Path) -> Option<String> {
    use pai_voice::owner_asks::{OWNER_NAME_SERVICE, OWNER_NAME_TYPE};
    let answer = ask_voice(root, OWNER_NAME_SERVICE, OWNER_NAME_TYPE)?;
    answer["name"].as_str().map(str::to_owned)
}

/// For tests: `name` served on the bus at `root` as its server would serve
/// it to pai-skills, answering what `answer` holds at each ask, counting
/// each in the count it returns, until `answer` is dropped. The product's
/// callers name `pai`; `root` stands in on a test machine.
#[cfg(test)]
pub(crate) fn served_for_test(
    root: &Path,
    (name, type_name): (&str, &str),
    answer: &std::sync::Arc<std::sync::Mutex<Value>>,
) -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
    use pai_bus::service::{Caller, Server, Writer};
    let bus = pai_bus::Bus::new(root).unwrap();
    let mut server = Server::bind_private_for_test(
        &bus,
        name,
        type_name,
        "test",
        &[Writer::new("pai-skills.service", "root")],
        Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-skills.service".into()),
        },
    )
    .unwrap();
    let answer = std::sync::Arc::downgrade(answer);
    let asked = std::sync::Arc::<std::sync::atomic::AtomicUsize>::default();
    let counted = asked.clone();
    std::thread::spawn(move || {
        while answer.strong_count() > 0 {
            if let Ok(Some(request)) = server.recv(Duration::from_millis(50)) {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let now = answer.upgrade().map(|held| held.lock().unwrap().clone());
                let _ = server.reply(request, now.ok_or_else(|| "gone".to_owned()));
            }
        }
    });
    asked
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// #10709: the owner's language and typed name are the voice's answers
    /// on the bus; no voice answering is English and no name, at once.
    #[test]
    fn the_language_and_the_owners_name_are_asked_of_the_voice() {
        use pai_voice::owner_asks::{
            LANGUAGE_SERVICE, LANGUAGE_TYPE, OWNER_NAME_SERVICE, OWNER_NAME_TYPE,
        };
        let root = pai_ipc::eyes_who::test_root();
        let started = std::time::Instant::now();
        assert_eq!(language(&root), None, "no voice: English");
        assert_eq!(owner_name(&root), None, "no voice: no name");
        assert!(
            started.elapsed() < VOICE_WITHIN,
            "no voice fails at once, not at the bound: {:?}",
            started.elapsed()
        );
        let spoken = Arc::new(Mutex::new(json!({"language": "vi"})));
        let named = Arc::new(Mutex::new(json!({"name": "Example Name", "pad": "  "})));
        served_for_test(&root, (LANGUAGE_SERVICE, LANGUAGE_TYPE), &spoken);
        served_for_test(&root, (OWNER_NAME_SERVICE, OWNER_NAME_TYPE), &named);
        assert_eq!(language(&root).as_deref(), Some("vi"));
        assert_eq!(owner_name(&root).as_deref(), Some("Example Name"));
        *named.lock().unwrap() = json!({"name": null});
        assert_eq!(owner_name(&root), None, "no name typed");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// What an ask costs on this host, from the call of the reading
    /// function to its return (the wait for the process's caller, the
    /// request, the voice's answer from memory and the parse), against the
    /// file read it replaces (`pai_voice::person::read` of the owner's name
    /// credential, open to parse): `cargo test --release -p pai-skills --lib
    /// -- --ignored asks_cost --nocapture`.
    #[test]
    #[ignore = "a measurement, run by hand"]
    fn asks_cost() {
        use pai_voice::owner_asks::{
            LANGUAGE_SERVICE, LANGUAGE_TYPE, OWNER_NAME_SERVICE, OWNER_NAME_TYPE, language_answer,
            owner_name_answer,
        };
        use std::time::Instant;
        fn times(runs: usize, mut once: impl FnMut()) -> String {
            let mut taken: Vec<Duration> = (0..runs)
                .map(|_| {
                    let started = Instant::now();
                    once();
                    started.elapsed()
                })
                .collect();
            taken.sort();
            let at = |share: f64| taken[((runs as f64 * share) as usize).min(runs - 1)];
            format!(
                "n={runs} p50={:?} p95={:?} max={:?}",
                at(0.5),
                at(0.95),
                at(1.0)
            )
        }
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("owner");
        std::fs::write(&file, "Example Name\n").unwrap();
        println!(
            "before, the owner's name credential read: {}",
            times(2000, || assert!(
                pai_voice::person::read(&file).unwrap().is_some()
            ))
        );
        let root = pai_ipc::eyes_who::test_root();
        let named = Arc::new(Mutex::new(owner_name_answer(Some("Example Name".into()))));
        let spoken = Arc::new(Mutex::new(language_answer(None)));
        served_for_test(&root, (OWNER_NAME_SERVICE, OWNER_NAME_TYPE), &named);
        served_for_test(&root, (LANGUAGE_SERVICE, LANGUAGE_TYPE), &spoken);
        println!(
            "after, voice/owner_name, first (its caller made): {}",
            times(1, || assert!(owner_name(&root).is_some()))
        );
        println!(
            "after, voice/owner_name, answered: {}",
            times(2000, || assert!(owner_name(&root).is_some()))
        );
        println!(
            "after, voice/language, answered: {}",
            times(2000, || assert!(language(&root).is_some()))
        );
        drop(named);
        drop(spoken);
        let nobody = pai_ipc::eyes_who::test_root();
        println!(
            "after, voice/owner_name, nobody serving: {}",
            times(200, || assert!(owner_name(&nobody).is_none()))
        );
        println!(
            "after, voice/language, nobody serving: {}",
            times(200, || assert!(language(&nobody).is_none()))
        );
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&nobody);
    }
}
