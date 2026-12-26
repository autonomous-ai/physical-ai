//! Validate the persisted one-task form of older file uploads. This is a
//! reader, never a grant inference engine or a second way to install a page.
use std::collections::BTreeSet;
use toml::Value;
pub const ENVIRONMENT: &str = "PAI_UPLOAD_TO_AGENT";

pub const MARK: &str = "agent: file";

pub const INSTRUCTIONS: &str = "scripts/SKILL.md";

pub const FROM: &str = "a file added in the app";

pub fn is_agent_card(card: &str) -> bool {
    card.lines().any(|line| line.trim() == MARK)
}
thread_local! {
 static UPLOAD_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}
pub fn upload_on() -> bool {
    UPLOAD_OVERRIDE
        .with(std::cell::Cell::get)
        .unwrap_or_else(|| pai_env::var(ENVIRONMENT).as_deref() == Ok("on"))
}
#[cfg(test)]
pub fn set_upload_here(on: Option<bool>) {
    UPLOAD_OVERRIDE.with(|slot| slot.set(on));
}

fn unique(items: &Value, limit: usize, valid: impl Fn(&str) -> bool) -> bool {
    let Some(items) = items.as_array() else {
        return false;
    };
    let mut seen = BTreeSet::new();
    items.len() <= limit
        && items.iter().all(|v| {
            v.as_str()
                .is_some_and(|name| seen.insert(name) && valid(name))
        })
}
pub fn accepts(text: &str, services: bool) -> bool {
    let Ok(table) = toml::from_str::<toml::Table>(text) else {
        return false;
    };
    if table.keys().any(|key| {
        !matches!(
            key.as_str(),
            "kind" | "version" | "needs" | "tool" | "grants" | "secrets" | "do" | "asks"
        )
    }) || table.get("kind").and_then(Value::as_str) != Some("installable")
        || !table.get("tool").is_some_and(Value::is_str)
    {
        return false;
    }
    let Some([step]) = table.get("do").and_then(Value::as_array).map(Vec::as_slice) else {
        return false;
    };
    let Some(task) = step
        .as_table()
        .filter(|s| s.len() == 1)
        .and_then(|s| s.get("task"))
        .and_then(Value::as_table)
    else {
        return false;
    };
    if task.get("run").and_then(Value::as_str) != Some(INSTRUCTIONS)
        || task.keys().any(|key| key != "task" && key != "run")
    {
        return false;
    }
    if let Some(grants) = table.get("grants")
        && !unique(grants, usize::MAX, |g| {
            matches!(g, "light" | "speak" | "sound" | "camera")
                || (g == "net" && crate::grants::net_on())
                || (services && crate::grants::service_grant(g).is_some())
        })
    {
        return false;
    }
    if let Some(keys) = table.get("secrets")
        && !unique(
            keys,
            pai_services::skill_secrets::MOST_NAMES,
            pai_services::skill_secrets::name_ok,
        )
    {
        return false;
    }
    if let Some(asks) = table.get("asks") {
        let Ok(asks) = asks.clone().try_into::<Vec<String>>() else {
            return false;
        };
        return crate::installed::asks_on()
            && !asks.is_empty()
            && asks.len() <= 8
            && crate::checked_asks(&asks, true, false).is_ok();
    }
    true
}
