//! Test the historical, word-free projection for recordings made before the split.
use pai_msgs::doctor::TurnRecord;
use serde_json::{Value, json};
/// The event an app holding `turns` is told: the record's version 1 fields
/// ([`TurnRecord::APP_FIELDS`]) and `ev`, no other. The record's epoch and
/// sequence, and the rest of version 2, stay on the lamp (#8830).
pub fn turn_event(record: &TurnRecord) -> Value {
    let mut event = serde_json::to_value(record).unwrap_or_else(|_| json!({}));
    if let Some(fields) = event.as_object_mut() {
        fields.retain(|name, _| TurnRecord::APP_FIELDS.contains(&name.as_str()));
        fields.insert("ev".to_owned(), json!("turns.finished"));
    }
    event
}
