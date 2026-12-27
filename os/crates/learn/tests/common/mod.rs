//! A busy room with a new line each second, even after the conversation ends.
use pai_msgs::WorldView;
use serde_json::json;

pub fn world(now: u64, n: u64, talking: bool) -> WorldView {
    let view = json!({
        "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
        "conversation_open": talking, "someone_talking": true,
        "talking_to": "unknown", "voices_recent": 1, "window_left_ms": 0,
        "tasks_running": 0, "privacy": "open", "muted": false, "quiet_hours": false,
        "room": "busy", "at_ms": now / 1000, "seq": n,
        "happened": {"n": n, "entries": [
            {"n": n, "kind": "heard", "at_us": now, "since_us": now, "ref": format!("line-{n}"),
             "heard": {"words": "Today's sports news", "faced": false}}
        ]}
    });
    let view = serde_json::from_value::<WorldView>(view).unwrap();
    view.check().unwrap();
    view
}
