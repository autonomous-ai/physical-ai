//! A private call on the bus to a server pinned where the lamp's users are:
//! one rule for every part that asks a service whose answer it must take
//! from one unit alone (pai-choice's `mind/moment` and `skills/run`,
//! pai-voice's `skills/call`, [`crate::skills_call`], #10709 F4 F5;
//! pai-cloud's `skills/state`).
//!
//! Where the lamp's user `pai` is (every lamp), the caller takes an answer
//! only from `servers`, as the kernel names each reply's sender, and sends
//! only to a service socket one of their users owns
//! (`Client::new_private_from`). A test machine or the virtual lamp's
//! container has no such user, and off Linux no kernel names a server:
//! there it is a private call to the one server bound
//! (`Client::new_private`), which the virtual lamp's own parts serve.
use pai_bus::{Bus, Writer, service::Client};
use serde_json::Value;
use std::{io, path::Path, time::Duration};

/// A private caller of `name` (type stem `type_name`) on `bus` as `source`,
/// pinned to `servers` where the lamp's users are.
pub fn client(
    bus: &Bus,
    name: &str,
    type_name: &str,
    source: &str,
    servers: &'static [Writer],
) -> io::Result<Client> {
    #[cfg(target_os = "linux")]
    if pai_bus::caller::uid_named("pai").is_some() {
        return Client::new_private_from(bus, name, type_name, source, servers);
    }
    let _ = servers;
    Client::new_private(bus, name, type_name, source)
}

/// One call of `body` on `name` at the bus `root`, as `source`, its answer
/// taken from `servers` alone ([`client`]), all within `within`: the wait
/// for this process's caller of that service (one per process, shared by
/// its threads, made at its first call, `crate::eyes_who`'s) is inside the
/// bound. No server bound fails at once (`NotConnected`), a refusal is
/// `PermissionDenied` or the server's error, no answer in time `TimedOut`.
pub fn ask(
    root: &Path,
    name: &'static str,
    type_name: &'static str,
    servers: &'static [Writer],
    source: &str,
    body: &Value,
    within: Duration,
) -> io::Result<Value> {
    crate::eyes_who::ask_at(
        root,
        (name, type_name),
        source,
        body,
        within,
        None,
        Some(servers),
    )
}

/// [`ask`]'s caller of `name` at `root` made now, within `within`, and
/// nothing asked: making one takes milliseconds (a publisher declared, a
/// reply socket bound), so a part makes it on a thread of its own before
/// its first ask, off that ask's wait.
pub fn make(
    root: &Path,
    name: &'static str,
    type_name: &'static str,
    servers: &'static [Writer],
    source: &str,
    within: Duration,
) -> io::Result<()> {
    crate::eyes_who::make_at(root, (name, type_name), source, within, Some(servers))
}

/// [`make`] on a thread of its own, once a process for `name` at `root`,
/// so the first ask finds the caller made and waits for none of it: the
/// thread, or none when it was asked before. A make that fails is said
/// once, and the first ask makes it instead.
pub fn make_soon(
    root: &Path,
    name: &'static str,
    type_name: &'static str,
    servers: &'static [Writer],
    source: &'static str,
) -> Option<std::thread::JoinHandle<io::Result<()>>> {
    static ASKED: std::sync::Mutex<Vec<(std::path::PathBuf, &str)>> =
        std::sync::Mutex::new(Vec::new());
    let mut asked = ASKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if asked.iter().any(|(at, made)| at == root && *made == name) {
        return None;
    }
    asked.push((root.to_path_buf(), name));
    let root = root.to_path_buf();
    std::thread::Builder::new()
        .name("private-call".into())
        .spawn(move || {
            let made = make(&root, name, type_name, servers, source, MAKE_WITHIN);
            if let Err(error) = &made {
                eprintln!("{source}: {name}'s caller not made yet: {error}");
            }
            made
        })
        .ok()
}

/// How long [`make_soon`] waits its turn for the caller and makes it.
const MAKE_WITHIN: Duration = Duration::from_secs(5);

/// For tests of the parts that ask: a server of `name` on the bus at `root`
/// that takes each call as from `unit` run as root (the kernel's naming is a
/// test's here) and answers each of `calls` calls with what `answer` makes
/// of its body (`None` holds it unanswered); joined, every body it took.
/// Bound before it returns.
#[cfg(any(test, feature = "test-seam"))]
pub fn fake_server(
    root: &Path,
    (name, type_name): (&'static str, &'static str),
    unit: &str,
    calls: usize,
    answer: impl FnMut(&Value) -> Option<Value> + Send + 'static,
) -> std::thread::JoinHandle<Vec<Value>> {
    crate::eyes_who::fake_service_by(root, (name, type_name), unit, calls, answer)
}
