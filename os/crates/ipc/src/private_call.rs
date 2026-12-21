//! A private call on the bus to a server pinned where the lamp's users are:
//! one rule for every part that asks a service whose answer it must take
//! from one unit alone (pai-choice's `mind/moment` and `skills/run`,
//! pai-skills' `voice/language` and `voice/owner_name`).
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
