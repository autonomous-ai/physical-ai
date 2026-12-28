//! The private result of a change. Only the store owner sees both sides of
//! a replacement. The public end carries the effect alone.
use super::*;
use crate::{
    protocol::refusal,
    tools::{Ask, MAX_RESULT_BYTES, effect},
};
use pai_msgs::Effect;
use std::cell::RefCell;

impl<P: Persistence> Engine<P> {
    pub(crate) fn answer_tool(&mut self, ask: &Ask, now: &ClockSample) -> Value {
        let caller = ask.changing_for();
        let asker = caller.filter(|c| !c.everyone).map(|c| &c.asker);
        let mut was = None;
        let store = RefCell::new((&mut *self, &mut was));
        let mut reply = ask.answer(&|request| {
            let mut owner = store.borrow_mut();
            let (engine, before) = &mut *owner;
            // A move sets its replacement first and then cancels the old id.
            if caller.is_some()
                && let Request::Cancel { id, .. }
                | Request::Skip { id, .. }
                | Request::Snooze { id, .. } = request
            {
                **before = engine
                    .visible_item(*id, asker, now)
                    .map(|item| engine.describe(item, now));
            }
            let first = if matches!(request, Request::Set { .. }) && now.wall_trusted {
                ask.replaced_timer()
                    .and_then(|id| engine.visible_item(id, asker, now))
                    .filter(|item| item.is_from_now() && !item.guessed)
                    .map(|item| item.first_set_unix_ms.unwrap_or(item.created_unix_ms))
            } else {
                None
            };
            engine
                .read_replacing(
                    request.clone(),
                    now,
                    matches!(request, Request::ListSet { .. }),
                    first,
                )
                .unwrap_or_else(|error| refusal(error.code, error.message))
        });
        if caller.is_some() && reply["ok"] == true {
            let result = &mut reply["result"];
            if let Some(done) = effect(result) {
                let after = match done {
                    Effect::Nothing => was.clone(),
                    _ if result["cancelled"] == true => None,
                    _ => result["id"]
                        .as_u64()
                        .and_then(|id| self.visible_item(id, asker, now))
                        .map(|item| self.describe(item, now)),
                };
                if done == Effect::Already {
                    was = after.clone();
                }
                receipt(result, done, was, after);
            }
        }
        reply
    }

    fn visible_item(&self, id: u64, asker: Option<&Asker>, now: &ClockSample) -> Option<&Item> {
        find_for(&self.state, id, asker)
            .ok()
            .map(|i| &self.state.items[i])
            .or_else(|| {
                self.state
                    .said
                    .iter()
                    .rev()
                    .find(|s| s.id == id && s.again_at(now) && s.visible(asker))
                    .and_then(|s| s.again.as_deref())
            })
            .filter(|item| item.text.spoken())
    }

    fn describe(&self, item: &Item, now: &ClockSample) -> Description {
        let kind = if item.timer() { "timer" } else { "reminder" };
        let mut facts = Vec::new();
        if item.is_from_now() {
            facts.push(duration(
                item.deadline.unix_ms.saturating_sub(item.created_unix_ms),
            ));
            if let Ok(Some(left)) = time::remaining_ms(item.effective(), now) {
                facts.push(format!("{} left", duration(left.max(0))));
            }
        }
        if let Some(repeat) = &item.series().repeat {
            facts.push(repeats(repeat));
        }
        if now.wall_trusted && !item.guessed && !item.snooze_guessed {
            let local = |at| {
                time::set_at(at, now, &self.zone)
                    .ok()
                    .map(|(stamp, _)| civil(&stamp))
            };
            if let Some(first) = item.first_set_unix_ms.and_then(local) {
                facts.push(format!("first set {first}"));
            }
            if let Some(at) = local(item.created_unix_ms) {
                let verb = if item.first_set_unix_ms.is_some() {
                    "changed"
                } else {
                    "set"
                };
                facts.push(format!("{verb} {at}"));
            }
            // Of a timer its length and what is left of it say when, and of one put off how long it is until then. The
            // list of what is still to come has the time.
            if !item.is_from_now() && item.snooze.is_none() {
                facts.push(format!("due {}", civil(&Self::shown(item, now).local)));
            }
        }
        if item.snooze.is_some() {
            let left = time::remaining_ms(item.effective(), now).ok().flatten();
            facts.push(match left.filter(|_| !item.is_from_now()) {
                Some(left) => format!("snoozed, {} left", duration(left.max(0))),
                None => "snoozed".to_owned(),
            });
        }
        if !item.skipped.is_empty() {
            let days = item
                .skipped
                .iter()
                .map(|s| match &s.time {
                    Some(t) => format!("{} at {t}", s.from),
                    None if s.from == s.through => s.from.clone(),
                    None => format!("{} through {}", s.from, s.through),
                })
                .collect::<Vec<_>>();
            facts.push(format!("skipping {}", days.join(", ")));
        }
        Description {
            thing: format!("the {kind} {} (id {})", json!(item.text.label()), item.id),
            state: facts.join(", "),
        }
    }
}

#[derive(Clone)]
struct Description {
    thing: String,
    state: String,
}

fn civil(local: &str) -> String {
    local.get(..19).unwrap_or(local).replace('T', " ")
}

fn duration(ms: i64) -> String {
    let seconds = ms / 1000;
    match (seconds / 60, seconds % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
    }
}

fn repeats(repeat: &time::Repeat) -> String {
    use time::Repeat::*;
    match repeat {
        Daily { time, .. } => format!("daily at {time}"),
        Weekdays { time, .. } => format!("weekdays at {time}"),
        Weekly { time, weekday, .. } => format!("every {weekday:?} at {time}"),
        Days { time, days, .. } => format!(
            "{} at {time}",
            days.iter()
                .map(|d| format!("{d:?}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Every {
            minutes,
            from: Some(from),
            to: Some(to),
            ..
        } => format!("every {minutes} min from {from} to {to}"),
        Every { minutes, .. } => format!("every {minutes} min"),
    }
}

fn receipt(
    result: &mut Value,
    done: Effect,
    before: Option<Description>,
    after: Option<Description>,
) {
    result["effect"] = json!(done);
    if let Some(item) = after.as_ref().or(before.as_ref()) {
        result["thing"] = json!(item.thing);
        let old = before.as_ref().map_or("none".to_owned(), |b| {
            if b.thing == item.thing {
                b.state.clone()
            } else {
                format!("{}: {}", b.thing, b.state)
            }
        });
        result["was"] = json!(old);
        result["now"] = json!(after.map_or("cancelled".to_owned(), |a| a.state));
    }
    // Optional history must never turn a committed receipt into a failure.
    if result.to_string().len() > MAX_RESULT_BYTES
        && let Some(fields) = result.as_object_mut()
    {
        fields.remove("was");
        fields.remove("now");
        fields.remove("thing");
        if result.to_string().len() > MAX_RESULT_BYTES {
            result.as_object_mut().unwrap().remove("effect");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_original_setting_and_latest_change_survive_reopening_the_store() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("store");
        let mut now = ClockSample {
            unix_ms: 1_791_964_800_000,
            boot_ms: 1_000,
            boot_id: "test-boot".into(),
            wall_trusted: true,
        };
        let first = now.unix_ms;
        let open = |at: &ClockSample| {
            Engine::open(Store::open(&path).unwrap(), "Etc/UTC", at, &"ab".repeat(16)).unwrap()
        };
        let call = |name: &str, args: Value| {
            Ask::of(
                &json!({"op":"call", "name":name, "args":args, "caller":{"asker":{"owner":true}}}),
            )
            .unwrap()
        };
        let mut engine = open(&now);
        let set = call("set_timer", json!({"text":"Tea","seconds":300}));
        assert_eq!(engine.answer_tool(&set, &now)["ok"], true);
        assert!(engine.next().items[0].first_set_unix_ms.is_none());
        for id in 1..=2 {
            now.unix_ms += 60_000;
            now.boot_ms += 60_000;
            let change = call("change_timer", json!({"id":id,"more_seconds":60}));
            assert_eq!(
                engine.answer_tool(&change, &now)["result"]["effect"],
                "changed"
            );
            drop(engine);
            engine = open(&now);
            let next = engine.next();
            next.check().unwrap();
            assert_eq!(next.items.len(), 1);
            let timer = &next.items[0];
            assert_eq!(timer.first_set_unix_ms, Some(first));
            assert_eq!(timer.set_unix_ms, now.unix_ms);
            assert_eq!(timer.due_unix_ms, now.unix_ms + 300_000);
        }
    }
}
