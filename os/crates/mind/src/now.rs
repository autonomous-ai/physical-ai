//! What is so now and for how long, in plain words: the one place that words it, for the talk and
//! for the thinking (contract 0.188, section 7), so that the two never differ in what they know.

use pai_msgs::{DeskWork, PostureRegion, RobotOutcome, Went};
use serde_json::Value;

/// The sensor's comparison, in the same words for the talk, thinking and skill question.
pub fn dust_comparison(times: f64) -> String {
    let mark = pai_msgs::AirDust::DUSTY_ABOVE;
    format!("about {times:.1} times the {mark} µg/m³ mark")
}

/// What no eye saw is told to neither model: `facing` of somebody whose turn the eyes can't tell (`people[].turned`, contract
/// 0.486), and then the count of who faces the lamp too, as it isn't one.
pub fn facing_for_model(picture: &mut serde_json::Map<String, Value>) {
    let people = picture.get_mut("people").and_then(Value::as_array_mut);
    let mut unknown = false;
    for person in people
        .into_iter()
        .flatten()
        .filter_map(Value::as_object_mut)
    {
        person.remove("again_us");
        // Turned to it was seen, also where an older world says it without `turned`.
        if person.remove("turned").is_none() && person.get("facing") == Some(&Value::Bool(false)) {
            person.remove("facing");
            unknown = true;
        }
    }
    if unknown {
        picture.remove("facing_lamp");
    }
}

/// The base heats up. Keep its two measurements separate from the room's air in
/// both models' pictures. Only `pai-air` knows the bands (contract 0.362).
pub fn air_for_model(picture: &mut serde_json::Map<String, Value>) {
    let Some(Value::Object(air)) = picture.get_mut("air") else {
        return;
    };
    if let Some(feel) = air.remove("feel") {
        // “Fresh” by CO2 alone says nothing about fine dust.
        let stuffiness = if feel == "fresh" {
            Value::from("not_stuffy")
        } else {
            feel
        };
        air.insert("stuffiness_from_co2".into(), stuffiness);
    }
    if let Some(times) = air.remove("pm2_5_times_dust_mark").and_then(|v| v.as_f64()) {
        air.insert(
            "pm2_5_vs_dust_mark".into(),
            Value::from(dust_comparison(times)),
        );
    }
    if air.contains_key("dust") {
        air.insert(
            "dusty_above_ug_m3".into(),
            Value::from(pai_msgs::AirDust::DUSTY_ABOVE),
        );
    }
    air.insert("room_temperature".into(), Value::from("unknown"));
    air.insert("room_humidity".into(), Value::from("unknown"));
    let mut base = serde_json::Map::new();
    if let Some(celsius) = air.remove("inside_warm_lamp_base_celsius") {
        base.insert("temperature_celsius".into(), celsius);
    }
    if let Some(humidity) = air.remove("inside_warm_lamp_base_humidity_percent") {
        base.insert("relative_humidity_percent".into(), humidity);
    }
    if !base.is_empty() {
        // Temperature rose and relative humidity fell as the base warmed (docs/air.md).
        base.insert(
            "heat_from_lamp".into(),
            Value::from("raises_temperature_and_lowers_relative_humidity"),
        );
        picture.insert("inside_warm_lamp_base".into(), Value::Object(base));
    }
}

/// How stuffy it is, and for how long where somebody heard it turn: for the talk and for the skill question, in the same
/// words. None with no reading of it. Stuffy air that gets worse has been stuffy all the while.
pub fn stuffiness(air: &pai_msgs::WorldAir, now_us: u64) -> Option<String> {
    use pai_msgs::AirFeel;
    let long = |since: Option<u64>| since.map(|since| for_how_long(now_us.saturating_sub(since)));
    let (feel, since) = match air.feel {
        AirFeel::Fresh => ("not stuffy", air.since_us),
        AirFeel::Fine => ("fine", air.since_us),
        AirFeel::Stuffy => ("stuffy", air.stuffy_since_us),
        AirFeel::VeryStuffy => ("very stuffy", air.since_us),
        AirFeel::Unknown => return None,
    };
    let mut text = format!("Stuffiness from CO₂: {feel}");
    if let Some(long) = long(since) {
        text.push_str(&format!(" for {long}"));
    }
    if feel == "very stuffy"
        && air.stuffy_since_us != air.since_us
        && let Some(long) = long(air.stuffy_since_us)
    {
        text.push_str(&format!(", and stuffy for {long}"));
    }
    Some(text)
}

/// [`stuffiness`] as the talk is told it: "has it been stuffy for long?" is asked there. That nobody heard it begin is said,
/// or its silence would be read as "just now". With no reading `air_unavailable` says why.
pub(crate) fn air(world: &Value, now_us: u64) -> Option<String> {
    use pai_msgs::AirFeel;
    let air: pai_msgs::WorldAir = serde_json::from_value(world["air"].clone()).ok()?;
    let told = stuffiness(&air, now_us)?;
    let stuffy = matches!(air.feel, AirFeel::Stuffy | AirFeel::VeryStuffy);
    let began = if stuffy {
        air.stuffy_since_us
    } else {
        air.since_us
    };
    Some(match (began, stuffy) {
        (Some(_), _) => format!("{told}."),
        (None, true) => {
            format!(
                "{told}. It was stuffy already when you began to read the air, so for how long in all isn't known."
            )
        }
        (None, false) => {
            format!(
                "{told}. It was so already when you began to read the air, so for how long isn't known."
            )
        }
    })
}

/// What has been so for how long, from `world/state`, on the host's monotonic clock: whether
/// someone is here (`here`, held 20 s so a turn away is no leaving) and since when, the person's
/// line (`turn`) and since when, and what the lamp is doing (`self.doing`) and since when. Each
/// moment says these in words ("with you for 40 min"), so the stream doesn't greet someone who
/// has been there all along, nor ask again for what it is already doing (the PM's 17:34 plan on
/// #12464, B1 and C1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    /// Since when someone has been here, while they are.
    pub here: Option<u64>,
    /// The eyes stopped looking for a while since then (contract 0.454).
    pub unwatched: bool,
    /// For how long nobody had been here before them, where the world saw the last one leave: a few
    /// minutes and a night are not one coming back.
    pub alone: Option<u64>,
    /// With nobody at the desk, by the eyes: when it last saw a face, and when someone last spoke
    /// or touched it ([`crate::unseen`], contract 0.123).
    pub unseen: Option<String>,
    /// With nobody at the desk, and nobody who may still be there out of its view.
    pub last_with: Option<LastWith>,
    /// Where the line someone is saying is, and since when. To whom isn't known until it is over.
    pub turn: Option<(pai_msgs::TurnState, u64)>,
    /// The lamp's acts under way: whose (body, light...), what, and since when.
    pub doing: Vec<(String, String, u64, bool)>,
    /// The body's posture (`self.posture`): its stand, how far up, since when (once `pai-body`
    /// says it, #12703), and the share a person asked it to hold, if any.
    pub posture: Option<Posture>,
    /// Since when it has sat at rest the way it sits (`signals.sits_since_us`, contract 0.148).
    pub sits: Option<u64>,
    /// Since when somebody has sat at the desk (`signals.desk`, contract 0.170), a short look away
    /// forgiven by the eyes. Never whose sitting it is, as `signals` doesn't say.
    pub sitting: Option<u64>,
    /// Whether that is the first time today, when anybody sat there before, and what they were last
    /// seen doing since they sat down (contract 0.314).
    pub desk: Option<pai_msgs::AtDesk>,
    /// Whether what its eyes see is dark, and since when (`seen.light`, contract 0.301).
    pub eyes: Option<pai_msgs::SeenLight>,
    /// Why the lamp has no view now, and since when.
    pub eyes_shut: Option<pai_msgs::EyesShut>,
    /// The gate is open for the talk to ask for a picture (contract 0.402).
    pub gate_open: bool,
    /// A hand pushing the body (`self.hand`), and since when.
    pub hand: Option<u64>,
    /// The body says that nothing pushes against it. False too while it says neither.
    pub unpushed: bool,
    /// The last move that its body began and ended (`happened`).
    pub moved: Option<Moved>,
    /// The light that shows, whose it is and since when (`self.light`), so the stream doesn't ask
    /// for the one it already has.
    pub light: Option<pai_msgs::WorldLight>,
    /// What the ring shows over it (`self.sign`, contract 0.487).
    pub sign: Option<pai_msgs::LightSign>,
    /// When it was told to wait, while nobody has spoken to it or touched it since
    /// (`signals.told_to_wait`, contract 0.346).
    pub told_to_wait: Option<u64>,
    /// It is the quiet night that its owner set (`quiet_hours`).
    pub quiet_night: bool,
    /// What was asked and still waits for its turn, from `act/now` ([`Now::waits`]).
    pub waiting: Vec<Waiting>,
    /// What a new lamp has not met yet (`self.meeting`, contract 0.212).
    pub meeting: Option<pai_msgs::SetupMeeting>,
    pub first_start: Option<pai_msgs::FirstStart>,
    /// It hears, understands and speaks (`self.ready`).
    pub ready: bool,
    /// It has said something since they came, and since it could hear an answer (`self.ready_us`), that wasn't cut
    /// short, or is saying it.
    pub said_to_them: bool,
    /// Whether it can make out sounds in the room, and since when (`signals.listening`, contract 0.497).
    pub listening: Option<pai_msgs::Listening>,
    /// The lamp's own parts that aren't well, each in its own words (`self.unwell`, contract 0.321).
    pub unwell: Vec<pai_msgs::SelfUnwell>,
}

/// An act that waits for the body, the voice or a skill's turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    /// The move's or the skill's name; none for a talk, whose words `act/now` never has.
    pub what: Option<String>,
    /// Whether a person asked for it, not the lamp by itself.
    pub asked: bool,
    pub since_us: u64,
}

/// A stand this near the whole is the full height: the body's own reading of it wavers a little.
const FULL_SHARE: u64 = 95;

/// The body's posture as `world/state` gives it (`self.posture`, `pai_msgs::SelfPosture`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Posture {
    /// `folded`, `rising`, `standing` or `folding`.
    pub stand: String,
    /// From folded (0) to standing (100), in percent; a stand from [`FULL_SHARE`] up is 100.
    pub share: u64,
    pub since_us: Option<u64>,
    /// The share a person asked for, in place of the lamp's own.
    pub asked: Option<u64>,
    /// Who had it stand or fold so ([`Now::chosen`]); none when that isn't known.
    pub chosen: Option<Chosen>,
    /// A hand left it where it is.
    pub by_hand: bool,
    /// It can't get up by itself.
    pub waits_for_hand: bool,
}

/// Whose `stand` or `fold` the posture is (contract 0.119).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// A person asked for it.
    Asked,
    /// A step of the stream's own.
    Own,
}

/// A move of the body that is over: when, and how it went by the body's own word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub at_us: u64,
    pub outcome: Went,
    pub why: Option<String>,
}

impl Moved {
    /// The newest of the world's list. One that never began moved nothing, and that the body gave way to what pushed it is
    /// no move of its own: it comes right behind the one that was stopped, and is told `did` (Reviewer 1 on #13196, 30 Dec).
    fn of(world: &Value) -> Option<Self> {
        let moved = |one: &Value| {
            let went = one.get("went").filter(|went| went["who"] == "body")?;
            let outcome = serde_json::from_value(went["outcome"].clone()).ok()?;
            let why = went["why"].as_str().map(str::to_owned);
            let gave_way = outcome == Went::Did && why.as_deref() == Some("hand");
            (outcome != Went::Dropped && !gave_way).then_some(Self {
                at_us: one["at_us"].as_u64()?,
                outcome,
                why,
            })
        };
        let list = world["happened"]["entries"].as_array()?;
        list.iter().filter_map(moved).max_by_key(|one| one.at_us)
    }

    /// How it went, and why where it didn't. The body feels what pushes by its motors alone, so whether that was a hand
    /// isn't said.
    fn words(&self) -> String {
        let why = match self.why.as_deref() {
            Some("hand") => ", as something pushed against it".to_owned(),
            Some("outranked" | "replaced" | "instead") => ", as another move came first".to_owned(),
            Some("asleep") => ", as you were asleep".to_owned(),
            Some(why) => format!(" ({why})"),
            None => String::new(),
        };
        if RobotOutcome::is_not_known(self.outcome, self.why.as_deref()) {
            return "nobody can tell whether it was done".to_owned();
        }
        match self.outcome {
            Went::Did => "was done".to_owned(),
            Went::Cut => format!("was cut short{why}"),
            Went::Failed | Went::Dropped => format!("didn't work{why}"),
        }
    }
}

impl Now {
    /// The same for whoever is told more of the touch beside it ([`touched`]), so that it is told once.
    pub fn without_the_touch(mut self, world: &Value) -> Self {
        if world["touch"]["source"].is_string() {
            self.unseen = self.unseen.and_then(|_| crate::not_seen(world));
        }
        self
    }

    /// From a `world/state` as `pai-world` says it.
    pub fn of(world: &Value) -> Self {
        let since = |value: &Value| value["since_us"].as_u64();
        let here = (world["here"]["someone"] == true)
            .then(|| since(&world["here"]))
            .flatten();
        let alone = here
            .zip(world["here"]["nobody_since_us"].as_u64())
            .map(|(came, left)| came.saturating_sub(left));
        let turn = serde_json::from_value(world["turn"]["state"].clone())
            .ok()
            .zip(since(&world["turn"]));
        let doing = world["self"]["doing"]
            .as_array()
            .map(|acts| {
                acts.iter()
                    .filter_map(|act| {
                        Some((
                            act["who"].as_str()?.to_owned(),
                            act["what"].as_str()?.to_owned(),
                            since(act)?,
                            act["asked_by"].is_string(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let lamp = &world["self"];
        let posture = lamp["posture"]["stand"].as_str().map(|stand| Posture {
            stand: stand.to_owned(),
            share: match lamp["posture"]["share"].as_u64().unwrap_or(0) {
                FULL_SHARE.. if stand == "standing" => 100,
                share => share.min(100),
            },
            since_us: since(&lamp["posture"]),
            asked: lamp["posture"]["asked"]["share"].as_u64(),
            chosen: None,
            by_hand: lamp["posture"]["by_hand"].as_bool() == Some(true),
            waits_for_hand: lamp["posture"]["waits_for_hand"].as_bool() == Some(true),
        });
        let hand = (lamp["hand"]["pushed"].as_bool() == Some(true))
            .then(|| since(&lamp["hand"]))
            .flatten();
        Self {
            here,
            unwatched: world["here"]["unwatched"] == true,
            alone,
            unseen: face_gone(world).then(|| crate::unseen(world)).flatten(),
            last_with: face_gone(world).then(|| LastWith::of(world)).flatten(),
            turn,
            doing,
            posture,
            sits: world["signals"]["sits_since_us"].as_u64(),
            sitting: world["signals"]["desk"]["sitting_since_us"].as_u64(),
            desk: serde_json::from_value(world["signals"]["desk"].clone()).ok(),
            eyes: serde_json::from_value(world["seen"]["light"].clone()).ok(),
            eyes_shut: serde_json::from_value(world["signals"]["eyes_shut"].clone()).ok(),
            gate_open: world["signals"]["camera"] == true,
            hand,
            unpushed: lamp["hand"]["pushed"].as_bool() == Some(false),
            moved: Moved::of(world),
            light: crate::light_of(world),
            sign: serde_json::from_value(lamp["sign"].clone()).ok(),
            told_to_wait: world["signals"]["told_to_wait"]["since_us"].as_u64(),
            quiet_night: world["quiet_hours"] == true,
            waiting: Vec::new(),
            meeting: serde_json::from_value(lamp["meeting"].clone()).ok(),
            first_start: serde_json::from_value(lamp["first_start"].clone()).ok(),
            ready: lamp["ready"] == true,
            said_to_them: here.is_some_and(|here| {
                let happened = world["happened"]["entries"]
                    .as_array()
                    .into_iter()
                    .flatten();
                // "I'm still starting" doesn't tell them that by now it hears.
                let since = lamp["ready_us"].as_u64().max(Some(here));
                let mut said = happened.filter(|one| one["at_us"].as_u64() >= since);
                said.any(|one| one["said"].is_object() && one["said"]["cut"] != true)
            }),
            listening: serde_json::from_value(world["signals"]["listening"].clone()).ok(),
            unwell: serde_json::from_value(lamp["unwell"].clone()).unwrap_or_default(),
        }
    }

    /// What still waits for its turn, from `act/now`: the head's first, then the voice's and the
    /// skills', the next first in each. What is under way is `self.doing`'s to tell.
    pub fn waits(&mut self, act: &pai_msgs::ActNow) {
        self.waiting = [&act.head, &act.voice, &act.skills]
            .into_iter()
            .flat_map(|queue| &queue.waiting)
            .map(|held| Waiting {
                what: held.what.clone(),
                asked: held.asked_by.is_some(),
                since_us: held.since_us,
            })
            .collect();
    }

    /// Who chose the posture, from `act/now`'s last `stand` or `fold` while that is still why the
    /// body is so ([`pai_msgs::ActNow::why_so`]). For `pai-act`'s own, nobody is named.
    pub fn chosen(&mut self, act: &pai_msgs::ActNow) {
        if let Some(posture) = &mut self.posture
            && let Some(last) = act.why_so(&posture.stand)
        {
            posture.chosen = match last.from {
                _ if last.asked_by.is_some() => Some(Chosen::Asked),
                pai_msgs::ActFrom::Thought => Some(Chosen::Own),
                _ => None,
            };
        }
    }

    /// In words, at `now_us`: a line for each that is known.
    pub fn words(&self, now_us: u64) -> String {
        self.words_with_gate(now_us, self.gate_open)
    }

    /// The thinking also hears the gate directly. A newer close wins.
    pub fn words_with_gate(&self, now_us: u64, open: bool) -> String {
        let long = |since: u64| for_how_long(now_us.saturating_sub(since));
        let mut text = self.meeting.as_ref().map(new_here).unwrap_or_default();
        if let (Some(met), Some(start)) = (&self.meeting, self.first_start) {
            use pai_msgs::{FirstHearing, FirstUpdatePhase};
            // Whoever has heard it, or talked with it, knows.
            if met.began_ms.is_none() && met.greeted_ms.is_none() {
                text.push_str(match start.hearing {
                    // Said to them already, or being said: there is nothing left to tell.
                    FirstHearing::Listening if open && self.ready && self.said_to_them => "",
                    FirstHearing::Listening if open && self.ready && self.here.is_some() => "You have been set up, and you hear by now. Whoever set you up can't see that, and is waiting to know whether they can talk to you.\n",
                    FirstHearing::Listening if open && self.ready => "You have been set up, and you hear by now.\n",
                    FirstHearing::Slide => "You have been set up, but your microphone slide is shut, so you hear nobody.\n",
                    FirstHearing::Muted => "You have been set up, but your microphone is muted, so you hear nobody.\n",
                    _ => "You have been set up, and you are still starting: your hearing isn't there yet.\n",
                });
            }
            if met.updating
                && let Some(phase) = start.update
            {
                text.push_str(match phase {
                    FirstUpdatePhase::Checking => "You are checking for an update.\n",
                    FirstUpdatePhase::Fetching => "You are downloading an update.\n",
                    FirstUpdatePhase::Switching => "An update is preparing to switch versions.\n",
                    FirstUpdatePhase::Watching => "You are checking how the new version runs.\n",
                    FirstUpdatePhase::Restoring => "You are restoring the previous version.\n",
                });
            }
        }
        if let Some(since) = self.here.filter(|_| self.unwatched) {
            text.push_str(&format!(
                "Someone is here with you now. Somebody was {} ago too, and you weren't looking for a part of the time between.\n",
                long(since)
            ));
        } else if let Some(since) = self.here {
            text.push_str(&format!(
                "Someone has been here with you for {}",
                long(since)
            ));
            if let Some(alone) = self.alone {
                text.push_str(&format!(
                    "; before that you saw nobody for {}",
                    for_how_long(alone)
                ));
            }
            text.push_str(".\n");
        }
        if let Some(since) = self.sitting {
            text.push_str(&format!(
                "Someone has been sitting at the desk for {}",
                long(since)
            ));
            text.push_str(&match &self.desk {
                Some(desk) => at_the_desk(desk, since, now_us),
                None => ".\n".to_owned(),
            });
        }
        if let Some(shut) = self.eyes_shut {
            use pai_msgs::EyesShutBy;
            let why = match (shut.why, shut.since_us.map(long)) {
                (EyesShutBy::Desk, duration) => {
                    let ago = duration
                        .map(|span| format!(" {span} ago"))
                        .unwrap_or_default();
                    format!(
                        "You have no picture now: you stopped watching{ago}, at their request, and only their word begins it again, not you."
                    )
                }
                (why, duration) => {
                    let held = duration.map_or_else(
                        || "are shut".to_owned(),
                        |span| format!("have been shut for {span}"),
                    );
                    let reason = if why == EyesShutBy::Slide {
                        "The privacy slide is closed."
                    } else {
                        "You are muted."
                    };
                    format!("Your eyes {held}. {reason}")
                }
            };
            text.push_str(&why);
            text.push_str(" What you remember seeing before is not a view of the room now.");
            if shut.why == EyesShutBy::Desk && self.gate_open && open {
                text.push_str(" When they ask about something to be seen, your voice takes that one picture and answers them.");
            }
            text.push('\n');
        } else if let Some(light) = &self.eyes {
            text.push_str(&before_its_eyes(light, now_us));
        }
        if let Some(told) = (self.listening.as_ref()).and_then(|it| no_ear_for_sounds(it, now_us)) {
            text.push_str(&told);
        }
        if let Some(unseen) = &self.unseen {
            text.push_str(unseen);
            text.push('\n');
        }
        // "Someone last spoke here 9 s ago" alone doesn't say that it was to somebody else, nor how long nobody had been with
        // it: it spoke to an empty chair three times in twenty minutes (an office, 28 Dec, #13038).
        if let Some(last) = &self.last_with {
            text.push_str(&last.words(now_us));
        }
        // The eyes are in the lamp's face: the picture's left is its own.
        if let Some(desk) = &self.desk
            && let Some((side, until)) = desk.left_by.zip(desk.sat_until_us)
        {
            let (side, theirs) = match side {
                pai_msgs::Side::Left => ("left", "right"),
                pai_msgs::Side::Right => ("right", "left"),
            };
            let ago = for_how_long(now_us.saturating_sub(until));
            text.push_str(&format!(
                "Whoever sat at the desk stood up {ago} ago and went off to what was your {side} then, \
                 which was their {theirs} as they faced you.\n"
            ));
        }
        if let Some((state, since)) = &self.turn {
            // Never the state's own name: told "resumed", the model took it for their word, and
            // asked them three times what they had meant by it (a lamp, 25 Dec).
            let what = match state {
                pai_msgs::TurnState::Speaking => Some("is speaking"),
                pai_msgs::TurnState::Pausing => Some("has paused in the middle of speaking"),
                pai_msgs::TurnState::Resumed => Some("is speaking again after a pause"),
                pai_msgs::TurnState::GoesOn => Some("else goes on talking"),
                pai_msgs::TurnState::Ended => None,
            };
            if let Some(what) = what {
                text.push_str(&format!("Someone {what}, for {}.\n", long(*since)));
            }
        }
        if let Some(since) = self.told_to_wait {
            // Told only that nobody had spoken since, the thinking took up the story by itself a minute later, 27 of 52
            // times; told whose it is to say, 0 of 52 (Builder 4's count on #12964, 26 Dec).
            text.push_str(&format!(
                "Someone told you to wait, {} ago, and nobody has told you to go on since. When to go on is theirs to say.\n",
                long(since)
            ));
        }
        if self.quiet_night {
            let until = pai_local_time::quiet_window()
                .map_or_else(String::new, |night| format!(", until {}", night.to_hhmm()));
            text.push_str(&format!(
                "It is the quiet night the person you live with set for you{until}. They asked you to say nothing by \
                 yourself then: no hello, no remark. What someone asks you, you answer, and a danger you tell. What you \
                 would like to say you keep in your notes for the day.\n"
            ));
        }
        // What it waits for the body itself says: that is told here, and not once more among what is unwell.
        let waits = self.posture.as_ref().is_some_and(|now| now.waits_for_hand);
        let its_own =
            |one: &pai_msgs::SelfUnwell| waits && one.part == "body" && !one.says.is_empty();
        if waits {
            // Not that it fell, which it may not have, nor a help that the body didn't name: a hand can't
            // stand up a lamp without its setup.
            let why = match self.unwell.iter().find(|one| its_own(one)) {
                Some(body) => format!(
                    "What is wrong with you and what you need, as you would say it: {}",
                    body.says
                ),
                None => "You don't yet know why or how someone can help.".to_owned(),
            };
            text.push_str(&format!(
                "Your body is waiting for help. You can't get up or move by yourself. {why}\n"
            ));
        } else if let Some(posture) = &self.posture {
            // It settles into a posture of its own at its full height alone (`body/now`): told "65% up" with no more,
            // it took itself for a lamp that stood low.
            let settled = self.sits.is_some()
                && !posture.by_hand
                && posture.stand == "standing"
                && posture.share < 100;
            text.push_str(&match settled {
                true => format!(
                    "Your body: standing at your full height, settled to {}% up",
                    posture.share
                ),
                false => format!("Your body: {}, {}% up", posture.stand, posture.share),
            });
            if let Some(since) = posture.since_us {
                text.push_str(&format!(", for {}", long(since)));
            }
            if let Some(asked) = posture.asked {
                text.push_str(&format!(" (a person asked you to stand at {asked}%)"));
            }
            text.push_str(match posture.chosen {
                _ if posture.by_hand => ", because a hand left you there",
                Some(Chosen::Asked) => ", because a person asked you to",
                Some(Chosen::Own) => ", because you chose to",
                None => "",
            });
            text.push_str(".\n");
        }
        if let Some(since) = self.sits {
            text.push_str(&format!("You have sat the same way for {}.\n", long(since)));
        }
        if let Some(since) = self.hand {
            text.push_str(&format!(
                "A hand is pushing your body, for {}.\n",
                long(since)
            ));
        }
        // That there is none is told too: nothing on its page spoke against a note of its own that its head was stuck, and
        // for an hour it said so to people while it turned to them (the test lamp, 30 Dec, #13196). Not that no hand is on it:
        // one that strokes its head doesn't push. Nor for how long, as the count begins anew with the body.
        if self.unpushed {
            text.push_str("Nothing is pushing against your body.\n");
        }
        if !waits && let Some(moved) = &self.moved {
            text.push_str(&format!(
                "Your last move, {}, {}.\n",
                crate::ago(std::time::Duration::from_micros(
                    now_us.saturating_sub(moved.at_us)
                )),
                moved.words()
            ));
        }
        let works = |one: &&pai_msgs::SelfUnwell| one.level == pai_msgs::Level::Warn;
        let unwell = self.unwell.iter().filter(|one| !its_own(one));
        let (off, down): (Vec<_>, Vec<_>) = unwell.partition(works);
        // How it stands is told by nobody either: the body is gone, not only amiss.
        let gone = self.posture.is_none() && down.iter().any(|one| one.part == "body");
        for (what, parts) in [
            ("Not working in you now", down),
            ("Working in you, but not as it should", off),
        ] {
            let parts: Vec<String> = (parts.iter())
                .map(|one| {
                    let says = if one.says.is_empty() {
                        String::new()
                    } else {
                        format!(": {}", one.says)
                    };
                    format!("{}, for {}{says}", one.part, long(one.since_us))
                })
                .collect();
            if !parts.is_empty() {
                text.push_str(&format!("{what}: {}.\n", parts.join("; ")));
            }
        }
        if gone {
            // "Can you dance?" was answered "Yes! Want to see one?" with the body off: that it wasn't working was told, and
            // beside it a long list of moves as its own (the lamp, 27 Dec).
            text.push_str(
                "Without your body none of your moves plays now, and your head doesn't turn.\n",
            );
        }
        if let Some(sign) = (self.sign.as_ref()).and_then(|sign| crate::sign::now(sign, now_us)) {
            text.push_str(&sign);
            text.push('\n');
        }
        if let Some(light) = &self.light {
            text.push_str(&crate::light_now(light, now_us));
            text.push('\n');
        }
        if !self.doing.is_empty() {
            let acts: Vec<String> = self
                .doing
                .iter()
                .map(|(who, what, since, asked)| {
                    let asked = if *asked {
                        ", a person asked for it"
                    } else {
                        ""
                    };
                    format!("{what} ({who}, for {}{asked})", long(*since))
                })
                .collect();
            text.push_str(&format!("What you are doing now: {}.\n", acts.join("; ")));
        }
        if !self.waiting.is_empty() {
            let acts: Vec<String> = (self.waiting.iter())
                .map(|act| {
                    format!(
                        "{} ({}, for {})",
                        act.what.as_deref().unwrap_or("something to say"),
                        if act.asked {
                            "a person asked for it"
                        } else {
                            "your own idea"
                        },
                        long(act.since_us)
                    )
                })
                .collect();
            text.push_str(&format!(
                "Asked for and still waiting for its turn: {}.\n",
                acts.join("; ")
            ));
        }
        text
    }
}

/// What a new lamp has not met yet, in words. Until its first talk is over, as what it would love to
/// know: told as bare facts, it talked about the mug and asked nobody's name (core-loop-m2's count, 25
/// Dec). After it, as the facts they are. Only what is still open, in no order, and never a step to take.
fn new_here(met: &pai_msgs::SetupMeeting) -> String {
    let open: Vec<(&str, &str)> = [
        (
            met.face_ms,
            "who this is, their name and their face, so that you know them again tomorrow; you can keep a \
             face once they have said their name and that you may",
            "learned anybody's face",
        ),
        (
            met.petted_ms,
            "how it feels when somebody pats your head",
            "been patted on the head",
        ),
        (
            met.called_ms,
            "how your own name, Lamp, sounds when somebody says it to you",
            "been called by your name",
        ),
        (
            met.seen_ms,
            "what the person here looks like, close by",
            "seen anybody well",
        ),
    ]
    .into_iter()
    .filter_map(|(at, curious, fact)| at.is_none().then_some((curious, fact)))
    .collect();
    let mut text = String::new();
    if met.ended_ms.is_none() {
        text.push_str(match met.began_ms {
            None => "You are new here: nobody has talked with you yet",
            Some(_) => "You are new here: this is your first talk with anybody",
        });
        text.push_str(", and everything is a first time.");
        if !open.is_empty() {
            let curious: Vec<&str> = open.iter().map(|(curious, _)| *curious).collect();
            text.push_str(&format!(
                " What you don't know yet and would love to: {}.",
                curious.join("; ")
            ));
        }
        text.push('\n');
    } else if let Some(((_, last), others)) = open.split_last() {
        let others: Vec<&str> = others.iter().map(|(_, fact)| *fact).collect();
        let list = match others.as_slice() {
            [] => (*last).to_owned(),
            [one] => format!("{one} or {last}"),
            _ => format!("{}, or {last}", others.join(", ")),
        };
        text.push_str(&format!("You have not yet {list}.\n"));
    }
    text
}

/// That it can't make out sounds in the room, in words (contract 0.497): asked "what was that?", that it couldn't tell is
/// another answer than that there was nothing. That it does listen isn't told: which sounds it heard nobody tells it, and
/// "I heard nothing" would be made of it.
fn no_ear_for_sounds(listening: &pai_msgs::Listening, now_us: u64) -> Option<String> {
    use pai_msgs::CannotListen as Why;
    let why = match listening.cannot? {
        Why::Shut => "your ears are shut",
        Why::Starting => "your ears are only just beginning",
        Why::Busy => "you have too much else to do",
        Why::NoSound => "nothing comes from your microphone",
        Why::Broken => "the part of you that tells sounds apart doesn't work",
    };
    let long = for_how_long(now_us.saturating_sub(listening.since_us));
    Some(format!(
        "You haven't been able to tell the sounds in the room for {long}, as {why}. Whether there were any since, you don't know.\n"
    ))
}

/// Whether a hand is on its head, in words (contract 0.360): that none is, too. Told only that it has
/// pads there, the talk said that it felt a hand when nobody touched it (a lamp, 26 Dec). The thinking
/// is told it its own way ([`hand_told`]).
pub fn head(world: &Value, now_us: u64) -> Option<String> {
    let felt = world["signals"]["head"].clone();
    let felt: pai_msgs::HeadFelt = serde_json::from_value(felt).ok()?;
    let long = |since_us: u64| for_how_long(now_us.saturating_sub(since_us));
    Some(match (felt.hand, felt.since_us.map(long)) {
        // Between two strokes, or left there after one, it is a hand that rests.
        (Some(true), Some(long)) if world["signals"]["pat"]["resting"] == false => {
            format!("Somebody is patting your head now, for {long}.")
        }
        (Some(true), Some(long)) => format!("A hand is on your head now, for {long}."),
        (Some(false), Some(long)) => {
            format!("No hand is on your head now, and you have felt none there for {long}.")
        }
        _ => "You can't tell now whether a hand is on your head.".to_owned(),
    })
}

/// The newest touch, in words: where, how, and how long ago (contract 0.371). Told only that it "was
/// touched", the talk couldn't say where. Nothing while a hand is on its head, which is told by itself
/// ([`head`]).
pub fn touched(world: &Value) -> Option<String> {
    use pai_msgs::{TouchGesture, TouchSource};
    if world["signals"]["head"]["hand"].as_bool() == Some(true) {
        return None;
    }
    let touch: pai_msgs::WorldTouch = serde_json::from_value(world["touch"].clone()).ok()?;
    let how = match (touch.source?, touch.kind) {
        (TouchSource::Head, _) if touch.patted => "they patted your head",
        (TouchSource::Head, TouchGesture::Tap) => "a tap on your head",
        (TouchSource::Head, TouchGesture::Touch) => "a hand on your head",
        (TouchSource::Head, _) => "a hand that stayed on your head",
        (TouchSource::Primary, _) => "a press of the button on your base",
        (TouchSource::Reset, _) => "a press of the small reset button",
        (TouchSource::Strip, TouchGesture::Slide) => "a finger along the strip on your base",
        (TouchSource::Strip, _) => "a finger on the strip on your base",
    };
    let ago = crate::ago(std::time::Duration::from_millis(touch.ms_ago));
    Some(format!("Somebody last touched you {ago}: {how}."))
}

/// The hand on its head and the newest touch, a line each, as the thinking is told them (contract
/// 0.404): it plays the acts, so it is told what one does while the hand is there, and that the hand
/// has let go. Nothing of a head that no hand has touched, nor while nobody can say.
pub fn hand_told(world: &Value, now_us: u64) -> String {
    let felt = &world["signals"]["head"];
    let hand = match (felt["hand"].as_bool(), felt["left_us"].as_u64()) {
        (Some(true), _) => head(world, now_us).map(|told| {
            format!("{told} Any act of yours now would push your head against that hand.")
        }),
        (Some(false), Some(left_us)) => {
            let ago = crate::ago(std::time::Duration::from_micros(
                now_us.saturating_sub(left_us),
            ));
            Some(format!("The hand on your head let go {ago}."))
        }
        _ => None,
    };
    (hand.into_iter().chain(touched(world)))
        .map(|line| line + "\n")
        .collect()
}

/// Whether the last face it saw has gone, and isn't only out of view for a moment as somebody looks
/// down or the head turns: told so then, the model took the face's coming back for a person's, and
/// greeted them. The eyes say it (`signals.desk`, contract 0.170), also while a voice alone has
/// someone here. While they say nothing, nobody being here says it.
fn face_gone(world: &Value) -> bool {
    match world["signals"]["desk"]["state"].as_str() {
        Some(state) => state == "away",
        None => world["here"]["someone"] == false,
    }
}

/// What was said here since it last saw or felt anybody, which is told right before with its time. Among people at work it
/// took two of their lines for its own, and by those alone somebody had been with it 2 min ago, and not for an hour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LastWith {
    /// When something was last said that it took as said to it.
    pub said_us: Option<u64>,
    /// Whether people have talked to each other or on the phone.
    pub others: bool,
}

impl LastWith {
    fn words(&self, now_us: u64) -> String {
        let said = (self.said_us).map(|at| {
            let ago = for_how_long(now_us.saturating_sub(at));
            format!("What you took as said to you {ago} ago came from nobody you saw.")
        });
        let others = (self.others).then(|| {
            "People have talked here since then, to each other or on the phone, not to you."
                .to_owned()
        });
        let told: Vec<String> = said.into_iter().chain(others).collect();
        match told.is_empty() {
            true => String::new(),
            false => told.join(" ") + "\n",
        }
    }

    /// Nothing while somebody may still be there out of its view, as one who spoke to it just now.
    fn of(world: &Value) -> Option<Self> {
        use pai_msgs::SaidTo;
        let here = &world["here"];
        if !nobody_there(world) {
            return None;
        }
        let now_us = world["at_ms"].as_u64()?.saturating_mul(1_000);
        let at = |ms_ago: &Value| {
            let ms = ms_ago.as_u64()?;
            Some(now_us.saturating_sub(ms.saturating_mul(1_000)))
        };
        let seen_us = at(&world["seen"]["face_ms_ago"]).max(at(&world["touch"]["ms_ago"]));
        // Not when its name was heard: most of what is said to it in a talk is without, and a name can be somebody else's.
        let said_us = (here["last_heard_us"].as_u64()).filter(|said| Some(*said) > seen_us);
        // "Since then" is told right behind the later of the two.
        let since_us = seen_us.max(said_us);
        let others = |list: pai_msgs::WorldHappened| {
            let said_to = |entry: &pai_msgs::Happened| {
                let of = entry.r#ref.as_ref()?;
                let judged = list.entries.iter().rev();
                let mut judged =
                    judged.filter(|one| one.judged.is_some() && one.r#ref.as_ref() == Some(of));
                judged.next().map_or(entry.said_to, |one| one.said_to)
            };
            let mut lines = list.entries.iter();
            lines.any(|entry| {
                entry.heard.is_some()
                    && Some(entry.at_us) > since_us
                    && matches!(said_to(entry), Some(SaidTo::Person | SaidTo::Phone))
            })
        };
        let list = serde_json::from_value(world["happened"].clone()).ok();
        Some(Self {
            said_us,
            others: list.is_some_and(others),
        })
    }
}

/// Whether nobody is with it, by the world's own word. A visit is held for a minute behind the last sign of them (`here.someone`), so
/// that a look away doesn't end it: whoever has just gone is told by that sign alone. The eyes tell of one only once they have seen
/// somebody go, not in a room that was empty as they began.
pub(crate) fn nobody_there(world: &Value) -> bool {
    let here = &world["here"];
    here["someone"] == false || !here["last_sign_us"].is_null()
}

/// Whether somebody is, by the same word, or in view across the room. While the eyes can't tell, neither is so.
pub(crate) fn somebody_there(world: &Value) -> bool {
    world["people_in_view"].as_u64().unwrap_or(0) > 0
        || world["here"]["someone"] == true && !nobody_there(world)
}

/// With nobody at the desk, how long ago that was so, and what was said here since and to whom: a line each. Without the touch's.
pub(crate) fn nobody_with_it(world: &Value) -> String {
    let now_us = world["at_ms"].as_u64().unwrap_or(0).saturating_mul(1_000);
    let unseen = crate::not_seen(world).map_or(String::new(), |line| line + "\n");
    let since = LastWith::of(world).map_or(String::new(), |last| last.words(now_us));
    unseen + &since
}

/// What is known of a sitting begun at `since`, after how long it has lasted: whether it is the first
/// today, how long nobody had sat there, and what they were last seen doing in it. The eyes look now
/// and then, so it says what was seen, never that they didn't.
fn at_the_desk(desk: &pai_msgs::AtDesk, since: u64, now_us: u64) -> String {
    let mut text = String::new();
    if desk.first_today == Some(true) {
        text.push_str(", for the first time today");
        if desk.unwatched {
            text.push_str(" that you saw");
        }
    }
    if let Some(until) = desk.sat_until_us {
        let empty = for_how_long(since.saturating_sub(until));
        // Whoever shut the slide and stayed in the chair was told that nobody had sat there.
        text.push_str(&match desk.unwatched {
            true => format!(
                "; you last saw somebody there {empty} before that, and you weren't looking for a part of the time between"
            ),
            false => format!("; before that nobody sat there for {empty}"),
        });
    }
    text.push_str(".\n");
    let ago = |at: u64| for_how_long(now_us.saturating_sub(at));
    let seen = desk.last_seen.unwrap_or_default();
    let more = desk.seen_more.unwrap_or_default();
    let all = [
        ("drink", seen.drank_us, more.drank_times),
        ("eat", seen.ate_us, more.ate_times),
        ("take a break", seen.break_us, 0),
        ("yawn", more.yawned_us, 0),
        ("stretch", more.stretched_us, 0),
        ("celebrate", more.celebrated_us, 0),
    ];
    let told = all.iter().filter_map(|(what, at, times)| {
        let often = match times {
            0 | 1 => String::new(),
            times => format!(
                " ({times} times that you saw in the last {})",
                ago(seen.since_us)
            ),
        };
        Some(format!("{what} {} ago{often}", ago((*at)?)))
    });
    let told: Vec<String> = told.collect();
    if !told.is_empty() {
        text.push_str(&format!("You last saw them {}.\n", told.join(", ")));
    }
    let unseen = all[..2].iter().filter(|(_, at, _)| at.is_none());
    let unseen: Vec<&str> = unseen.map(|(what, ..)| *what).collect();
    if desk.last_seen.is_some() && !unseen.is_empty() {
        let unseen = unseen.join(" or ");
        let watched = seen.watched_s.map(|watched_s| {
            let watched = for_how_long(u64::from(watched_s) * 1_000_000);
            format!(", in which your eyes were on them for {watched} in all")
        });
        text.push_str(&format!(
            "You have not seen them {unseen} in the last {}{}.\n",
            ago(seen.since_us),
            watched.unwrap_or_default()
        ));
    }
    if let Some(posture) = &desk.posture {
        let over = for_how_long(u64::from(posture.window_s) * 1_000_000);
        let bad = (posture.bad_share * 100.0).round();
        let most = match posture.region {
            PostureRegion::Neck => ", mostly their neck",
            PostureRegion::Trunk => ", mostly their back",
            PostureRegion::UpperArm => ", mostly their upper arms",
            PostureRegion::LowerArm => ", mostly their lower arms",
            PostureRegion::General => "",
        };
        text.push_str(&match bad > 0.0 {
            true => format!("Of how they sat in the last {over}, {bad}% was bad for them{most}.\n"),
            false => format!("In the last {over} they sat well.\n"),
        });
    }
    if let Some(work) = &more.work {
        let what = match work.what {
            DeskWork::Computer => "at a computer",
            DeskWork::Phone => "at their phone",
            DeskWork::Reading => "reading",
            DeskWork::Writing => "writing",
            DeskWork::Nothing => return text,
        };
        text.push_str(&format!(
            "You saw them {what} {} ago, and at work for at least {}.\n",
            ago(work.last_us),
            for_how_long(u64::from(work.for_s) * 1_000_000)
        ));
    }
    text
}

/// What its eyes see is dark or light, and since when, as far as they saw it turn. With how long it
/// was the other way before: a film on a screen turns it every few seconds, and that shows it.
fn before_its_eyes(light: &pai_msgs::SeenLight, now_us: u64) -> String {
    let [is, was] = match light.dark {
        true => ["dark", "light"],
        false => ["light", "dark"],
    };
    let Some(since) = light.since_us else {
        return format!("Before your eyes it is {is}.\n");
    };
    let lasted = |us: u64| format!(" for {}", for_how_long(us));
    let before = light.before_us.map(|at| lasted(since.saturating_sub(at)));
    format!(
        "Before your eyes it has been {is}{}; before that it was {was}{}.\n",
        lasted(now_us.saturating_sub(since)),
        before.unwrap_or_default()
    )
}

/// A span in words: `4 s`, `12 min`, `2 h 5 min`.
pub fn for_how_long(us: u64) -> String {
    let s = us / 1_000_000;
    match s {
        0..60 => format!("{s} s"),
        60..3_600 => format!("{} min", s / 60),
        _ if (s % 3_600) / 60 == 0 => format!("{} h", s / 3_600),
        _ => format!("{} h {} min", s / 3_600, (s % 3_600) / 60),
    }
}
