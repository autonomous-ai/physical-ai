// Exercise the shipped switch and service-read engines with invented input.
// No service or hardware is contacted. This test does not judge model choices.
use pai_msgs::{SkillTurn as Switch, SkillsTurnRequest};
use pai_skills::{
    Call, Engine, load,
    service_read::{Room, Seen, run},
};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

const NAMES: [&str; 5] = [
    "mail",
    "calendar",
    "morning-mail",
    "morning-agenda",
    "tomorrows-plan",
];

fn lamp() -> Engine {
    let skills = NAMES.map(|name| {
        let page = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../skills")
            .join(name);
        let skill = load(&page).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(skill.enabled, "{name}");
        skill
    });
    let mut engine = Engine::new(skills.into());
    engine.clock(420, 0, 1_798_335_000_000);
    engine
}

#[test]
fn each_person_can_turn_their_skills_off_and_on() {
    for skill in NAMES {
        let folder = tempfile::tempdir().unwrap();
        let mut e = lamp();
        e.keep_off_in(folder.path()).unwrap();
        let ask = |to| SkillsTurnRequest {
            skills: vec![skill.to_owned()],
            to,
        };
        let mut before = Switch::On;
        for (index, to) in [
            Switch::OffUntilTomorrow,
            Switch::On,
            Switch::Off,
            Switch::On,
        ]
        .into_iter()
        .enumerate()
        {
            let at = (index as u64 + 1) * 10_000_000;
            let result = e.turn(&ask(Some(to)), at).unwrap();
            assert_eq!(result.skills[skill], to);
            assert_eq!(result.changes[0].was, before);
            assert_eq!(result.changes[0].now, to);
            e.reread_off();
            assert_eq!(
                e.turn(&ask(None), at + 3_000_000).unwrap().skills[skill],
                to
            );
            if to != Switch::OffUntilTomorrow {
                let mut reboot = lamp();
                reboot.keep_off_in(folder.path()).unwrap();
                assert_eq!(reboot.turned(skill, 100), to);
            }
            assert!(
                NAMES
                    .iter()
                    .all(|other| *other == skill || e.turned(other, at) == Switch::On)
            );
            before = to;
        }
        let page = e.skills().iter().find(|s| s.name == skill).unwrap();
        eprintln!("SWITCH {skill}: {}", page.description);
    }
}

#[derive(Default)]
struct Desk {
    ms: u64,
    calls: Vec<Value>,
    lines: Vec<String>,
    guest: bool,
    entering: bool,
    items: Vec<Value>,
}
impl Room for Desk {
    fn seen(&mut self) -> Seen {
        Seen {
            owner_known: true,
            owner_in_view: true,
            private_room: true,
            faces: Some(if self.guest || self.entering && !self.lines.is_empty() {
                2
            } else {
                1
            }),
            heard_ago: None,
            private: None,
            paused: false,
            quiet: false,
        }
    }
    fn now_ms(&mut self) -> u64 {
        self.ms
    }
    fn wait(&mut self, d: Duration) {
        self.ms += d.as_millis() as u64;
    }
    fn local(&mut self) -> Option<(u64, i32)> {
        Some((1_798_335_000_000, 420))
    }
    fn read(&mut self, q: &Value) -> Result<Value, String> {
        self.calls.push(q.clone());
        Ok(json!({"quoted":self.items}))
    }
    fn say(&mut self, text: &str) -> Result<(), String> {
        self.lines.push(text.to_owned());
        Ok(())
    }
}

#[test]
fn reads_only_the_expected_fields_and_stops_for_company() {
    for name in &NAMES[2..] {
        let mut e = lamp();
        let plan = e.run_now(name, 50_000_000).unwrap();
        let [Call::ServiceRead(step)] = &plan.calls[..] else {
            panic!("{name}: expected one read")
        };
        let mail = *name == "morning-mail";
        for i in 0..10 {
            let n = i % 6;
            let items=(0..n).map(|j| if mail {
                json!({"from":format!("Mia {i} <mia@example.test>"),"subject":format!("Blue {j}"),"snippet":"Private walnut"})
            } else {
                json!({"summary":format!("Blue {j}"),"start":{"dateTime":format!("2026-12-27T1{j}:30:00+07:00")},"description":"Private walnut","location":"Private walnut"})
            }).collect();
            let mut d = Desk {
                items,
                ..Default::default()
            };
            let status = run(step, &mut d).0;
            assert_eq!(d.calls.len(), 1);
            assert_eq!(d.lines.len(), n + 1);
            assert_eq!(status, format!("read {n}"));
            if mail {
                assert_eq!(
                    d.calls[0],
                    json!({"service":"gmail","what":"recent","count":5})
                );
            } else {
                let date = if *name == "tomorrows-plan" {
                    "2026-12-27T17:00:00Z"
                } else {
                    "2026-12-26T17:00:00Z"
                };
                assert!(
                    d.calls[0]["from"].as_str().unwrap().starts_with(date),
                    "{:?}",
                    d.calls
                );
            }
            for (j, line) in d.lines[1..].iter().enumerate() {
                assert!(line.contains(&format!("Blue {j}")));
                assert!(line.contains(&if mail {
                    format!("Mia {i}")
                } else {
                    format!("1{j}:30")
                }));
            }
            assert!(!d.lines.join(" ").contains("walnut"));
            eprintln!("READ {name} {i} {}", json!(d.lines));
        }
        let mut busy = Desk {
            guest: true,
            ..Default::default()
        };
        let _ = run(step, &mut busy);
        assert!(busy.calls.is_empty() && busy.lines.is_empty());
        let mut entering = Desk {
            entering: true,
            items: vec![
                json!({"from":"Mia","summary":"Private walnut","subject":"Private walnut"}),
            ],
            ..Default::default()
        };
        let _ = run(step, &mut entering);
        assert_eq!(entering.lines.len(), 2);
        assert_eq!(entering.lines[1], "I'll tell you the rest later.");
    }
}
