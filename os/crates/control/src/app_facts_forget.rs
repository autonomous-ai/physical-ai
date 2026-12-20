//! A removed app's facts in Lamp's memory (#7415, C166, Friday's P2 on
//! #8203): `app_forget` marks the app here (`--state-dir`'s [`PENDING`],
//! 0600) before anything else of it goes, and a thread of pai-control's
//! sends memory's `forget_app_facts` for `app:<name>` on its bus service
//! ([`SERVICE`], `memory/forget`, which takes `pai-control.service` for
//! this op only; before the bus program data goal, the forget socket) at once and
//! every [`RETRY_EVERY`] after, until memory answers `ok`; only then is the
//! mark let go. So a remove forgets the app's facts even while memory, the
//! voice or the bus is down, and across a restart of pai-control. While a
//! mark is pending the app's new facts are refused (a reinstall's facts
//! would be forgotten with the old). The journal says the app and the
//! count, never a fact.
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Memory's forget service on the bus: `memory/forget`'s private service,
/// which takes `pai-control.service` as `pai` for `forget_app_facts` only
/// (`memory/src/server/services.rs`).
pub const SERVICE: &str = "memory/forget";
const SERVICE_TYPE: &str = "pai_msgs/Forget";
/// Only memory's own socket is called, and only its replies taken: the
/// request folder is the bus group's, so another of the group could bind
/// there first.
const MEMORY: &[pai_bus::service::Writer] = &[pai_bus::service::Writer::new(
    "pai-memory.service",
    "pai-memory",
)];
/// How this part names itself on the bus.
const SOURCE: &str = "control";
/// The pending marks, in `--state-dir`.
pub const PENDING: &str = "app-facts-forget.json";
/// How often the pending forgets are tried again.
pub const RETRY_EVERY: Duration = Duration::from_secs(30);
/// How long one forget may take memory.
pub const WITHIN: Duration = Duration::from_secs(5);

/// One writer of the marks at a time (the admin socket's remove, the thread).
static FILE: Mutex<()> = Mutex::new(());

/// The apps whose facts are still to be forgotten, from `state`.
pub fn pending(state: &Path) -> BTreeSet<String> {
    let _held = FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    read(state)
}

fn read(state: &Path) -> BTreeSet<String> {
    std::fs::read(state.join(PENDING))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).ok())
        .map(|names| {
            names
                .into_iter()
                .filter(|name| pai_skills::app_package::app_name_ok(name))
                .collect()
        })
        .unwrap_or_default()
}

fn write(state: &Path, names: &BTreeSet<String>) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt as _;
    let target = state.join(PENDING);
    let temporary = state.join(format!(".{PENDING}.new"));
    let _ = std::fs::remove_file(&temporary);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)
        .map_err(|error| format!("the app's facts' forget could not be kept: {error}"))?;
    file.write_all(json!(names).to_string().as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("the app's facts' forget could not be kept: {error}"))?;
    std::fs::rename(&temporary, &target)
        .map_err(|error| format!("the app's facts' forget could not be kept: {error}"))
}

/// Marks app `name`'s facts to be forgotten: kept on disk before it returns.
pub fn mark(state: &Path, name: &str) -> Result<(), String> {
    let _held = FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut names = read(state);
    if names.insert(name.to_owned()) {
        write(state, &names)?;
    }
    Ok(())
}

fn unmark(state: &Path, name: &str) {
    let _held = FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut names = read(state);
    if names.remove(name)
        && let Err(why) = write(state, &names)
    {
        eprintln!("pai-control: app {name}: {why}");
    }
}

/// Memory's line for app `name`'s facts.
pub fn line(name: &str) -> Value {
    json!({"op": pai_msgs::app_fact::FORGET_OP, "source": format!("app:{name}")})
}

/// How one forget is asked of memory: app `name`'s facts, how many went.
pub type Ask = Arc<dyn Fn(&str) -> Result<u64, String> + Send + Sync>;

/// Asks memory's forget service on `bus`, one call a forget. `unknown_op`
/// is done too: a memory with no Days store keeps no app facts.
pub fn on_bus(bus: pai_bus::Bus) -> Ask {
    Arc::new(move |name| {
        let mut client =
            pai_bus::service::Client::new_private_from(&bus, SERVICE, SERVICE_TYPE, SOURCE, MEMORY)
                .map_err(|error| format!("memory's forget service: {}", error.kind()))?;
        asked(&mut client, name)
    })
}

/// No bus: nothing can be forgotten yet, so every mark stays.
pub fn no_bus() -> Ask {
    Arc::new(|_| Err("no bus to reach memory on".to_owned()))
}

/// App `name`'s forget as one call on `client`: how many went.
fn asked(client: &mut pai_bus::service::Client, name: &str) -> Result<u64, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let call = format!(
        "control-forget-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    match client.call(&call, &line(name), WITHIN) {
        Ok(answer) => Ok(answer.get("removed").and_then(Value::as_u64).unwrap_or(0)),
        // Memory's own code, as its socket said it.
        Err(error)
            if error.kind() == std::io::ErrorKind::Other && error.to_string() == "unknown_op" =>
        {
            Ok(0)
        }
        Err(error) if error.kind() == std::io::ErrorKind::Other => {
            Err(format!("memory refused it ({error})"))
        }
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            Err("memory refused it (not allowed)".to_owned())
        }
        Err(error) => Err(format!("memory's forget service: {}", error.kind())),
    }
}

/// Asks memory on its old forget `socket`, as before the bus: the tests'
/// stand-in memory.
#[cfg(test)]
pub fn on_socket(socket: std::path::PathBuf) -> Ask {
    Arc::new(move |name| ask_socket(&socket, name))
}

#[cfg(test)]
fn ask_socket(socket: &Path, name: &str) -> Result<u64, String> {
    use std::io::{BufRead as _, Write as _};
    let mut stream = std::os::unix::net::UnixStream::connect(socket)
        .map_err(|error| format!("memory's forget socket: {}", error.kind()))?;
    stream
        .set_read_timeout(Some(WITHIN))
        .and_then(|()| stream.set_write_timeout(Some(WITHIN)))
        .map_err(|error| format!("memory's forget socket: {}", error.kind()))?;
    writeln!(stream, "{}", line(name))
        .map_err(|error| format!("memory's forget socket: {}", error.kind()))?;
    let mut answer = String::new();
    std::io::BufReader::new(std::io::Read::take(&stream, 4096))
        .read_line(&mut answer)
        .map_err(|error| format!("memory's forget socket: {}", error.kind()))?;
    let answer: Value =
        serde_json::from_str(&answer).map_err(|_| "memory's answer is not JSON".to_owned())?;
    if answer.get("ok") == Some(&json!(true)) {
        return Ok(answer.get("removed").and_then(Value::as_u64).unwrap_or(0));
    }
    match answer.get("error").and_then(Value::as_str) {
        Some("unknown_op") => Ok(0),
        Some(code) => Err(format!("memory refused it ({code})")),
        None => Err("memory refused it".to_owned()),
    }
}

/// Every pending forget tried once: the ones memory did are let go. How
/// many are still pending.
pub fn run(state: &Path, ask: &Ask) -> usize {
    let mut left = 0;
    for name in pending(state) {
        match ask(&name) {
            Ok(removed) => {
                unmark(state, &name);
                eprintln!("pai-control: app {name} removed: {removed} of its facts forgotten");
            }
            Err(why) => {
                left += 1;
                eprintln!(
                    "pai-control: app {name} removed: its facts are not forgotten yet, tried again in {} s: {why}",
                    RETRY_EVERY.as_secs()
                );
            }
        }
    }
    left
}

/// The thread that runs the pending forgets: at its start (a mark left by
/// a restart), at each kick (a remove), and every `every` while any is
/// pending. The kick is the returned sender.
pub fn start(state: PathBuf, ask: Ask, every: Duration) -> Option<mpsc::Sender<()>> {
    let (kick, kicked) = mpsc::channel::<()>();
    let spawned = std::thread::Builder::new()
        .name("app-facts-forget".into())
        .spawn(move || {
            loop {
                let left = run(&state, &ask);
                let next = if left > 0 {
                    kicked.recv_timeout(every)
                } else {
                    kicked
                        .recv()
                        .map_err(|_| mpsc::RecvTimeoutError::Disconnected)
                };
                if next == Err(mpsc::RecvTimeoutError::Disconnected) && left == 0 {
                    return;
                }
            }
        });
    match spawned {
        Ok(_) => Some(kick),
        Err(error) => {
            eprintln!("pai-control: a removed app's facts are not forgotten: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead as _;
    use std::time::Instant;

    /// The bus way: the forget is memory's line, word for word, as a call on
    /// `memory/forget`; `removed` is how many went, `unknown_op` is done,
    /// and any other code keeps the mark.
    #[test]
    fn a_forget_is_a_call_on_memorys_bus_service() {
        use pai_bus::service::{Caller, Server, Writer};
        let root = format!("/tmp/affbus{}", std::process::id());
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut memory = Server::bind_private_for_test(
            &bus,
            SERVICE,
            SERVICE_TYPE,
            "memory",
            // The product's writer is `pai-control.service` as `pai`;
            // `root` is a user every test machine has.
            &[Writer::new("pai-control.service", "root")],
            Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-control.service".into()),
            },
        )
        .unwrap();
        // Bound as memory binds it (private). The product's owner check
        // ([`on_bus`], `pai-memory`'s socket) is left out: off a lamp no such
        // user owns the stand-in's socket.
        let mut client =
            pai_bus::service::Client::new_private(&bus, SERVICE, SERVICE_TYPE, SOURCE).unwrap();
        let wait = Duration::from_secs(10);
        for (answer, said) in [
            (Ok(json!({"ok": true, "removed": 2})), Ok(2)),
            (Err("unknown_op"), Ok(0)),
            (
                Err("storage"),
                Err("memory refused it (storage)".to_owned()),
            ),
        ] {
            std::thread::scope(|scope| {
                let asking = scope.spawn(|| asked(&mut client, "gym-coach"));
                let request = memory.recv(wait).unwrap().expect("a call");
                assert_eq!(
                    request.body,
                    json!({"op": "forget_app_facts", "source": "app:gym-coach"})
                );
                memory
                    .reply(request, answer.map_err(str::to_owned))
                    .unwrap();
                assert_eq!(asking.join().unwrap(), said);
            });
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    fn folder(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lc-aff-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A memory on `socket` that answers each line `answer` and says what
    /// it was asked.
    fn memory(socket: &Path, answer: Value) -> mpsc::Receiver<Value> {
        let listener = std::os::unix::net::UnixListener::bind(socket).unwrap();
        let (asked, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut line = String::new();
                if std::io::BufReader::new(&stream)
                    .read_line(&mut line)
                    .is_ok()
                {
                    let _ = asked.send(serde_json::from_str::<Value>(&line).unwrap());
                    let mut stream = stream;
                    let _ = writeln!(stream, "{answer}");
                }
            }
        });
        lines
    }

    #[test]
    fn a_mark_is_kept_until_memory_says_it_was_done() {
        let state = folder("mark");
        let socket = state.join("f.sock");
        mark(&state, "gym-coach").unwrap();
        mark(&state, "gym-coach").unwrap();
        assert_eq!(pending(&state), BTreeSet::from(["gym-coach".to_owned()]));
        // Memory down: kept.
        assert_eq!(run(&state, &on_socket(socket.clone())), 1);
        assert!(pending(&state).contains("gym-coach"));
        // Memory refuses: kept.
        let refusing = state.join("r.sock");
        let _asked = memory(&refusing, json!({"ok": false, "error": "storage"}));
        assert_eq!(run(&state, &on_socket(refusing)), 1);
        // Memory answers ok: let go, and exactly the app's source was asked.
        let asked = memory(&socket, json!({"ok": true, "removed": 2}));
        assert_eq!(run(&state, &on_socket(socket.clone())), 0);
        assert!(pending(&state).is_empty());
        assert_eq!(
            asked.recv_timeout(Duration::from_secs(5)).unwrap(),
            json!({"op": "forget_app_facts", "source": "app:gym-coach"})
        );
        let _ = std::fs::remove_dir_all(&state);
    }

    /// Memory down at the remove: the thread tries again and the facts go
    /// once memory is reachable, with no second remove.
    #[test]
    fn a_forget_made_while_memory_is_down_is_done_once_it_is_back() {
        let state = folder("retry");
        let socket = state.join("f.sock");
        mark(&state, "gym-coach").unwrap();
        let kick = start(
            state.clone(),
            on_socket(socket.clone()),
            Duration::from_millis(20),
        )
        .unwrap();
        let _ = kick.send(());
        std::thread::sleep(Duration::from_millis(100));
        assert!(pending(&state).contains("gym-coach"), "memory is down");
        let asked = memory(&socket, json!({"ok": true, "removed": 1}));
        let begun = Instant::now();
        while !pending(&state).is_empty() {
            assert!(begun.elapsed() < Duration::from_secs(5), "never forgotten");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            asked.recv_timeout(Duration::from_secs(5)).unwrap()["source"],
            "app:gym-coach"
        );
        drop(kick);
        let _ = std::fs::remove_dir_all(&state);
    }

    #[test]
    fn a_memory_with_no_app_facts_is_done_and_a_bad_mark_is_none() {
        let state = folder("legacy");
        let socket = state.join("f.sock");
        let _asked = memory(&socket, json!({"ok": false, "error": "unknown_op"}));
        assert_eq!(on_socket(socket.clone())("gym-coach"), Ok(0));
        std::fs::write(state.join(PENDING), r#"["../x","gym-coach"]"#).unwrap();
        assert_eq!(pending(&state), BTreeSet::from(["gym-coach".to_owned()]));
        let _ = std::fs::remove_dir_all(&state);
    }
}
