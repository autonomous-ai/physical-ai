//! The lamp's timers and reminders for the app's Lamp 2 page (#2195, Mobile
//! on #1396).
//!
//! pai-schedule keeps them, asked on the bus's private `schedule/call` as
//! `cloud` when this part has a bus (#10152), else on
//! `/run/pai-schedule/call.sock` (the parts' own user only). `schedule.list` reads them a page at a time, and
//! `schedule.cancel` cancels one, through the same client the voice's
//! `list_reminders` and `cancel_reminder` go through
//! (`pai_actions::schedule::Adapter`): it reads the store's identity
//! before a change, checks every page, and its failures are fixed sentences
//! that never carry a reminder's words. The reminders are the household's,
//! as anyone at the lamp can list or cancel them by voice; with the switch
//! the owner's app can too, and their words pass through the broker to it.
use pai_actions::schedule::Adapter;
use serde_json::{Value, json};
use std::ffi::OsStr;
use std::path::Path;

/// Where pai-schedule is asked, as for pai-actions; its own default when
/// unset.
pub const SOCKET_ENVIRONMENT: &str = "PAI_SCHEDULE_SOCKET";

/// The client on [`SOCKET_ENVIRONMENT`]'s socket, pai-schedule's default
/// when unset; none for a path that can't be used, said once.
pub fn from_environment() -> Option<Adapter> {
    let socket = pai_env::var_os(SOCKET_ENVIRONMENT);
    client(socket.as_deref().map(Path::new))
}

/// [`from_environment`], asked on `bus`'s `schedule/call` as `cloud` when
/// there is a bus, never the socket (#10152): answers taken only from
/// pai-schedule's unit.
pub fn from_environment_on(bus: Option<&pai_bus::Bus>) -> Option<Adapter> {
    let adapter = from_environment()?;
    Some(match bus {
        Some(bus) => adapter.on_bus_as(bus, "cloud"),
        None => adapter,
    })
}

fn client(socket: Option<&Path>) -> Option<Adapter> {
    match Adapter::configured(Some(OsStr::new("on")), socket) {
        Ok(adapter) => adapter,
        Err(error) => {
            eprintln!("pai-cloud: the schedule's socket can't be used: {error}");
            None
        }
    }
}

/// `schedule.list`: `{"after_id"?: n}`, a page of at most eight, each as the
/// lamp keeps it (`id`, `kind`, `text`, `state`, `local`, `due_unix_ms`,
/// `repeat`, `snoozed`, `late`), with `next_after_id` for the next page and
/// `complete` when there is none.
pub fn list(adapter: &Adapter, data: &Value) -> Result<Option<Value>, String> {
    let after_id = match data.get("after_id") {
        None | Some(Value::Null) => 0,
        Some(value) => value.as_u64().ok_or("after_id must be a whole number")?,
    };
    let page = answered(adapter.call_plain("list_reminders", &json!({"after_id": after_id})))?;
    Ok(Some(json!({
        "items": page["items"],
        "next_after_id": page["next_after_id"],
        "complete": page["complete"],
    })))
}

/// `schedule.cancel`: `{"id": n}`, the timer or the whole reminder series
/// cancelled: `{"cancelled": true, "id": n}`, or why not, in the person's
/// words (no longer active, changed meanwhile: list again, or not confirmed:
/// it may have happened).
pub fn cancel(adapter: &Adapter, data: &Value) -> Result<Option<Value>, String> {
    let id = data
        .get("id")
        .and_then(Value::as_u64)
        .filter(|id| *id > 0)
        .ok_or("id must be a whole number above 0")?;
    answered(adapter.call("cancel_reminder", &json!({"id": id})))?;
    Ok(Some(json!({"cancelled": true, "id": id})))
}

/// The client's envelope: its result, or its fixed sentence.
fn answered(reply: Value) -> Result<Value, String> {
    if reply["ok"] == true {
        Ok(reply["result"].clone())
    } else {
        Err(reply["error"]
            .as_str()
            .unwrap_or("the reminder store could not be used just now")
            .to_owned())
    }
}

#[cfg(test)]
mod tests {
    /// The product's pai-cloud unit names no socket (#10651).
    #[test]
    fn with_no_socket_named_the_client_is_on_lamp_schedules_default() {
        let adapter = super::client(None).expect("a client");
        assert_eq!(
            adapter.socket(),
            std::path::Path::new(pai_actions::schedule::DEFAULT_SOCKET)
        );
    }

    /// #10152: with a bus the app's timers page asks Schedule on
    /// `schedule/call`; without one, its socket, as before.
    #[test]
    fn with_a_bus_the_client_is_on_schedule_call_and_without_one_on_its_socket() {
        let root = tempfile::tempdir_in(std::fs::canonicalize("/tmp").unwrap()).unwrap();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        assert!(super::from_environment_on(Some(&bus)).unwrap().is_on_bus());
        assert!(!super::from_environment_on(None).unwrap().is_on_bus());
    }

    /// The app's `schedule.list` read over the bus from a stand-in Schedule,
    /// each side named in the kernel's place, with no socket there at all.
    #[test]
    fn the_apps_timers_page_is_read_from_schedule_call() {
        use pai_bus::service::{Caller, Calls, Server, Writer};
        use serde_json::json;
        const CLOUD: &[Writer] = &[Writer::new("pai-cloud.service", "root")];
        const SCHEDULE: &[Writer] = &[Writer::new("pai-schedule.service", "root")];
        let named = |unit: &str| Caller {
            pid: std::process::id(),
            uid: 0,
            unit: Some(unit.into()),
        };
        let root = tempfile::tempdir_in(std::fs::canonicalize("/tmp").unwrap()).unwrap();
        let bus = pai_bus::Bus::new(root.path().join("b")).unwrap();
        let (service, type_name) = (pai_schedule::client::SERVICE, pai_schedule::client::TYPE);
        let mut server = Server::bind_private_for_test(
            &bus,
            service,
            type_name,
            "schedule",
            CLOUD,
            named("pai-cloud.service"),
        )
        .unwrap();
        let serving = std::thread::spawn(move || {
            let request = loop {
                if let Some(request) = server.recv(std::time::Duration::from_secs(5)).unwrap() {
                    break request;
                }
            };
            let asked = request.body.clone();
            server
                .reply(
                    request,
                    Ok(
                        json!({"ok":true,"store_id":"0123456789abcdef0123456789abcdef",
                        "revision":0,"items":[],"next_after_id":null}),
                    ),
                )
                .unwrap();
            asked
        });
        let calls = Calls::new_private_from_naming(
            &bus,
            service,
            type_name,
            "cloud",
            SCHEDULE,
            std::sync::Arc::new(|| {
                Box::new(move |_| {
                    Some(Caller {
                        pid: std::process::id(),
                        uid: 0,
                        unit: Some("pai-schedule.service".into()),
                    })
                })
            }),
        );
        let adapter = super::client(Some(&root.path().join("no-socket")))
            .unwrap()
            .on_bus_calls(calls);
        let page = super::list(&adapter, &json!({})).unwrap().unwrap();
        assert_eq!(page["items"], json!([]), "{page}");
        assert_eq!(page["complete"], true, "{page}");
        assert_eq!(serving.join().unwrap()["op"], "list");
    }
}
