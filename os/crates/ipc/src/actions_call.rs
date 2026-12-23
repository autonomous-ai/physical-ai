//! Asking pai-actions on its private bus service `actions/call` in place of
//! a line on its socket (`/run/pai-actions/call.sock`): the same JSON body
//! is the call's, and pai-actions' answer is the reply's, as its socket's
//! line was. pai-actions takes each call only from the units its server
//! names (`pai_actions::server`'s callers), by the unit and uid the kernel
//! names for the call; a caller takes the answer only from
//! [`SERVER`]. One helper for every part that asks it (pai-skills now;
//! pai-control's and pai-cloud's own copies can move here).
use pai_bus::{Bus, Writer, service::Calls};
use serde_json::Value;
use std::{
    io,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// pai-actions' private service and its type.
pub const SERVICE: &str = "actions/call";
pub const TYPE: &str = "pai_msgs/ActionsCall";
/// The only server `actions/call`'s answers are taken from: pai-actions'
/// unit, which runs as `pai`. Its socket lived in its own folder; on the bus
/// any part of the bus's group could answer otherwise.
pub const SERVER: &[Writer] = &[Writer::new("pai-actions.service", "pai")];

/// `actions/call`'s callers on `bus` as `source`: private, sending only to
/// a service socket pai-actions' user owns and taking answers only from
/// [`SERVER`]. Nothing is made until the first call.
pub fn calls(bus: &Bus, source: &str) -> Calls {
    Calls::new_private_from(bus, SERVICE, TYPE, source, SERVER)
}

/// A call id no other call has, this process's or an earlier one's with
/// the same pid: pai-actions keeps its last answers by caller and id, and a
/// reused id would be given the old answer.
pub fn call_id(prefix: &str) -> String {
    static CALLS: AtomicU64 = AtomicU64::new(0);
    static STARTED: OnceLock<u128> = OnceLock::new();
    let started = STARTED.get_or_init(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos())
    });
    format!(
        "{prefix}.{}.{started}.{}",
        std::process::id(),
        CALLS.fetch_add(1, Ordering::Relaxed)
    )
}

/// One call of `body` on `calls`, under an id of its own ([`call_id`]):
/// pai-actions' answer, whole, as its socket's line was, within `limit`.
pub fn call(calls: &Calls, prefix: &str, body: &Value, limit: Duration) -> io::Result<Value> {
    calls
        .call_attached(&call_id(prefix), body, None, 0, limit)
        .map(|(answer, _)| answer)
}

/// For tests of the parts that ask: [`calls`] with each answer's sender
/// named as pai-actions' unit in the kernel's place, as a lamp's kernel
/// would, run as root here: `pai` has no uid on a Mac.
#[cfg(any(test, feature = "test-seam"))]
pub fn calls_for_test(bus: &Bus, source: &str) -> Calls {
    const AS_ROOT: &[Writer] = &[Writer::new("pai-actions.service", "root")];
    Calls::new_private_from_naming(
        bus,
        SERVICE,
        TYPE,
        source,
        AS_ROOT,
        std::sync::Arc::new(|| Box::new(|_| Some(caller("pai-actions.service")))),
    )
}

/// For tests of the parts that ask: pai-actions on `actions/call` on `bus`,
/// each call as from `unit`, answering each of `calls` calls with what
/// `answer` makes of its body. Bound before it returns; joined, every body
/// it took, in order. None within 20 s ends it.
#[cfg(any(test, feature = "test-seam"))]
pub fn fake_actions(
    bus: &Bus,
    unit: &'static str,
    calls: usize,
    mut answer: impl FnMut(&Value) -> Value + Send + 'static,
) -> std::thread::JoinHandle<Vec<Value>> {
    let mut server = pai_bus::service::Server::bind_private_for_test(
        bus,
        SERVICE,
        TYPE,
        "actions",
        &[Writer::new(unit, "root")],
        caller(unit),
    )
    .expect("a test's actions service");
    std::thread::spawn(move || {
        let mut asked = Vec::new();
        for _ in 0..calls {
            let Ok(Some(call)) = server.recv(Duration::from_secs(20)) else {
                break;
            };
            asked.push(call.body.clone());
            let said = answer(&call.body);
            let _ = server.reply(call, Ok(said));
        }
        asked
    })
}

#[cfg(any(test, feature = "test-seam"))]
fn caller(unit: &str) -> pai_bus::service::Caller {
    pai_bus::service::Caller {
        pid: 1,
        uid: 0,
        unit: Some(unit.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn no_two_calls_share_an_id() {
        let first = call_id("skills");
        let second = call_id("skills");
        assert_ne!(first, second);
        assert!(first.starts_with(&format!("skills.{}.", std::process::id())));
    }

    /// The body goes as it is and the answer comes back whole.
    #[test]
    fn a_call_is_the_sockets_line_and_its_answer() {
        let root = crate::eyes_who::test_root();
        std::fs::create_dir(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let answer = json!({"ok": true, "result": {"status": "committed"}});
        let said = answer.clone();
        let serving = fake_actions(&bus, "pai-skills.service", 1, move |_| said.clone());
        let body = json!({"op": "call", "name": "light_off", "args": {}});
        let calls = calls_for_test(&bus, "skills");
        assert_eq!(
            call(&calls, "skills", &body, Duration::from_secs(5)).unwrap(),
            answer
        );
        assert_eq!(serving.join().unwrap(), [body]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
