//! A skill started by a trigger may report through the lamp’s answer.
//! Preserve the package checks on both Store and kit input.
pub const SPEAKS_ON_ITS_OWN: &str =
    "its code would speak on its own when a time, an event or a repeat starts it";

const HAND_TOPICS: [&str; 3] = [
    pai_msgs::TouchEvent::TOPIC,
    pai_msgs::HeadPet::TOPIC,
    pai_msgs::ControlGesture::TOPIC,
];

fn started_by_a_hand_alone(trigger: &toml::Value) -> bool {
    let on_a_hand = |trigger: &toml::Value| {
        trigger
            .get("topic")
            .and_then(toml::Value::as_str)
            .is_some_and(|topic| HAND_TOPICS.contains(&topic))
    };
    match trigger {
        toml::Value::Array(triggers) => !triggers.is_empty() && triggers.iter().all(on_a_hand),
        trigger => on_a_hand(trigger),
    }
}

/// A triggered program must send its result through the lamp. A
/// declarative line has no code or speaker access of its own.
fn speaks_on_its_own(table: &toml::Table) -> bool {
    let Some(trigger) = table.get("trigger") else {
        return false;
    };
    if started_by_a_hand_alone(trigger) {
        return false;
    }
    let Some(steps) = table.get("do").and_then(toml::Value::as_array) else {
        return false;
    };
    let speaking = table
        .get("grants")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str)
        .any(|grant| matches!(grant, "speak" | "speaker"));
    steps.iter().any(|step| {
        step.get("run").is_some_and(toml::Value::is_str) || (speaking && step.get("task").is_some())
    })
}

pub const TOLD_ONLY_SHAPE: &str = "a skill a time, an event or a repeat starts (any [trigger] but a touch or a press) \
         tells the person only through the lamp's told answer, said when they are there. Make its [[do]] a task step \
         (task = { task, run }), never a run step; take speak and speaker out of its grants \
         (volume alone sets the volume); have its scripts print what they found and never call \
         lamp.say, lamp.sound, the speaker or control.sock; and end the agent's answer with the \
         short spoken summary, never a dash.";

pub(super) fn check(text: &str) -> Result<(), String> {
    let table = toml::from_str::<toml::Table>(text).map_err(|error| error.to_string())?;
    if speaks_on_its_own(&table) {
        return Err(format!("{SPEAKS_ON_ITS_OWN}: {TOLD_ONLY_SHAPE}"));
    }
    Ok(())
}
