//! What the lamp knows of its world, in words, for whoever asks a model (`docs/world-text.md`): each fact is said here
//! and nowhere else, so that both minds and every question of theirs are told the same.
//!
//! It judges nothing and asks nobody: a `world/state` goes in, and the time it is told at.
pub mod facts;
pub mod now;
pub mod sign;
pub mod text;

use pai_msgs::status::ago;
use serde_json::Value;
use std::time::Duration;

/// The light that shows at rest, in `world/state`'s words for it (`self.light`). None when it
/// says none, or a colour or a level there isn't.
pub fn light_of(world: &Value) -> Option<pai_msgs::WorldLight> {
    let light: pai_msgs::WorldLight =
        serde_json::from_value(world["self"]["light"].clone()).ok()?;
    light.light.check().ok()?;
    Some(light)
}

/// What the light shows now, whose it is and since when, as both models are told it.
pub fn light_now(light: &pai_msgs::WorldLight, now_us: u64) -> String {
    use pai_msgs::LightOwner;
    let mut shows = if light.light.on {
        let (light, most) = (&light.light, pai_msgs::Light::BRIGHTEST);
        format!("{} at level {} of {most}", light.colour, light.level)
    } else {
        "off".to_owned()
    };
    if let Some(kind) = light.pattern
        && let Ok(Value::String(kind)) = serde_json::to_value(kind)
    {
        shows.push_str(&format!(", {kind}"));
    }
    let whose = match (light.whose, &light.skill) {
        (LightOwner::Person, _) => "the person's own light".to_owned(),
        // Told as its own, the thinking takes it back at the next "sorry" in the room.
        (LightOwner::Lamp, _) if light.asked_by.is_some() => {
            "the light a person asked you for".to_owned()
        }
        (LightOwner::Lamp, _) => "the light you asked for".to_owned(),
        (LightOwner::Mood, _) => "your mood's glow".to_owned(),
        (LightOwner::Skill, Some(skill)) => format!("the light of the skill {skill}"),
        (LightOwner::Skill, None) => "a skill's light".to_owned(),
        (LightOwner::Computer, _) => "the light a paired computer asked for".to_owned(),
        (LightOwner::App, _) => "the light the app is showing".to_owned(),
        (LightOwner::Part, _) => "a light another part of you asked for".to_owned(),
    };
    let since = light.since_us.map_or_else(
        || "since before you started".to_owned(),
        |since| {
            let since = Duration::from_micros(now_us.saturating_sub(since));
            format!("since {}", ago(since))
        },
    );
    format!("Your light now: {shows}, {whose}, {since}.")
}

/// With no face in view: the last one, and the last words and touch, each with how long ago
/// (contract 0.123). [`now::Now`] says when it is told. Never that nobody is here: a camera that is
/// closed, or a person out of its sight, looks the same. `None` with a face in view, or with
/// nothing known.
pub fn unseen(world: &Value) -> Option<String> {
    let mut text = not_seen(world)?;
    if let Some(touch) = world["touch"]["ms_ago"].as_u64() {
        let touch = ago(Duration::from_millis(touch));
        text.push_str(&format!(" Someone last touched you {touch}."));
    }
    Some(text)
}

/// The same without the touch.
pub fn not_seen(world: &Value) -> Option<String> {
    let in_view = match world["people_in_view"].as_u64() {
        Some(faces) => faces > 0,
        None => world["here"]["someone"] != false,
    };
    if in_view {
        return None;
    }
    let past = |ms: &Value| ms.as_u64().map(|ms| ago(Duration::from_millis(ms)));
    let mut text = match (
        past(&world["seen"]["face_ms_ago"]),
        world["watching_s"].as_u64(),
    ) {
        (Some(face), _) => format!("You see no face now. The last one you saw was {face}."),
        (None, Some(watching)) => format!(
            "You have seen no face since you began to watch, {}.",
            ago(Duration::from_secs(watching))
        ),
        (None, None) => return None,
    };
    if let Some(spoke) = past(&world["heard"]["spoke_ms_ago"]) {
        text.push_str(&format!(" Someone last spoke here {spoke}."));
    }
    Some(text)
}
