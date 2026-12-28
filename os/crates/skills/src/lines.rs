//! Ready-made lines and substitution for skills. A made folder can never
//! claim the device's exception for an exact line.
use pai_services::task_no_yes::WITHIN_MS;

pub const UNPLUG_FOLDING: &str = "Please leave me plugged in while I fold my arm.";

pub const UNPLUG_READY: &str = "My arm is folded. You can unplug me now.";

pub const UNPLUG_FAILED: &str =
    "I couldn't fold my arm. Please keep your hands clear. My arm could drop if I lose power.";

/// Said once while the arm folds and somebody holds it. Whether it then turns off, it asks first (contract 0.320).
pub const UNPLUG_HELD: &str = "Let go of my arm, and I'll lower it.";

pub const UNPLUG_STAY: &str = "Okay, I'll stay.";

pub const UNPLUG_TIMEOUT: &str = "I'm still plugged in, so I'm getting back up.";

pub const UNPLUG_CHECK: &str = "I can't get up by myself; I need to be checked.";

pub const UNPLUG_NOT_OFF: &str =
    "I couldn't turn myself off just now, so please don't unplug me yet.";

pub const UNPLUG_ASK_OFF: &str =
    "My arm is folded. Shall I turn myself off now? Say yes, and I will.";

pub const UNPLUG_UPDATING: &str = "I'm in the middle of an update, so I can't turn myself off yet. I'll get back up; ask me again once it's done.";
pub fn fill(text: &str, slots: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|close| open + close) else {
            break;
        };
        out.push_str(&rest[..open]);
        let name = &rest[open + 1..close];
        match slots.iter().find(|(slot, _)| *slot == name) {
            Some((_, value)) => out.push_str(value),
            None => out.push_str(&rest[open..=close]),
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

pub const NOT_READY_LINE: &str = "I'm still getting ready. Give me a minute and ask me again.";

pub const NOT_READY_WITHIN_MS: u64 = 180_000;

pub fn not_ready_told(since_boot_ms: Option<u64>) -> bool {
    since_boot_ms.is_some_and(|since| since <= NOT_READY_WITHIN_MS)
}

pub fn since_boot_ms() -> Option<u64> {
    let uptime = std::fs::read_to_string("/proc/uptime").ok()?;
    let seconds: f64 = uptime.split_whitespace().next()?.parse().ok()?;
    (seconds.is_finite() && seconds >= 0.0).then_some((seconds * 1000.0) as u64)
}
pub fn lifted_until(asked_ms: u64, ready_ms: u64) -> Option<u64> {
    (ready_ms >= asked_ms && ready_ms - asked_ms <= WITHIN_MS)
        .then(|| ready_ms.saturating_add(WITHIN_MS))
}

pub fn quiet_holds(quiet: bool, lifted: Option<u64>, now_ms: u64) -> bool {
    quiet && lifted.is_none_or(|until| now_ms > until)
}
pub const CANCEL_LINE: &str = r#"{"cancel":true}"#;

pub const STOPPED_BY_ASKER: &str = "stopped by its asker";
pub fn private_room() -> bool {
    pai_env::var("PAI_PRIVATE_ROOM").as_deref() == Ok("on")
}

/// Match the built-in lines only. An installable skill cannot give
/// arbitrary words the quiet-hours exception by setting exact.
pub fn fixed(line: &str) -> bool {
    const FIXED: &[&str] = &["The air reads like smoke. If something's burning, please check it."];
    FIXED.contains(&line)
}
