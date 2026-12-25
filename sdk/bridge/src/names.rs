//! The names the lamp's own parts show light under (`app`, `agent:7` and their like) are refused to a
//! computer's program, and a released program may call itself any of them. Such a source goes on
//! under the bridge's own prefix, and is told back to every client without it, so that the program
//! holds, gives back and hears of its light under the name it chose.
use serde_json::Value;

/// How a source the bridge passes on under another name begins.
const UNDER: &str = "kit:";
/// The topics on which a source is told back.
const TOLD: [&str; 3] = ["light/show", "light/reached", "light/outranked"];

/// The name `source` is asked under: its own, unless it is one of the lamp's or looks like one the
/// bridge passed on.
pub(crate) fn under(source: &str) -> String {
    let taken = matches!(source, "app" | "pai-act" | "pai-light" | "expression")
        || ["agent:", "expression-", UNDER]
            .iter()
            .any(|begins| source.starts_with(begins));
    match taken {
        true => format!("{UNDER}{source}"),
        false => source.to_owned(),
    }
}

/// Whether what `topic` says names sources ([`told`]).
pub(crate) fn tells(topic: &str) -> bool {
    TOLD.contains(&topic)
}

/// A message of such a topic with every source under its program's own name.
pub(crate) fn told(payload: &mut Vec<u8>) {
    let Ok(mut message) = serde_json::from_slice::<Value>(payload) else {
        return;
    };
    if back(&mut message) {
        *payload = message.to_string().into_bytes();
    }
}

fn back(value: &mut Value) -> bool {
    let mut changed = false;
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                let named = matches!(key.as_str(), "source" | "by");
                match value.as_str().and_then(|name| name.strip_prefix(UNDER)) {
                    Some(name) if named => {
                        *value = Value::from(name);
                        changed = true;
                    }
                    _ => changed |= back(value),
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                changed |= back(value);
            }
        }
        _ => {}
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_name_of_the_lamps_goes_on_under_the_bridges_and_is_told_back_as_it_was() {
        assert_eq!(under("skill:mine"), "skill:mine");
        assert_eq!(under("mine"), "mine");
        for own in [
            "app",
            "agent:7",
            "expression",
            "expression-glow",
            "pai-act",
            "kit:x",
        ] {
            let passed = under(own);
            assert_eq!(passed, format!("kit:{own}"));
            let said = json!({"request": {"claim": {"source": passed}}, "by": passed});
            let mut payload = said.to_string().into_bytes();
            told(&mut payload);
            let said: Value = serde_json::from_slice(&payload).unwrap();
            assert_eq!(
                said,
                json!({"request": {"claim": {"source": own}}, "by": own})
            );
        }
    }
}
