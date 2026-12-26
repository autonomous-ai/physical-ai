//! The executive's place on the lamp: a directory with the list of what it
//! can do now (`tools.json`), a socket to ask it on (`call.sock`) and a
//! file that says it is serving (`ready`). The interface is the voice's
//! (docs/tools.md): one line in, one line out, on a connection of its own.

use crate::{Executive, Function, Outcome, catalog_file, light::Light};
use pai_bus::service::{Request, Server, Writer};
// The service and its type, as every caller names them (#10709).
use pai_ipc::actions_call::{SERVICE, TYPE};
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub const CATALOG_FILE: &str = "tools.json";
pub const CALL_SOCKET: &str = "call.sock";
pub const READY_FILE: &str = "ready";

/// How long a caller has to send its line, and to take its answer.
const CALLER_WAIT: Duration = Duration::from_secs(1);
/// The most a request line may be.
const MAX_REQUEST_BYTES: u64 = 8_192;
/// How often what can be done is looked at again: a ring owner that starts
/// or stops changes the list.
pub const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// The longest the server waits on its socket for a caller before it looks
/// at the stop flag, its health report and what it can do. A caller is taken
/// as soon as it connects, not at the end of this wait (#1806).
pub const IDLE: Duration = Duration::from_millis(50);

/// Write a file whole: beside its place, then moved into it.
fn put(directory: &Path, name: &str, text: &str) -> io::Result<()> {
    let beside = directory.join(format!(".{name}.new"));
    std::fs::write(&beside, text)?;
    std::fs::set_permissions(&beside, std::fs::Permissions::from_mode(0o644))?;
    std::fs::rename(beside, directory.join(name))
}

/// Bind the socket. One that is answered belongs to another executive and
/// is left alone; one that nobody answers is a dead process's and is
/// replaced.
fn listen(directory: &Path) -> io::Result<UnixListener> {
    let path = directory.join(CALL_SOCKET);
    if path.exists() {
        if UnixStream::connect(&path).is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                "another executive answers on this socket",
            ));
        }
        std::fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o660))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

const CALLERS: &[Writer] = &[
    Writer::new("pai-voice.service", "root"),
    // The shared action layer (`pai-act`): every setting a person asks the talker for.
    Writer::new("pai-act.service", "pai"),
    Writer::new("pai-skills.service", "pai"),
    Writer::new("pai-cloud.service", "pai"),
];

/// Calls can include a person's name.
pub fn bind_calls(bus: &pai_bus::Bus) -> io::Result<Server> {
    Server::bind_private(bus, SERVICE, TYPE, "actions", CALLERS)
}

enum Incoming<'a> {
    Socket(UnixStream),
    Service(&'a mut Server, Box<Request>),
}

fn next<'a>(
    listener: &UnixListener,
    service: Option<&'a mut Server>,
    prefer_bus: bool,
) -> io::Result<Incoming<'a>> {
    let accept = || {
        listener
            .accept()
            .map(|(stream, _)| Incoming::Socket(stream))
    };
    if let Some(server) = service {
        if !prefer_bus {
            match accept() {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
                result => return result,
            }
        }
        if let Some(request) = server.recv(Duration::ZERO)? {
            return Ok(Incoming::Service(server, Box::new(request)));
        }
    }
    accept()
}

fn wait(listener: &UnixListener, service: Option<&Server>) -> io::Result<()> {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let Some(server) = service else {
        return pai_ipc::readable(listener, IDLE).map(|_| ());
    };
    let mut fds = [
        PollFd::new(listener, PollFlags::IN),
        PollFd::new(server, PollFlags::IN),
    ];
    let timeout = Timespec::try_from(IDLE).expect("short idle interval");
    match poll(&mut fds, Some(&timeout)) {
        Ok(0) | Err(rustix::io::Errno::INTR) => Ok(()),
        Ok(_) if fds.iter().any(|fd| fd.revents().contains(PollFlags::IN)) => Ok(()),
        Ok(_) => Err(io::Error::other("call listener unavailable")),
        Err(error) => Err(error.into()),
    }
}

/// One caller: its line, the call, the answer. Names and outcomes are
/// logged; nothing else of what was asked.
fn answer<L: Light>(
    mut incoming: Incoming<'_>,
    executive: &mut Executive<L>,
    reports: &pai_ipc::actions_done::Reporter,
) {
    let mut receipt = match &incoming {
        Incoming::Socket(stream) => reports.begin_stream(stream, "unknown"),
        Incoming::Service(_, request) => reports.begin(
            pai_ipc::actions_done::Reporter::caller(Some(&request.caller)),
            "unknown",
        ),
    };
    let started = Instant::now();
    let began_us = pai_bus::monotonic_us();
    // The ask's id and cause, when the ask carried them (Brain v3's
    // contract); taken only as the contract's ids, never as words.
    let mut asked: (Option<String>, Option<String>) = (None, None);
    // Brain v3: whether `gate/hold` kept this act from starting.
    let mut held_by_gate = false;
    let served = (|| -> io::Result<(String, Value, Option<Outcome>)> {
        let mut line = Vec::new();
        match &mut incoming {
            Incoming::Socket(stream) => {
                stream.set_nonblocking(false)?;
                stream.set_read_timeout(Some(CALLER_WAIT))?;
                stream.set_write_timeout(Some(CALLER_WAIT))?;
                BufReader::new(stream.try_clone()?.take(MAX_REQUEST_BYTES))
                    .read_until(b'\n', &mut line)?;
            }
            Incoming::Service(_, request) => {
                serde_json::to_writer(&mut line, &request.body)?;
                line.push(b'\n');
                line.truncate(MAX_REQUEST_BYTES as usize);
            }
        }
        let request: Option<Value> = line
            .ends_with(b"\n")
            .then(|| serde_json::from_slice(&line).ok())
            .flatten();
        if let Some(request) = request.as_ref() {
            let id = |key: &str| {
                request
                    .get(key)
                    .and_then(Value::as_str)
                    .filter(|id| pai_msgs::is_id(id))
                    .map(str::to_owned)
            };
            asked = (id("id"), id("cause"));
        }
        let call = request.as_ref().and_then(|request| {
            (request.get("op")?.as_str()? == "call").then_some(())?;
            Some((
                request.get("name")?.as_str()?,
                request.get("args").unwrap_or(&Value::Null),
            ))
        });
        // Brain v3: an act the gate holds is not started (`gate::holds`). The
        // caller's unit is looked up only while something is held.
        let held = call.and_then(|(name, _)| {
            let hold = crate::gate::held()?;
            let priority = request.as_ref().and_then(crate::gate::priority);
            let (unit, root) = caller_unit(&incoming);
            crate::gate::holds(&hold, operation_code(name), unit.as_deref(), root, priority)
                .then(|| name.to_owned())
        });
        // Its asker has this long to hear the yes. Later, it takes the act for nobody's.
        let deadline = match &incoming {
            Incoming::Service(_, request) => request.deadline,
            Incoming::Socket(_) => started + CALLER_WAIT,
        };
        let act = call.map_or("unknown", |(name, _)| operation_code(name));
        let in_time =
            pai_ipc::robot_outcome::holds(act, asked.0.as_deref(), asked.1.as_deref(), deadline);
        let (name, response, outcome) = if !in_time {
            let answer = serde_json::json!({"ok": false, "code": "busy"});
            (act.to_owned(), answer, None)
        } else if let Some(name) = held {
            held_by_gate = true;
            (name, crate::gate::held_answer(), None)
        } else {
            match call {
                Some((name, args)) => {
                    let outcome = executive.call(name, args);
                    let line = outcome.line_for(name);
                    (name.to_owned(), line, Some(outcome))
                }
                None => {
                    let outcome = Outcome::Failed("I can't do that.".into());
                    ("(not a call)".to_owned(), outcome.line(), Some(outcome))
                }
            }
        };
        receipt.operation(operation_code(&name));
        match incoming {
            Incoming::Socket(mut stream) => {
                let mut reply = response.to_string();
                reply.push('\n');
                stream.write_all(reply.as_bytes())?;
            }
            // Even a refused operation is a successful exchange.
            Incoming::Service(server, request) => server.reply(*request, Ok(response.clone()))?,
        }
        Ok((name, response, outcome))
    })();
    use pai_msgs::{ActionOutcome as State, ActionReason as Reason};
    let (state, reason) = match &served {
        Ok((_, response, _)) if response["ok"] == true => (State::Done, None),
        Ok((name, _, _)) if name == "(not a call)" => (State::Refused, Some(Reason::BadRequest)),
        Ok((name, _, _)) if operation_code(name) == "unknown" => {
            (State::Refused, Some(Reason::UnknownOperation))
        }
        Ok((_, response, _)) => match response["code"].as_str() {
            Some("bad_arguments" | "bad_request" | "no_length" | "no_time") => {
                (State::Refused, Some(Reason::BadRequest))
            }
            Some("conflict" | "not_found") => (State::Refused, Some(Reason::Conflict)),
            Some("unavailable") => (State::Failed, Some(Reason::Unavailable)),
            Some("busy") => (State::Refused, Some(Reason::Busy)),
            Some(crate::gate::HELD) => (State::Refused, Some(Reason::NotAllowed)),
            _ => (State::Failed, Some(Reason::Uncertain)),
        },
        Err(_) => (State::Failed, Some(Reason::Io)),
    };
    receipt.finish(state, reason);
    // Brain v3: every act ends with one robot/outcome.
    let act = match &served {
        Ok((name, ..)) => operation_code(name),
        Err(_) => "unknown",
    };
    let went = match state {
        State::Done => pai_msgs::Went::Did,
        State::Refused => pai_msgs::Went::Dropped,
        State::Failed => pai_msgs::Went::Failed,
    };
    let why = reason
        .and_then(|reason| serde_json::to_value(reason).ok())
        .and_then(|value| value.as_str().map(str::to_owned));
    let ended =
        pai_ipc::robot_outcome::begin_at(act, asked.0.as_deref(), asked.1.as_deref(), began_us);
    if held_by_gate {
        ended.end(
            pai_msgs::Went::Dropped,
            Some(crate::gate::HELD),
            Some(crate::gate::BY),
        );
    } else {
        ended.end(went, why.as_deref(), None);
    }
    let took = started.elapsed().as_millis();
    match served {
        Ok((name, _, Some(Outcome::Done(_) | Outcome::Already(_)))) => {
            eprintln!("pai-actions: {name}: done in {took} ms")
        }
        Ok((name, _, Some(Outcome::Failed(said)))) => {
            // Its own fixed sentences, never a caller's words.
            eprintln!("pai-actions: {name}: not done in {took} ms: {said}");
        }
        Ok((name, reply, None)) => {
            // Neither reminder text nor arbitrary service messages are logged.
            let status = if reply["ok"] == true {
                "done"
            } else {
                reply["code"].as_str().unwrap_or("unavailable")
            };
            eprintln!("pai-actions: {name}: {status} in {took} ms");
        }
        Err(error) => eprintln!("pai-actions: a caller was dropped after {took} ms: {error}"),
    }
}

/// The caller's system service, as the kernel names it, and whether it is a
/// root caller in none. Read only while the gate holds something: a bus
/// caller is named with its request; a socket caller's pid is read from its
/// credentials, and its unit from `/proc`.
fn caller_unit(incoming: &Incoming<'_>) -> (Option<String>, bool) {
    match incoming {
        Incoming::Service(_, request) => (request.caller.unit.clone(), request.caller.uid == 0),
        #[cfg(target_os = "linux")]
        Incoming::Socket(stream) => {
            let Ok(peer) = rustix::net::sockopt::socket_peercred(stream) else {
                return (None, false);
            };
            let pid = peer.pid.as_raw_nonzero().get();
            let unit = std::fs::read_to_string(format!("/proc/{pid}/cgroup"))
                .ok()
                .and_then(|text| pai_bus::caller::unit_of(&text));
            (unit, peer.uid.as_raw() == 0)
        }
        #[cfg(not(target_os = "linux"))]
        Incoming::Socket(_) => (None, false),
    }
}

/// Only names implemented here, never an arbitrary tool or caller's words.
fn operation_code(name: &str) -> &'static str {
    pai_msgs::ActionServer::Actions
        .operation(name)
        .unwrap_or("unknown")
}

/// Serve until `stop` is set. Calls are taken one at a time: each is a few
/// tens of milliseconds, and two changes to one light must not cross.
pub fn serve<L: Light>(
    directory: &Path,
    executive: &mut Executive<L>,
    stop: &AtomicBool,
) -> io::Result<()> {
    serve_reporting(directory, executive, stop, None)
}

/// How often the part says it is well, for the lamp's health
/// (`diagnostics`, docs/health.md).
pub const REPORT_EVERY: Duration = Duration::from_secs(1);

/// What the part says of itself: well, with what it can do now and how
/// many calls it has answered.
pub fn report(offered: &[Function], answered: u64) -> pai_msgs::Diagnostic {
    let names = offered.iter().map(|f| f.name).collect::<Vec<_>>().join(" ");
    pai_msgs::Diagnostic::ok("actions")
        .with(
            "can_do",
            if names.is_empty() {
                "nothing now".to_owned()
            } else {
                names
            },
        )
        .with("answered", answered)
}

/// The same, saying on the bus once a second that it is well, when given
/// where to say it.
pub fn serve_reporting<L: Light>(
    directory: &Path,
    executive: &mut Executive<L>,
    stop: &AtomicBool,
    health: Option<pai_bus::Publisher>,
) -> io::Result<()> {
    serve_with_clock(directory, executive, stop, health, &Instant::now)
}

/// Serve the same executive on its socket and an optional private service.
pub fn serve_with_calls<L: Light>(
    directory: &Path,
    executive: &mut Executive<L>,
    stop: &AtomicBool,
    health: Option<pai_bus::Publisher>,
    calls: Option<Server>,
) -> io::Result<()> {
    serve_configured(directory, executive, stop, health, &Instant::now, calls)
}

/// [`serve_reporting`] with the clock its two periods are
/// read on ([`LOOK_AGAIN`] and [`REPORT_EVERY`]): for a test that moves
/// that clock on instead of waiting out the lamp's seconds. A caller's
/// waits, the idle pause and the light's freshness stay on the host's.
pub fn serve_with_clock<L: Light>(
    directory: &Path,
    executive: &mut Executive<L>,
    stop: &AtomicBool,
    health: Option<pai_bus::Publisher>,
    now: &dyn Fn() -> Instant,
) -> io::Result<()> {
    serve_configured(directory, executive, stop, health, now, None)
}

struct ServingFiles<'a>(&'a Path);
impl Drop for ServingFiles<'_> {
    fn drop(&mut self) {
        for name in [READY_FILE, CATALOG_FILE, CALL_SOCKET] {
            let _ = std::fs::remove_file(self.0.join(name));
        }
    }
}

fn serve_configured<L: Light>(
    directory: &Path,
    executive: &mut Executive<L>,
    stop: &AtomicBool,
    mut health: Option<pai_bus::Publisher>,
    now: &dyn Fn() -> Instant,
    mut calls: Option<Server>,
) -> io::Result<()> {
    let reports =
        pai_ipc::actions_done::Reporter::from_environment(pai_msgs::ActionServer::Actions);
    std::fs::create_dir_all(directory)?;
    let listener = listen(directory)?;
    let _files = ServingFiles(directory);
    let mut offered: Vec<Function> = executive.offered();
    put(directory, CATALOG_FILE, &catalog_file(&offered))?;
    put(directory, READY_FILE, "ready\n")?;
    let names = |offered: &[Function]| -> String {
        offered.iter().map(|f| f.name).collect::<Vec<_>>().join(" ")
    };
    eprintln!("pai-actions: serving; can do now: {}", names(&offered));
    let mut looked = now();
    let mut reported: Option<Instant> = None;
    let mut answered = 0u64;
    let mut prefer_bus = true;
    while !stop.load(Ordering::Acquire) {
        if let Some(health) = health.as_mut()
            && reported.is_none_or(|at| now().saturating_duration_since(at) >= REPORT_EVERY)
        {
            reported = Some(now());
            let _ = health.publish_json(pai_ipc::monotonic_us(), &report(&offered, answered));
        }
        // Alternate under load. Each turn still checks health and stop.
        let incoming = next(&listener, calls.as_mut(), prefer_bus);
        prefer_bus = !prefer_bus;
        match incoming {
            Ok(incoming) => {
                answered += 1;
                answer(incoming, executive, &reports);
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                // Nobody yet: wait for a caller, at most IDLE. A sleep here
                // kept each caller waiting for the rest of it, up to 50 ms.
                if wait(&listener, calls.as_ref()).is_err() {
                    std::thread::sleep(IDLE);
                }
            }
            Err(error) => {
                eprintln!("pai-actions: accept failed: {error}");
                std::thread::sleep(IDLE);
            }
        }
        if now().saturating_duration_since(looked) >= LOOK_AGAIN {
            looked = now();
            let current = executive.offered();
            if current != offered {
                put(directory, CATALOG_FILE, &catalog_file(&current))?;
                eprintln!("pai-actions: can do now: {}", names(&current));
                offered = current;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "server_action_reports_tests.rs"]
mod action_report_tests;

#[cfg(test)]
mod callers {
    use super::*;

    /// What the lamp's minds ask comes from the shared action layer, `pai-act`, never from a mind.
    #[test]
    fn the_minds_ask_through_the_action_layer() {
        assert!(CALLERS.contains(&Writer::new("pai-act.service", "pai")));
        assert!(!CALLERS.contains(&Writer::new("pai-mind.service", "pai")));
    }
}
