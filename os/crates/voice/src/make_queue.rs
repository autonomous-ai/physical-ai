//! What is said of a voice make that runs with no turn of its own: a remake
//! after a change (`second_provider::worker::run_remade`), its line said
//! through the say service.
use serde_json::Value;

/// A make off its turn's work: the make itself, with no turn and no scope (the
/// turn that asked for it is over).
pub(crate) type Work = Box<dyn FnOnce() -> crate::tools::ToolAnswer + Send>;

/// The one line said of a make off its turn, `label`, that failed with no line
/// of its own: its answer's `error`, the reason the model would have been
/// told, said as "I couldn't make the gold one: …". None for an answer
/// with no error (made, or a core skill turned on: [`line_to_say`]).
pub fn failed_line(label: &str, told: &Value) -> Option<String> {
    let why = told["error"].as_str()?.trim();
    let why = why.strip_prefix("nothing was made:").unwrap_or(why).trim();
    let why = why.trim_end_matches(['.', '!']).trim();
    if why.is_empty() {
        return None;
    }
    let mut chars = why.chars();
    let first = chars.next()?;
    let why = if why.starts_with("I ") {
        why.to_owned()
    } else {
        first.to_lowercase().chain(chars).collect()
    };
    let label = if label.is_empty() { "that" } else { label };
    Some(format!("I couldn't make {label}: {why}."))
}

/// The line a make off its turn's answer gives the model to say word for word
/// when it made nothing of its own to say (a turned-off core skill that
/// already does it turned on, #7763: "Say only this line, once, …: \"…\""):
/// with no turn to say it in, the queue's thread says it. None for any
/// other answer.
pub fn line_to_say(told: &Value) -> Option<String> {
    let next = told["next"].as_str()?;
    let rest = next.strip_prefix("Say only this line")?;
    let open = rest.find('"')?;
    let close = rest.rfind('"')?;
    let line = rest.get(open + 1..close)?.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A make off its turn that turned on a core skill already doing it (#7763)
    /// has the line its answer gives to say; any other answer has none.
    #[test]
    fn a_waiting_makes_core_turn_on_line_is_read_from_its_answer() {
        let told = json!({
            "turned_on": "weather",
            "next": "Say only this line, once, in the conversation's language: \"Weather is on now. Say turn off weather to undo it.\" Call nothing."
        });
        assert_eq!(
            line_to_say(&told).as_deref(),
            Some("Weather is on now. Say turn off weather to undo it.")
        );
        for told in [
            json!({"next": "Say plainly, in a few words, that there's nothing to undo. Call nothing now."}),
            json!({"next": "Say only this line: \"\" Call nothing."}),
            json!({"ok": true}),
        ] {
            assert_eq!(line_to_say(&told), None, "{told}");
        }
    }

    /// Each kind of failure with no line of its own gives one line, named
    /// by the make's label; an answer with no error gives none.
    #[test]
    fn a_waiting_makes_failure_is_one_line_by_its_label() {
        for (told, line) in [
            (
                json!({"error": crate::make_no_asks::NOT_ACTED, "next": crate::make_no_asks::NOT_ACTED_NEXT}),
                "I couldn't make gold price: it wasn't clear what to make.",
            ),
            (
                json!({"error": "Say what the skill should do.", "next": "Tell them that in a few words."}),
                "I couldn't make gold price: say what the skill should do.",
            ),
            (
                crate::tools::unavailable(),
                "I couldn't make gold price: that part of me is not running right now, so I could not do it.",
            ),
        ] {
            assert_eq!(
                failed_line("gold price", &told).as_deref(),
                Some(line),
                "{told}"
            );
        }
        assert_eq!(
            failed_line("", &crate::tools::unavailable()).as_deref(),
            Some(
                "I couldn't make that: that part of me is not running right now, so I could not do it."
            )
        );
        for told in [
            json!({"ok": true}),
            json!({"turned_on": "weather"}),
            json!({"error": " "}),
        ] {
            assert_eq!(failed_line("gold price", &told), None, "{told}");
        }
    }
}
