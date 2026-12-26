//! Read the enabled pages on the skills owner's change signal. The
//! schedule's store and its callers never wait for this private call.
use crate::{
    engine::{Engine, Persistence},
    runtime::CLIENT_DEADLINE,
    time::{self, ClockSample},
};
use pai_bus::Bus;
use pai_msgs::{SkillTime, SkillsBriefReply, SkillsBriefRequest as Brief, SkillsChanged};
use std::{
    collections::BTreeMap,
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

type Times = BTreeMap<String, SkillTime>;
type Latest = Arc<Mutex<Option<Arc<Times>>>>;

#[derive(Default)]
pub(crate) struct Pages {
    latest: Latest,
    applied: Option<Arc<Times>>,
    revision: u64,
}

impl Pages {
    pub(crate) fn watch(bus: &Bus, stop: Arc<AtomicBool>) -> io::Result<Self> {
        let (topic, kind) = (SkillsChanged::TOPIC, SkillsChanged::TYPE);
        #[cfg(all(target_os = "linux", not(test)))]
        let mut changed = bus.subscribe_from(topic, "schedule", kind, SkillsChanged::WRITERS)?;
        #[cfg(not(all(target_os = "linux", not(test))))]
        let mut changed = bus.subscribe_typed(topic, "schedule", kind)?;
        let mut client = pai_ipc::private_call::client(
            bus,
            Brief::SERVICE,
            Brief::STEM,
            "schedule",
            SkillsChanged::WRITERS,
        )?;
        let this = Self::default();
        let latest = this.latest.clone();
        thread::Builder::new()
            .name("schedule-skills".into())
            .spawn(move || {
                let mut seen: Option<(SkillsChanged, Arc<Times>)> = None;
                let mut sequence = 0u64;
                while !stop.load(Ordering::Acquire) {
                    let mark = match changed.recv(SkillsChanged::EVERY) {
                        Ok(Some(message)) => message
                            .parse::<SkillsChanged>()
                            .ok()
                            .filter(|m| m.check().is_ok()),
                        Ok(None) => None,
                        Err(_) => {
                            if let Ok(mut l) = latest.lock() {
                                *l = None;
                            }
                            break;
                        }
                    };
                    // A missed heartbeat suspends starts. The next heartbeat
                    // of the same run and revision confirms the same list.
                    if let Ok(mut slot) = latest.lock() {
                        if let Some((previous, times)) = &seen
                            && Some(previous) == mark.as_ref()
                        {
                            *slot = Some(times.clone());
                            continue;
                        }
                        *slot = None;
                    }
                    let Some(mark) = mark else { continue };
                    seen = None;
                    sequence = sequence.wrapping_add(1);
                    let id = format!("pages-{}-{sequence}", pai_bus::monotonic_us());
                    let body = serde_json::json!({"all":true,"skill":""});
                    if let Some(times) = client
                        .call(&id, &body, CLIENT_DEADLINE)
                        .ok()
                        .and_then(times)
                        && let Ok(mut l) = latest.lock()
                    {
                        let times = Arc::new(times);
                        *l = Some(times.clone());
                        seen = Some((mark, times));
                    }
                }
            })?;
        Ok(this)
    }

    pub(crate) fn apply<P: Persistence>(
        &mut self,
        e: &mut Engine<P>,
        now: &ClockSample,
    ) -> io::Result<()> {
        let current = self
            .latest
            .lock()
            .ok()
            .and_then(|l| l.clone())
            .filter(|_| now.wall_trusted);
        let same = match (&current, &self.applied) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same || self.revision != e.revision() {
            e.installed(current.as_deref(), now)
                .map_err(io::Error::other)?;
            self.applied = current;
            self.revision = e.revision();
        }
        Ok(())
    }
}

fn times(body: serde_json::Value) -> Option<Times> {
    // A failed or incomplete answer must not mean "all switched off".
    if body.get("brief").is_none() && body.get("skills").is_none() {
        return None;
    }
    let list: SkillsBriefReply = serde_json::from_value(body).ok()?;
    list.check().ok()?;
    let mut times = Times::new();
    for skill in list.skills {
        if let Some(schedule) = skill.schedule {
            time::skill_when(&schedule).ok()?;
            if times.insert(skill.skill, schedule).is_some() {
                return None;
            }
        }
    }
    Some(times)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn installed_page_an_empty_list_and_an_unreadable_list_are_distinct() {
        let timed = json!({"skill":"agenda","page":true,"does":"Read a calendar.",
            "schedule":{"kind":"weekly","weekday":"monday","time":"08:30"}});
        let read = |row| times(json!({"brief":null,"skills":[row]}));
        assert!(read(timed.clone()).unwrap().contains_key("agenda"));
        let mut off = timed.clone();
        off["turned"] = json!("off");
        assert!(read(off).is_none());
        let mut bad = timed;
        bad["schedule"]["weekday"] = json!("noday");
        assert!(read(bad).is_none());
        assert!(times(json!({"error":"busy"})).is_none());
        assert_eq!(times(json!({"brief":null})), Some(Times::new()));
    }
    #[test]
    fn installed_page_follows_the_skills_owner_over_the_private_bus() {
        use pai_bus::service::{Caller, Server, Writer};
        use std::time::{Duration, Instant};
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let mut service = Server::bind_private_for_test(
            &bus,
            Brief::SERVICE,
            Brief::STEM,
            "skills",
            &[Writer::new("pai-schedule.service", "root")],
            Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some("pai-schedule.service".into()),
            },
        )
        .unwrap();
        let mut writer = bus
            .publisher_declared(
                SkillsChanged::TOPIC,
                &SkillsChanged::declaration(),
                "skills",
            )
            .unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let watcher = Pages::watch(&bus, stop.clone()).unwrap();
        let wait = Duration::from_secs(5);
        for n in 1..=2 {
            let at_us = pai_bus::monotonic_us();
            let mark = SkillsChanged {
                run: "run1".into(),
                n,
                at_us,
            };
            mark.check().unwrap();
            writer.publish_json(at_us, &mark).unwrap();
            let call = service.recv(wait).unwrap().unwrap();
            assert_eq!(call.body["all"], true);
            let row = json!({"skill":"agenda","page":true,"does":"Read the calendar.",
                "schedule":{"kind":"daily","time":"08:30"}});
            let list = if n == 1 {
                json!({"skills":[row]})
            } else {
                json!({"brief":null})
            };
            service.reply(call, Ok(list)).unwrap();
            let until = Instant::now() + wait;
            while watcher
                .latest
                .lock()
                .unwrap()
                .as_ref()
                .is_none_or(|t| t.contains_key("agenda") != (n == 1))
            {
                assert!(Instant::now() < until);
                thread::sleep(Duration::from_millis(5));
            }
            if n == 1 {
                // No heartbeat. The list is suspended, not withdrawn.
                while watcher.latest.lock().unwrap().is_some() {
                    assert!(Instant::now() < until);
                    thread::sleep(Duration::from_millis(5));
                }
                writer.publish_json(pai_bus::monotonic_us(), &mark).unwrap();
                while watcher.latest.lock().unwrap().is_none() {
                    assert!(Instant::now() < until);
                    assert!(service.recv(Duration::from_millis(5)).unwrap().is_none());
                }
            }
        }
        stop.store(true, Ordering::Release);
    }
}
