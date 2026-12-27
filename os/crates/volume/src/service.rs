//! `volume/call`, served: one call at a time, since two changes to one control must not cross.
//!
//! A change comes from `pai-act` alone, which gave it its turn and weighed what holds the lamp, and
//! ends with one end on `act/progress` under its ask's id. The level read and the night's limits
//! ([`crate::caps_service`]) are no acts and have none.
use crate::{
    caps_service, changes,
    kept_volume::{self as kept, Kept},
    sound::{Amixer, Mixer, Volume},
    speaker_state, volume_out,
};
use pai_bus::{
    Bus,
    service::{Caller, Request, Server, Writer},
};
use pai_ipc::volume_call::{LEVEL, TYPE, VOLUME_CALL};
use pai_msgs::{Diagnostic, Went};
use serde_json::{Value, json};
use std::{
    io,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

/// The part's name in the lamp's health, and its source there.
pub const PART: &str = "volume";
/// The longest it waits for a call before it looks at the stop, the limits and its health. A call
/// is taken as it comes, not at the end of this wait.
pub const IDLE: Duration = Duration::from_millis(50);
/// How often it says it is well; and at once when the limits' state changes.
pub const REPORT_EVERY: Duration = Duration::from_secs(1);
/// The speaker's control: its ALSA card, and its name there.
pub const CARD_ENVIRONMENT: &str = "PAI_MIXER_CARD";
pub const CONTROL_ENVIRONMENT: &str = "PAI_MIXER_CONTROL";

const ACT: &str = "pai-act.service";
/// The developer kit's bridge, which reads the level and asks nothing else here.
const BRIDGE: &str = "pai-bridge.service";
#[cfg(target_os = "linux")]
const CALLERS: &[Writer] = &[
    Writer::new(ACT, "pai"),
    Writer::new("pai-cloud.service", "pai"),
    Writer::new("pai-skills.service", "pai"),
    Writer::new(BRIDGE, "pai"),
];
/// No kernel names a caller off Linux: there also the developer's own processes.
#[cfg(not(target_os = "linux"))]
const CALLERS: &[Writer] = &[
    Writer::new(ACT, "pai"),
    Writer::new("pai-cloud.service", "pai"),
    Writer::new("pai-skills.service", "pai"),
    Writer::new(BRIDGE, "pai"),
    Writer::same_user(),
];

/// The service on `bus`, its callers named by the kernel.
pub fn bind(bus: &Bus) -> io::Result<Server> {
    Server::bind_private(bus, VOLUME_CALL, TYPE, PART, CALLERS)
}

/// Whether `caller` may ask for a change: `pai-act`, and a caller no unit names, which
/// [`CALLERS`] takes only off a lamp.
fn may_change(caller: &Caller) -> bool {
    caller.unit.as_deref().is_none_or(|unit| unit == ACT)
}

/// What the lamp gives the service: where its things are, never whether to do them.
#[derive(Clone, Debug)]
pub struct Place {
    pub bus: PathBuf,
    /// The speaker's control, where the robot has one.
    pub mixer: Option<(String, String)>,
    /// The durable folder of the person's volume and the limits.
    pub kept: Option<PathBuf>,
}

impl Place {
    /// From the voice's own environment; none on a robot that names neither a control nor a folder.
    pub fn from_environment(bus: PathBuf) -> io::Result<Option<Self>> {
        let text = |name| pai_env::var(name).ok().filter(|value| !value.is_empty());
        let kept = pai_env::var_os(caps_service::DIR_ENVIRONMENT)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        if kept
            .as_deref()
            .is_some_and(|path| !caps_service::safe_path(path))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "PAI_OUTPUT_CAPS_DIR must be absolute without dot components",
            ));
        }
        let mixer = text(CARD_ENVIRONMENT).zip(text(CONTROL_ENVIRONMENT));
        Ok((mixer.is_some() || kept.is_some()).then_some(Self { bus, mixer, kept }))
    }
}

/// The volume and what goes with it.
pub struct Speaker<M> {
    pub sound: Option<Volume<M>>,
    /// What the person left, not set back yet.
    pub owed: Option<Kept>,
    pub caps: Option<caps_service::Service>,
    pub state: Option<speaker_state::Service>,
    pub said: Option<volume_out::VolumeOut>,
    pub health: Option<pai_bus::Publisher>,
}

/// Serves `place` until `stop`. An error is one only a fresh start mends (the limits' store).
pub fn run(place: &Place, stop: &AtomicBool) -> io::Result<()> {
    let bus = Bus::new(&place.bus)?;
    let mut server = bind(&bus)?;
    serve(
        &mut server,
        Speaker::open(place, &bus)?,
        stop,
        &Instant::now,
    )
}

impl Speaker<Amixer> {
    /// What `place` has, with nothing asked of the control yet.
    pub fn open(place: &Place, bus: &Bus) -> io::Result<Self> {
        let mut sound = place
            .mixer
            .clone()
            .map(|(card, control)| Volume::new(Amixer { card, control }, 100));
        let mut owed = None;
        if let Some(folder) = &place.kept {
            owed = kept::read(folder);
            let keeper = Box::new(kept::Keeper::start(folder.clone()));
            sound = sound.map(|volume| volume.keeping(keeper));
        }
        let caps = caps_service::Config::configured(
            pai_env::var_os(caps_service::ENVIRONMENT).as_deref(),
            place.kept.as_deref(),
            Some(&place.bus),
        )?;
        Ok(Self {
            said: sound
                .is_some()
                .then(|| volume_out::VolumeOut::on(bus))
                .transpose()?,
            sound,
            owed,
            caps: caps.as_ref().map(caps_service::Service::open).transpose()?,
            state: speaker_state::Service::from_environment(Some(&place.bus))?,
            health: Some(bus.publisher_declared(
                Diagnostic::TOPIC,
                &Diagnostic::declaration(),
                PART,
            )?),
        })
    }
}

/// [`run`]'s loop, on `now`: a test's own clock and its own server.
pub fn serve<M: Mixer>(
    server: &mut Server,
    mut speaker: Speaker<M>,
    stop: &AtomicBool,
    now: &dyn Fn() -> Instant,
) -> io::Result<()> {
    if let Some(state) = speaker.state.as_mut() {
        // Said unknown before the control is first read; a failure leaves the rest serving.
        let _ = state.start();
    }
    if let Some(why) = speaker.caps.as_ref().and_then(caps_warning) {
        eprintln!("pai-volume: {why}");
    }
    let started = now();
    let mut tried: Option<Instant> = None;
    let mut reported: Option<(Instant, Option<bool>)> = None;
    let mut answered = 0u64;
    let result = (|| -> io::Result<()> {
        while !stop.load(Ordering::Acquire) {
            speaker.set_back(started, &mut tried, now);
            speaker.look(now)?;
            let ready = speaker.caps.as_ref().map(caps_service::Service::ready);
            if reported.is_none_or(|(at, said)| {
                said != ready || now().saturating_duration_since(at) >= REPORT_EVERY
            }) {
                reported = Some((now(), ready));
                speaker.report(answered);
            }
            match server.recv(IDLE) {
                Ok(Some(request)) => {
                    answered += 1;
                    speaker.answer(server, request, now);
                }
                Ok(None) => {}
                Err(error) => {
                    eprintln!("pai-volume: {VOLUME_CALL} not read: {error}");
                    std::thread::sleep(IDLE);
                }
            }
        }
        Ok(())
    })();
    // The speaker's state is unknown from here, even after a failure of the store, which a stop
    // asked meanwhile must not hide.
    let store = speaker.caps.as_ref().map_or(Ok(()), |caps| caps.check());
    if let Some(state) = speaker.state.as_mut() {
        let _ = state.finish();
    }
    result.and(store)
}

/// What its health warns of about the limits: held back for this run, or begun empty beside a later
/// build's store kept aside.
fn caps_warning(caps: &caps_service::Service) -> Option<&str> {
    caps.held_back().or(caps.kept_aside())
}

impl<M: Mixer> Speaker<M> {
    /// Sets back what the person left, or with nothing left reads the level, so it is said from the
    /// start: tried again while the control isn't there.
    fn set_back(
        &mut self,
        started: Instant,
        tried: &mut Option<Instant>,
        now: &dyn Fn() -> Instant,
    ) {
        let Some(volume) = self.sound.as_mut() else {
            return;
        };
        if self.owed.is_none() && (self.said.is_none() || volume.heard().is_some()) {
            return;
        }
        let every = if now().saturating_duration_since(started) < kept::RESTORE_START_BY {
            kept::RESTORE_EVERY
        } else {
            REPORT_EVERY
        };
        if tried.is_some_and(|at| now().saturating_duration_since(at) < every) {
            return;
        }
        let done = match self.owed {
            Some(owed) => volume.restore_kept(owed).map(|_| ()),
            None => volume.level().map(|_| ()),
        };
        match done {
            Ok(()) => {
                if let Some(owed) = self.owed.take() {
                    eprintln!("pai-volume: the person's volume is set back: {owed:?}");
                }
            }
            Err(why) if tried.is_none() => {
                eprintln!("pai-volume: the speaker's volume is not there yet: {why}")
            }
            Err(_) => {}
        }
        *tried = Some(now());
    }

    /// The limits' clock and the speaker's own read, each at its own pace, and the level said if it
    /// is news.
    fn look(&mut self, now: &dyn Fn() -> Instant) -> io::Result<()> {
        if let Some(caps) = self.caps.as_mut() {
            let state = &mut self.state;
            caps.tick_guarded(&mut self.sound, &mut || {
                if let Some(state) = state.as_mut() {
                    state.before_restriction();
                }
            })?;
        }
        self.refresh(now, true);
        self.say();
        Ok(())
    }

    fn say(&mut self) {
        if let Some(said) = self.said.as_mut() {
            said.after(self.sound.as_ref().and_then(Volume::heard));
        }
    }

    fn refresh(&mut self, now: &dyn Fn() -> Instant, poll: bool) {
        let caps = &mut self.caps;
        if let Some(state) = self.state.as_mut() {
            let _ = state.tick(self.sound.as_mut(), now, poll, |observation, fresh| {
                if fresh && let Some(caps) = caps.as_mut() {
                    caps.observe_volume(observation);
                }
                caps.as_ref().is_none_or(|caps| caps.volume_permitted())
            });
        }
    }

    fn report(&mut self, answered: u64) {
        let Some(health) = self.health.as_mut() else {
            return;
        };
        let mut said = Diagnostic::ok(PART).with("answered", answered);
        let mut warn = |why: String| {
            said.level = pai_msgs::Level::Warn;
            said.message = why;
        };
        if self
            .state
            .as_ref()
            .is_some_and(|state| state.check().is_err())
        {
            warn("requested audio unavailable until restart".into());
        }
        if self.owed.is_some() && self.sound.is_some() {
            warn("the person's volume is not set back yet".into());
        }
        if let Some(why) = self.caps.as_ref().and_then(caps_warning) {
            warn(why.to_owned());
        }
        if let Some(caps) = &self.caps {
            said = said.with("output_caps_ready", caps.ready());
        }
        let _ = health.publish_json(pai_ipc::monotonic_us(), &said);
    }

    /// One call: done, told on `act/progress` when it was an act, and answered.
    fn answer(&mut self, server: &mut Server, request: Request, now: &dyn Fn() -> Instant) {
        let began_us = pai_ipc::robot_outcome::now_us();
        let started = Instant::now();
        let id = |key: &str| {
            request.body[key]
                .as_str()
                .filter(|id| pai_msgs::is_id(id))
                .map(str::to_owned)
        };
        let (ask, cause) = (id("id"), id("cause"));
        let op = request.body["op"].as_str().unwrap_or_default();
        let name = request.body["name"].as_str().unwrap_or_default();
        let act = op == "call" && (changes(name) || name == pai_msgs::PUT_BACK);
        let kit = request.caller.unit.as_deref() == Some(BRIDGE);
        let told_as = crate::told_as(name, &request.body["args"]);
        let (id, why) = (ask.as_deref(), cause.as_deref());
        let late = act && !pai_ipc::robot_outcome::holds(&told_as, id, why, request.deadline);
        let reply = if late {
            // Its asker takes the act for nobody's by now.
            json!({"ok": false, "code": "bad_request", "error": "this comes too late"})
        } else if act && !may_change(&request.caller) {
            json!({"ok": false, "code": "not_allowed", "error": "a change is asked of act/ask"})
        } else if kit && !(op == "call" && name == LEVEL) {
            json!({"ok": false, "code": "not_allowed", "error": "the level alone is read here"})
        } else if caps_service::is_operation(op) {
            self.limit(&request.body)
        } else if op == "call" {
            let reply = if name == pai_msgs::PUT_BACK {
                self.put_back(&request.body["args"], now)
            } else {
                self.call(name, &request.body["args"], now)
            };
            if act && let Some(sound) = self.sound.as_mut() {
                sound.confirm(ask.as_deref().filter(|_| reply["ok"] == true));
            }
            if act && reply["ok"] == true {
                // The person's own newer word: what they left before is not owed.
                self.owed = None;
            }
            reply
        } else {
            json!({"ok": false, "code": "bad_request", "error": "I can't do that."})
        };
        self.refresh(now, false);
        if act {
            let (went, why) = match (reply["ok"] == true, reply["code"].as_str()) {
                (true, _) => (Went::Did, None),
                (_, Some(why @ ("bad_request" | "not_allowed"))) => (Went::Dropped, Some(why)),
                (_, why) => (Went::Failed, Some(why.unwrap_or("uncertain"))),
            };
            let (effect, changes) =
                measured_end(&reply, self.sound.as_ref().and_then(Volume::measured));
            pai_ipc::robot_outcome::begin_at(&told_as, ask.as_deref(), cause.as_deref(), began_us)
                .with_effect(effect)
                .with_changes(changes)
                .end(went, why, None);
            eprintln!(
                "pai-volume: {name}: {} in {} ms",
                why.unwrap_or("done"),
                started.elapsed().as_millis()
            );
        }
        if let Err(error) = server.reply(request, Ok(reply)) {
            eprintln!("pai-volume: {VOLUME_CALL}: a caller not answered: {error}");
        }
        self.say();
    }

    /// A change of the volume, by one of its own names or as one of the lamp's settings.
    fn call(&mut self, name: &str, args: &Value, now: &dyn Fn() -> Instant) -> Value {
        if name != pai_msgs::SET_SETTING {
            return self.named(name, args, now);
        }
        let Some((name, args)) = crate::setting_asked(args) else {
            return json!({"ok": false, "code": "bad_request", "error": "I can't do that."});
        };
        // Absolute settings already take a baseline. Steps and mute read their own.
        let baseline = if name == "volume_to" {
            self.sound.as_mut().and_then(|volume| volume.level().ok())
        } else {
            None
        };
        if let Some(volume) = self.sound.as_mut() {
            volume.baseline(baseline.as_ref().map(|level| level.raw));
        }
        let reply = self.named(name, &args, now);
        let before = self
            .sound
            .as_ref()
            .and_then(Volume::measured)
            .map(|(was, _)| was)
            .or_else(|| baseline.map(|level| level.volume));
        crate::as_setting(reply, before)
    }

    fn named(&mut self, name: &str, args: &Value, now: &dyn Fn() -> Instant) -> Value {
        self.apply(name, args, now, |sound| crate::call(sound, name, args))
    }

    fn put_back(&mut self, args: &Value, now: &dyn Fn() -> Instant) -> Value {
        let target = pai_msgs::PutBack::read(args)
            .filter(|back| back.setting == pai_msgs::Back::Volume)
            .and_then(|back| Some((self.sound.as_mut()?.earlier(&back.original)?, back.original)));
        let Some((to, id)) = target else {
            return json!({"ok":false,"code":"changed_since","error":"I can't confirm the earlier volume under the current limit."});
        };
        // Mute publication and output permissions use the usual slider path.
        let reply = self.apply("volume_to", &json!({"volume":to.raw}), now, |sound| {
            crate::numbers(
                sound
                    .as_mut()
                    .ok_or_else(|| crate::NONE_HERE.to_owned())
                    .and_then(|v| v.put_back(&id, to)),
            )
        });
        let was = self
            .sound
            .as_ref()
            .and_then(Volume::measured)
            .map(|pair| pair.0);
        crate::as_setting(reply, was)
    }

    fn apply(
        &mut self,
        name: &str,
        args: &Value,
        now: &dyn Fn() -> Instant,
        apply: impl FnOnce(&mut Option<Volume<M>>) -> Value,
    ) -> Value {
        let seen = |sound: &Option<Volume<M>>| sound.as_ref().map(Volume::observation);
        let intent = speaker_state::intent(name, args);
        let before = seen(&self.sound).map(|seen| seen.sequence);
        if let (Some(state), Some(intent)) = (self.state.as_mut(), intent) {
            state.before_call(intent);
        }
        let reply = apply(&mut self.sound);
        let after = seen(&self.sound);
        // A refused argument touched nothing, so it can't end a confirmed limit.
        let touched = after.map(|seen| seen.sequence) != before
            || after.is_some_and(|seen| seen.sequence.is_none());
        if touched && let Some(caps) = self.caps.as_mut() {
            caps.observe_volume_result(name, &reply);
        }
        if let (Some(state), Some(intent)) = (self.state.as_mut(), intent) {
            if let Some(caps) = self.caps.as_mut() {
                caps.observe_volume(after);
            }
            let permitted = self
                .caps
                .as_ref()
                .is_none_or(|caps| caps.volume_permitted());
            state.after_call(intent, reply["ok"] == true, after, permitted, now());
        }
        reply
    }

    fn limit(&mut self, body: &Value) -> Value {
        let Some(caps) = self.caps.as_mut() else {
            return caps_service::unavailable();
        };
        let state = &mut self.state;
        caps.answer_guarded(body.to_string().as_bytes(), &mut self.sound, &mut || {
            if let Some(state) = state.as_mut() {
                state.before_restriction();
            }
        })
    }
}

/// The request can succeed with only a final reading. Leave its effect unknown in that case (0.420).
fn measured_end(
    reply: &Value,
    measured: Option<(u8, u8)>,
) -> (Option<pai_msgs::Effect>, Vec<pai_msgs::Change>) {
    if reply["ok"] != true {
        return (None, Vec::new());
    }
    let result = &reply["result"];
    let mut changes = pai_msgs::Change::of_reply(result);
    if changes.is_empty()
        && let Some((was, now)) = measured
    {
        changes.push(crate::change(was, now));
    }
    (
        pai_msgs::Effect::of_reply(result).or_else(|| pai_msgs::Effect::of(&changes)),
        changes,
    )
}

#[cfg(test)]
mod measured_tests {
    use super::*;
    use pai_msgs::Effect;

    #[test]
    fn volume_only_says_changed_for_a_measured_difference() {
        let ok = json!({"ok":true, "result":{"level":{"volume":40}}});
        assert_eq!(measured_end(&ok, None), (None, vec![]));
        for (was, expected) in [(40, Effect::Already), (20, Effect::Changed)] {
            assert_eq!(
                measured_end(&ok, Some((was, 40))),
                (Some(expected), vec![crate::change(was, 40)])
            );
        }
        let already = crate::as_setting(
            json!({"ok":true,"result":{"already":true,"level":{"volume":0}}}),
            None,
        );
        assert_eq!(
            measured_end(&already, None),
            (Some(Effect::Already), vec![])
        );
        assert_eq!(
            measured_end(&json!({"ok":false}), Some((20, 40))),
            (None, vec![])
        );
    }

    #[test]
    fn volume_with_no_baseline_cannot_borrow_one_from_the_last_operation() {
        struct Control(u8);
        impl Mixer for Control {
            fn get(&mut self) -> io::Result<u8> {
                Ok(self.0)
            }
            fn set(&mut self, raw: u8) -> io::Result<()> {
                self.0 = raw;
                Ok(())
            }
        }
        let mut sound = Some(Volume::new(Control(30), 100));
        for (name, args, expected) in [
            ("volume_up", json!({}), Some(Effect::Changed)),
            ("volume_to", json!({"volume":50}), None),
            ("volume_to", json!({"volume":0}), None),
            ("volume_down", json!({}), Some(Effect::Already)),
        ] {
            let reply = crate::call(&mut sound, name, &args);
            assert_eq!(reply["ok"], true);
            let pair = sound.as_ref().and_then(Volume::measured);
            assert_eq!(measured_end(&reply, pair).0, expected);
        }
    }
}

#[cfg(test)]
mod put_back_tests {
    use super::*;
    struct Raw(u8);
    impl Mixer for Raw {
        fn get(&mut self) -> io::Result<u8> {
            Ok(self.0)
        }
        fn set(&mut self, level: u8) -> io::Result<()> {
            self.0 = level;
            Ok(())
        }
    }

    fn desk() -> Speaker<Raw> {
        Speaker {
            sound: Some(Volume::new(Raw(37), 90)),
            owed: None,
            caps: None,
            state: None,
            said: None,
            health: None,
        }
    }

    fn set(desk: &mut Speaker<Raw>, id: &str, value: Value) {
        let answer = desk.call(
            pai_msgs::SET_SETTING,
            &json!({"name":"volume","value":value}),
            &Instant::now,
        );
        assert_eq!(answer["ok"], true, "{answer}");
        desk.sound.as_mut().unwrap().confirm(Some(id));
    }

    fn back(desk: &mut Speaker<Raw>, id: &str) -> Value {
        desk.put_back(&json!({"setting":"volume","original":id}), &Instant::now)
    }

    #[test]
    fn put_back_measures_the_mixer_and_preserves_the_unmute_level() {
        for value in [json!(74), json!("louder"), json!("mute")] {
            let mut d = desk();
            set(&mut d, "one", value);
            assert_eq!(back(&mut d, "one")["ok"], true);
            assert_eq!(d.sound.as_mut().unwrap().level().unwrap().raw, 37);
            assert_eq!(back(&mut d, "one")["ok"], false);
        }
        let mut d = desk();
        set(&mut d, "one", json!("mute"));
        set(&mut d, "two", json!(77));
        assert_eq!(back(&mut d, "two")["ok"], true);
        assert_eq!(d.sound.as_mut().unwrap().level().unwrap().raw, 0);
        set(&mut d, "three", json!("unmute"));
        assert_eq!(d.sound.as_mut().unwrap().level().unwrap().raw, 37);
    }

    #[test]
    fn put_back_cannot_override_a_new_limit_or_a_later_mute() {
        let mut d = desk();
        set(&mut d, "one", json!(22));
        d.sound.as_mut().unwrap().set_limit(Some(25)).unwrap();
        assert_eq!(back(&mut d, "one")["ok"], false);
        assert_eq!(d.sound.as_mut().unwrap().set_limit(None).unwrap().raw, 20);
        set(&mut d, "two", json!("louder"));
        set(&mut d, "three", json!("mute"));
        assert_eq!(back(&mut d, "two")["ok"], false);
        assert_eq!(d.sound.as_mut().unwrap().level().unwrap().raw, 0);
    }
}
