//! pai-voice's calls to pai-skills on its private service `skills/call`
//! (#10709 F4 F5), in place of a line on pai-skills' `call.sock`: its tool
//! calls, its made runs and its stops, each the line the socket took as the
//! call's body, and the socket's answer line as the reply. pai-skills takes
//! each call only from [`CALLERS`], by the unit and uid the kernel names;
//! the voice takes the answer only from [`SERVER`] ([`crate::private_call`]).
//! `call.sock` stays for the voice's requested audio (`audio_authorize`,
//! `audio_finish`), pai-tasks' `skill call` and the lamp's Hermes.
use pai_bus::Writer;
use serde_json::Value;
use std::{path::Path, time::Duration};

/// pai-skills' private service and its type.
pub const SKILLS_CALL: &str = "skills/call";
pub const SKILLS_CALL_TYPE: &str = "pai_msgs/SkillsCall";
/// The only server its answers are taken from where the lamp's users are:
/// pai-skills' unit, which runs as `pai`.
pub const SERVER: &[Writer] = &[Writer::new("pai-skills.service", "pai")];
/// Who may call it: pai-voice's unit, which runs as root. pai-skills adds
/// its own user off Linux and in the virtual lamp's container.
pub const CALLERS: &[Writer] = &[Writer::new("pai-voice.service", "root")];
/// The voice's name as it asks.
const SOURCE: &str = "voice";
/// The longest call line `call.sock` reads and `skills/call` takes whole:
/// a longer one is the socket's cut line, which pai-skills reads as none
/// and answers as it answers no call.
pub const MOST_CALL_BYTES: u64 = 8_192;

/// One call `line` on `skills/call` at the bus `root`, within `within`: the
/// answer line, or none (no server, a refusal of the bus, no answer in time,
/// or an answer of `most` bytes or more, as a socket's read of at most
/// `most` bytes with its newline takes none). A line over
/// [`MOST_CALL_BYTES`] is sent as none (`null`), as the socket cut it, so
/// pai-skills answers it in the socket's words.
pub fn ask(root: &Path, line: &Value, within: Duration, most: u64) -> Option<Value> {
    let cut = line.to_string().len() as u64 > MOST_CALL_BYTES;
    let line = if cut { &Value::Null } else { line };
    crate::private_call::ask(
        root,
        SKILLS_CALL,
        SKILLS_CALL_TYPE,
        SERVER,
        SOURCE,
        line,
        within,
    )
    .ok()
    .filter(|answer| (answer.to_string().len() as u64) < most)
}

/// [`ask`] on the bus the environment names (`PAI_BUS_ROOT`, else the bus's
/// own): the voice's ask.
pub fn ask_here(line: &Value, within: Duration, most: u64) -> Option<Value> {
    let bus = pai_bus::Bus::from_environment().ok()?;
    ask(bus.root(), line, within, most)
}

/// This process's caller made on a thread of its own, once, before its
/// first call ([`crate::private_call::make_soon`]): making one takes
/// milliseconds, which no call waits for.
pub fn make_soon(root: &Path) -> Option<std::thread::JoinHandle<std::io::Result<()>>> {
    crate::private_call::make_soon(root, SKILLS_CALL, SKILLS_CALL_TYPE, SERVER, SOURCE)
}

/// [`make_soon`] on the bus the environment names (`PAI_BUS_ROOT`, else the
/// bus's own), looked at once a process.
pub fn make_soon_here() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Ok(bus) = pai_bus::Bus::from_environment() {
            drop(make_soon(bus.root()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// An answer of `most` bytes or more is none, as a socket's read of at
    /// most `most` bytes, its newline too, takes none: 8,192 bytes is none,
    /// 8,191 is the answer, and so is any shorter.
    #[test]
    fn an_answer_past_the_bound_is_none() {
        let root = crate::eyes_who::test_root();
        let sized = |bytes: usize| {
            let empty = json!({"ok": true, "result": {"next": ""}})
                .to_string()
                .len();
            json!({"ok": true, "result": {"next": "x".repeat(bytes - empty)}})
        };
        let (at, under) = (sized(8_192), sized(8_191));
        assert_eq!(
            (at.to_string().len(), under.to_string().len()),
            (8_192, 8_191)
        );
        let answers = vec![sized(8_200), at, under.clone()];
        let mut each = answers.into_iter();
        let served = crate::private_call::fake_server(
            &root,
            (SKILLS_CALL, SKILLS_CALL_TYPE),
            "pai-skills.service",
            3,
            move |_| each.next(),
        );
        let line = json!({"op": "call", "name": "wave", "args": {}});
        let within = Duration::from_secs(2);
        assert_eq!(ask(&root, &line, within, 8_192), None);
        assert_eq!(ask(&root, &line, within, 8_192), None);
        assert_eq!(ask(&root, &line, within, 8_192), Some(under));
        assert_eq!(served.join().unwrap().len(), 3);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The caller is made once a process for a bus: a second ask of it
    /// starts no thread. A make that fails (no bus can be made there) says
    /// why and leaves the first ask to make it.
    #[test]
    fn the_caller_is_made_once_and_a_failed_make_says_why() {
        let root = crate::eyes_who::test_root();
        let made = make_soon(&root).expect("a first make");
        assert!(made.join().unwrap().is_ok());
        assert!(make_soon(&root).is_none());
        let file = crate::eyes_who::test_root();
        std::fs::write(&file, b"not a folder").unwrap();
        let failed = make_soon(&file).expect("a first make");
        assert!(failed.join().unwrap().is_err());
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_file(file);
    }
}
