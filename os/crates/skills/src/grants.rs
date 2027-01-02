//! Ask the owner of recorded grants (pai-control). Only the digest and
//! requested grants identify a prior agreement. Never create one here.
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, Instant},
};
pub const CONTROL_SOCKET: &str = "/run/pai-control/admin.sock";

pub const CHECK: &str = "task_yes_check";

pub const FORGET: &str = "task_yes_forget";

pub const GRANTS: [(&str, &str); 13] = [
    ("body", "moves the lamp's body"),
    ("light", "changes the light"),
    ("speak", "speaks and plays sounds"),
    ("look", "knows when someone is there, never who"),
    ("hear", "hears its own phrases, never the words around them"),
    ("sound", "hears kinds of sound, never words"),
    ("air", "reads the air sensor"),
    (
        "device",
        "reads the lamp's processor, memory, disk and temperature",
    ),
    ("camera", "uses the camera"),
    ("microphone", "uses the microphone"),
    ("notes", "keeps small notes of its own on the lamp"),
    ("speech", "reads everything the lamp says out loud"),
    // The volume alone, never a sound (#8610): a trigger's skill may hold
    // it and still tell only through the lamp's told answer.
    ("volume", "changes the speaker's volume"),
];

pub const NEVER: &str = "skills";

pub const NET: (&str, &str) = ("net", "reaches the public internet");

fn known() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    GRANTS.iter().chain(net_on().then_some(&NET))
}

pub fn grant_words(name: &str) -> Option<&'static str> {
    known()
        .find(|(grant, _)| *grant == name)
        .map(|(_, words)| *words)
}

pub fn grant_named(name: &str) -> Option<&'static str> {
    known()
        .find(|(grant, _)| *grant == name)
        .map(|(grant, _)| *grant)
}

pub const HELPER_WAIT: Duration = Duration::from_secs(8);
pub const SERVICE_GRANT_CODES: [&str; 15] = [
    "gmail",
    "google_calendar",
    "google_drive",
    "figma",
    "github",
    "linear",
    "asana",
    "ahrefs",
    "facebook",
    "grokbot",
    "slack",
    "mondaydotcom",
    "hubspot",
    "amplitude",
    "notion",
];

pub fn service_grant(grant: &str) -> Option<(&str, bool)> {
    let (code, write) = grant
        .strip_suffix("-read")
        .map(|code| (code, false))
        .or_else(|| grant.strip_suffix("-write").map(|code| (code, true)))?;
    SERVICE_GRANT_CODES.contains(&code).then_some((code, write))
}
thread_local! {
 static NET_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}
pub fn net_on() -> bool {
    NET_OVERRIDE.with(std::cell::Cell::get).unwrap_or(true)
}
#[cfg(test)]
pub fn set_net_here(on: Option<bool>) {
    NET_OVERRIDE.with(|slot| slot.set(on));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agreement {
    /// A yes for exactly that folder and those grants.
    Agreed,
    /// No yes of that name.
    Waiting,
    /// A yes of that name, for other bytes or other grants.
    Changed,
}
fn request(control: &Path, body: &Value, within: Duration) -> Result<Value, String> {
    let answer = pai_schedule::client::exchange(control, body, Instant::now() + within).map_err(
        |error| match error.kind {
            pai_schedule::client::ErrorKind::Timeout => "pai-control didn't answer in time",
            _ => "pai-control couldn't be reached",
        },
    )?;
    if let Some(why) = answer["error"].as_str() {
        return Err(why.to_owned());
    }
    Ok(answer)
}
pub fn agreed_by(
    control: &Path,
    name: &str,
    sha256: &str,
    grants: &[String],
    within: Duration,
) -> Result<Agreement, String> {
    let answer = request(
        control,
        &json!({CHECK:{"name":name,"sha256":sha256,"grants":grants}}),
        within,
    )?;
    match answer["agreed"].as_bool() {
        Some(true) => Ok(Agreement::Agreed),
        Some(false) if answer["why"] == "changed" => Ok(Agreement::Changed),
        Some(false) => Ok(Agreement::Waiting),
        None => Err("pai-control's answer can't be read".into()),
    }
}
pub fn forget_by(control: &Path, name: &str) -> Result<(), String> {
    request(control, &json!({FORGET:name}), HELPER_WAIT).map(drop)
}
