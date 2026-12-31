//! Says what the lamp's other programs say, for `os/tools/ring-check`: one scene at a time, the one named in FILE, until
//! it is stopped.
//!
//!     every_light BUS_ROOT gate|sound|rest FILE
//!
//! The ring takes some facts from one program alone, by the unit the kernel names. So `gate` runs as `pai-gate`, `sound`
//! as `pai-sound`, and `rest` says all else.
use pai_bus::{Bus, Declaration, Kind, Publisher, monotonic_us};
use pai_msgs::{
    ExpressionState, GateSenses, HearingTurn, Light, LightRequest, Online, OutputCaps,
    SpeakerPlayed, TouchState, UpdateStatus, VoiceState,
};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const STEP: Duration = Duration::from_millis(20);

struct Says {
    bus: Bus,
    boot: String,
    by: HashMap<&'static str, Publisher>,
    /// Since this scene began, and since this program did.
    step: u64,
    steps: u64,
    scenes: u64,
    began_ms: u64,
}

fn unix_ms() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default().as_millis() as u64
}

impl Says {
    fn say(
        &mut self,
        topic: &'static str,
        declared: Option<Declaration>,
        source: &str,
        value: impl FnOnce(&str, u64) -> Value,
    ) -> io::Result<()> {
        if !self.by.contains_key(topic) {
            let mut out = match &declared {
                Some(declared) => self.bus.publisher_declared(topic, declared, source)?,
                None => self.bus.publisher(topic, Kind::Latest, source)?,
            };
            if declared.is_none() {
                out.expires_after(Some(Duration::from_millis(500)));
            }
            self.by.insert(topic, out);
        }
        let Some(out) = self.by.get_mut(topic) else {
            return Ok(());
        };
        let now = monotonic_us();
        let value = value(out.boot(), now);
        out.publish_json(now, &value).map(drop)
    }

    fn stamp(&self) -> Value {
        json!({"clock_id": self.boot, "at_us": monotonic_us(), "sequence": self.steps})
    }

    fn gate(&mut self, scene: &str) -> io::Result<()> {
        if !self.step.is_multiple_of(10) {
            return Ok(());
        }
        let senses = match scene {
            "slide" | "slide-blue" => json!({"open": false, "why": "slide"}),
            "asleep-lit" | "asleep-dark" => json!({"open": false, "why": "put_to_sleep"}),
            "muted" => json!({"open": false, "why": "muted"}),
            _ => json!({"open": true}),
        };
        let declared = Some(GateSenses::declaration());
        self.say(GateSenses::TOPIC, declared, "gate", |_, _| senses)
    }

    /// Its voice, half a second loud and half a second soft.
    fn sound(&mut self, scene: &str) -> io::Result<()> {
        if scene != "speaks" {
            return Ok(());
        }
        let step = self.step;
        let level = if (step / 25).is_multiple_of(2) {
            0.9
        } else {
            0.05
        };
        let declared = Some(SpeakerPlayed::declaration());
        self.say(SpeakerPlayed::TOPIC, declared, "sound", |_, now| {
            json!({"of": "a-1", "from": step * 480, "to": (step + 1) * 480, "start_us": now,
                "end_us": now + 20_000, "level": level})
        })
    }

    fn rest(&mut self, scene: &str) -> io::Result<()> {
        let stamp = self.stamp();
        if self.step.is_multiple_of(10) {
            self.each_fifth_of_a_second(scene, &stamp)?;
        }
        // A hand on its head, and a finger on each button.
        let at_us = stamp["at_us"].as_u64().unwrap_or_default();
        let held = |source: &str, us: Option<u64>| {
            let on = us.is_some();
            json!({"source": source, "name": source, "reader_session_id": "r-1", "ready": true, "fault": null,
                "observed_us": stamp["at_us"], "armed": true, "active": on, "contact_id": on.then_some(1),
                "began_us": us.map(|us| at_us - us), "held_us": us, "active_mask": u16::from(on),
                "active_names": if on && source == "head" { json!(["front"]) } else { json!([]) }, "position": null,
                "toward_pad": null, "distance": 0.0, "speed": 0.0})
        };
        let us = self.step * STEP.as_micros() as u64;
        // A press shorter than a look: 40 ms.
        let press = (scene == "press" && self.step < 2).then_some(us);
        let button = (scene == "button-held").then_some(us).or(press);
        let sources = json!([
            held("primary", button),
            held("reset", (scene == "reset-held").then_some(us)),
            held("head", (scene == "hand").then_some(us)),
        ]);
        let touch = json!({"stamp": stamp, "session_id": "s-1", "enabled": true, "sources": sources, "latest": [],
            "event_sequence": 0, "rejected_inputs": 0});
        // One that no reader would take ends this program.
        let fits: TouchState = serde_json::from_value(touch.clone())?;
        fits.check().map_err(io::Error::other)?;
        let declared = Some(TouchState::declaration());
        self.say(TouchState::TOPIC, declared, "controls", |_, _| touch)
    }

    fn each_fifth_of_a_second(&mut self, scene: &str, stamp: &Value) -> io::Result<()> {
        // The light somebody asked for, once.
        let theirs = match scene {
            "slide-blue" => Some(json!({"on": true, "colour": "blue", "level": 3})),
            "green" => Some(json!({"on": true, "colour": "green", "level": 3})),
            "off" => Some(json!({"on": false, "colour": "green", "level": 3})),
            "purple" => Some(json!({"on": true, "colour": "purple", "level": 3})),
            _ => None,
        };
        if let Some(light) = theirs.filter(|_| self.step == 0) {
            let declared = Some(Light::declaration());
            self.say(Light::TOPICS[0], declared, "cloud", |_, _| light)?;
        }
        let voice = match scene {
            "speaks" => "speaking",
            "thinks" => "thinking",
            _ => "resting",
        };
        let declared = Some(VoiceState::declaration());
        self.say(
            VoiceState::TOPIC,
            declared,
            "speak",
            |_, _| json!({"state": voice}),
        )?;
        let boot = self.boot.clone();
        // What `pai-expression` asks for as it is called, and while it thinks.
        let asks = match scene {
            "called" => Some((json!({"on": true, "colour": "green", "level": 4}), None)),
            "thinks" => Some((
                json!({"on": true, "colour": "warm", "level": Light::BRIGHTEST}),
                Some(json!({"kind": "circle", "period_ms": 1_150, "low": 1})),
            )),
            _ => None,
        };
        if let Some((light, pattern)) = asks {
            let declared = Some(LightRequest::declaration());
            let ask = |now: u64| {
                let mut ask = json!({"light": light, "id": "ask-1", "cause": "called", "claim": {"source": "expression",
                    "priority": "idle", "clock_id": boot, "until_us": now + 400_000}});
                if let Some(pattern) = &pattern {
                    ask["pattern"] = pattern.clone();
                }
                ask
            };
            let read: LightRequest = serde_json::from_value(ask(monotonic_us()))?;
            read.check().map_err(io::Error::other)?;
            self.say(LightRequest::TOPIC, declared, "expression", |_, now| {
                ask(now)
            })?;
        }
        let line = if scene == "offline" {
            "speaking"
        } else {
            "ended"
        };
        let declared = Some(HearingTurn::declaration());
        self.say(
            HearingTurn::TOPIC,
            declared,
            "hear",
            |_, now| json!({"line": "l-1", "state": line, "since_us": now}),
        )?;
        let online = scene != "offline";
        let declared = Some(Online::declaration());
        self.say(
            Online::TOPIC,
            declared,
            "health",
            |_, _| json!({"online": online, "from": "reach"}),
        )?;
        let declared = Some(OutputCaps::declaration());
        let entries = if scene == "capped" {
            json!([{"source": "daily-rest", "token": "c-1", "issued_unix_ms": unix_ms() - 1_000,
                "valid_until_unix_ms": unix_ms() + 60_000, "light_channel_max": 12}])
        } else {
            json!([])
        };
        // Of two with one revision the entries may not differ.
        let revision = self.scenes;
        // The ring takes it only with the number and the time of the message that carries it.
        let clock = self.boot.clone();
        let said = self
            .by
            .get(OutputCaps::TOPIC)
            .map(|out| out.totals().published);
        self.say(OutputCaps::TOPIC, declared, OutputCaps::SOURCE, |boot, now| {
            let stamp = json!({"clock_id": clock, "at_us": now, "sequence": said.unwrap_or(0) + 1});
            json!({"stamp": stamp, "session_id": boot, "revision": revision, "entries": entries})
        })?;
        let declared = Some(ExpressionState::declaration());
        let asleep = scene == "night";
        self.say(ExpressionState::TOPIC, declared, ExpressionState::SOURCE, |_, _| {
            json!({"stamp": stamp, "enabled": true, "turn": null, "request": null, "behaviours": [],
                "missing": [], "warnings": [], "body": false, "light": false, "asleep": asleep})
        })?;
        let build = |n: u64| json!({"sequence": n, "commit": "4a39f04"});
        let began = self.began_ms;
        let status = match scene {
            "updates" => json!({"running": build(1), "now": "installing", "last": null,
                "round": {"started_at_unix_ms": began, "step_started_at_unix_ms": began, "target": build(2)}}),
            "updated" => {
                json!({"running": build(2), "now": "idle", "last": {"outcome": "switched", "sequence": 2,
                "at_unix_ms": began, "started_at_unix_ms": began - 1_000}})
            }
            _ => json!({"running": build(1), "now": "idle", "last": null}),
        };
        let _: UpdateStatus = serde_json::from_value(status.clone())?;
        let declared = Some(UpdateStatus::declaration());
        self.say(UpdateStatus::TOPIC, declared, "update", |_, _| status)?;
        if scene == "goodbye" {
            if self.step == 0 {
                self.say(
                    "body/unplug_request",
                    None,
                    "skills",
                    |_, _| json!({"request": "r-1"}),
                )?;
            }
            self.say(
                "body/unplug_state",
                None,
                "body",
                |_, _| json!({"request": "r-1", "phase": "ready", "why": ""}),
            )?;
            self.say(
                "expression/unplug_state",
                None,
                "expression",
                |_, _| json!({"request": "r-1", "asleep": true}),
            )?;
        }
        Ok(())
    }
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [root, role, file] = args.as_slice() else {
        return Err(io::Error::other(
            "usage: every_light BUS_ROOT gate|sound|rest FILE",
        ));
    };
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or("desk".into());
    let mut says = Says {
        bus: Bus::new(PathBuf::from(root))?,
        boot: boot.trim().to_owned(),
        by: HashMap::new(),
        step: 0,
        steps: 1,
        scenes: 1,
        began_ms: unix_ms(),
    };
    let mut scene = String::new();
    loop {
        let now = std::fs::read_to_string(file).unwrap_or_default();
        if now != scene {
            (scene, says.step) = (now, 0);
            says.scenes += 1;
            says.began_ms = unix_ms();
        }
        let name = scene.trim().to_owned();
        match role.as_str() {
            "gate" => says.gate(&name)?,
            "sound" => says.sound(&name)?,
            _ => says.rest(&name)?,
        }
        says.step += 1;
        says.steps += 1;
        sleep(STEP);
    }
}
