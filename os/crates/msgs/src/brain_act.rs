//! The shared action layer's own: the one fixed [`rank`] by which `pai-act`
//! gives each device one turn at a time, and `act/turns`, what became of each
//! [`crate::ActRequest`] (the design page's row 19, the Curious Lamp,
//! 23 Dec 2026). `act/request` itself is beside the stream's step, in
//! `brain_thought.rs`.
use crate::brain_thought::check_text;
use crate::brain_v3::{check_code, check_id};
use crate::{ActFrom, ActionKind, BodyMoveRequest, Invalid, RobotOutcome, invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// The one fixed order of who goes first on a device: a lower number goes
/// before a higher one (the PM's 10:05 on #12464). 1 is a person's
/// stop (0.151), which ends what plays and takes no turn; safety is the
/// body's own and never comes here. 2 is a person's own app. A
/// lower number cuts a higher one on the same device; a higher one waits or
/// is passed over.
pub fn rank(from: ActFrom) -> u8 {
    match from {
        ActFrom::Gate => 1,
        ActFrom::App => 2,
        ActFrom::Attention => 3,
        ActFrom::Talk => 4,
        // A skill's step, an agent's, a computer's or what a part or a program has to say, as the brain's own acts and
        // the run itself.
        ActFrom::Thought
        | ActFrom::Skill
        | ActFrom::Agent
        | ActFrom::Computer
        | ActFrom::Part
        | ActFrom::Program => 5,
        ActFrom::Expression => 6,
    }
}

/// What became of one asked act (`act/turns`), for the Stream screen and
/// the live watch: ids and codes, never words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActTurn {
    /// The request's id.
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// [`crate::ActRequest::asked_by`]: the line, touch or app's ask in which a person asked for it (contract 0.429).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
    /// The line it answers or was asked in, or the speech whose words it goes with (contract 0.443).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    pub from: ActFrom,
    pub kind: ActionKind,
    /// One of [`ActTurn::TURNS`]: `given` (sent to its part), `follows`
    /// (waits for the move before it), `waits` (a talk waiting for its
    /// line's verdict, or a person's ask waiting for its device), or `passed` (not sent; `why` says why).
    pub turn: String,
    /// Why it was passed over, one of [`ActTurn::WHYS`]. A line not for the
    /// lamp is said `held` here, as it may leave the lamp: the journal keeps
    /// the exact reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    pub at_us: u64,
}

impl ActTurn {
    pub const TYPE: &str = "pai_msgs/ActTurn";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "act/turns";
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-act.service", "pai")];
    /// What became of a request.
    pub const TURNS: [&str; 4] = ["given", "follows", "waits", "passed"];
    /// Why one was passed over: codes only, never words, since this topic
    /// may leave the lamp.
    pub const WHYS: [&str; 25] = [
        // A move marked in the lamp's words: its speech ended before its
        // phrase, its phrase had passed, its speech never came, or too many
        // waited.
        "speech_over",
        "phrase_passed",
        "no_speech",
        "too_many",
        "busy",
        // A step's later move whose move before it ended cut, dropped or
        // failed: the plan ends there.
        "before_ended",
        // Attention's ask of the head with no reason to turn to someone.
        "not_a_turn",
        "leased",
        "held",
        "shut",
        "world_holds",
        "unknown_move",
        "empty",
        "seen",
        "not_ours",
        // A timer with the label of one still running: that one goes on.
        "already_set",
        "not_carried",
        // A person's stop came after it was asked for; and an agent's act for work that `pai-act`
        // doesn't know, so that nobody can tell.
        "stopped",
        "unknown_work",
        // A light that stays, which only a person asks for.
        "not_theirs",
        // An act the library has no file for.
        "unknown_act",
        // An act that is only how the voice says words, asked for with none.
        "voice_only",
        // A sound of an act's whose move is over.
        "late",
        // Its asker took it back; and one taken back that neither waits nor
        // is under way.
        "withdrawn",
        "over",
    ];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// Its own sense: ids, one of the turns, and a `why` from the fixed
    /// codes exactly when it was passed over.
    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        if let Some(cause) = &self.cause {
            check_id("cause", cause)?;
        }
        if let Some(asked_by) = &self.asked_by {
            check_id("asked_by", asked_by)?;
        }
        if let Some(of) = &self.of {
            check_id("of", of)?;
        }
        if !Self::TURNS.contains(&self.turn.as_str()) {
            return invalid(format!(
                "turn {:?} is not one of {:?}",
                self.turn,
                Self::TURNS
            ));
        }
        match (&self.why, self.turn == "passed") {
            (Some(why), true) if Self::WHYS.contains(&why.as_str()) => Ok(()),
            (Some(why), true) => invalid(format!("why {why:?} is not one of {:?}", Self::WHYS)),
            (None, true) => invalid("a request passed over says why".into()),
            (Some(_), false) => invalid("only a request passed over says why".into()),
            (None, false) => Ok(()),
        }
    }
}

/// What holds each device now and what waits for it (`act/now`; stage 1, seam 1), from `pai-act`
/// alone: on a change, and once a second. So the model that asks knows what is under way and what
/// still waits, and nothing moves the lamp beside a turn it can't see. Ids and names only: a
/// talk's words are never here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActNow {
    pub head: ActQueue,
    pub voice: ActQueue,
    pub skills: ActQueue,
    /// The last `stand` or `fold` that was done, with who asked it and since when it has stood
    /// (contract 0.119), so that the lamp's next thought knows a person chose it. None when it
    /// isn't known: none yet since `pai-act` started. The body may have folded for its own safety
    /// since, so a reader tells it only while `body/posture` agrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posture: Option<ActHeld>,
}

/// One device's turn, and those waiting behind it, the next first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActQueue {
    pub now: Option<ActHeld>,
    pub waiting: Vec<ActHeld>,
}

/// One act that holds a device, or waits for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActHeld {
    /// The request's own id.
    pub id: String,
    pub from: ActFrom,
    /// What it asks for (contract 0.336). None for the answer to a line, which is no request, and for
    /// a posture the body was asked for itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ActionKind>,
    /// The line, touch or app's ask in which a person asked for it; none is the lamp's own idea.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// The move's or the skill's name. None for a talk, whose `what` is words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    /// Since when, on the lamp's one clock: its turn's start, or, while it waits, when it was asked.
    pub since_us: u64,
}

impl ActNow {
    /// The move that is why the body stands as it does, `stand` (`standing` or `folded`):
    /// [`Self::posture`], which `pai-act` forgets once the body is the other way.
    pub fn why_so(&self, stand: &str) -> Option<&ActHeld> {
        let so = match stand {
            "standing" => BodyMoveRequest::STAND,
            "folded" => BodyMoveRequest::FOLD,
            _ => return None,
        };
        self.posture
            .as_ref()
            .filter(|last| last.what.as_deref() == Some(so))
    }

    pub const TYPE: &str = "pai_msgs/ActNow";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "act/now";
    /// Said at once on a change, and once a second.
    pub const EVERY: Duration = Duration::from_secs(1);
    /// Good for three periods, as `body/now`: a layer gone gives no turns.
    pub const LASTS: Duration = Duration::from_secs(3);
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &[pai_bus::Writer] = ActTurn::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        for queue in [&self.head, &self.voice, &self.skills] {
            for act in queue.now.iter().chain(&queue.waiting) {
                act.check()?;
            }
        }
        if let Some(posture) = &self.posture {
            posture.check()?;
            let named = [BodyMoveRequest::STAND, BodyMoveRequest::FOLD];
            if !posture
                .what
                .as_deref()
                .is_some_and(|what| named.contains(&what))
            {
                return invalid("posture is a stand or a fold".into());
            }
        }
        Ok(())
    }
}

/// Parts needed together for one complete performance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActPart {
    Body,
    Light,
    Voice,
}

/// Parts reporting that they are available. A fresh body can be folded and able to rise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActParts {
    pub body: bool,
    pub light: bool,
    pub voice: bool,
}

impl ActParts {
    pub fn has(self, part: ActPart) -> bool {
        match part {
            ActPart::Body => self.body,
            ActPart::Light => self.light,
            ActPart::Voice => self.voice,
        }
    }
}

/// One act the lamp can do: its file's name, and what it shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamedAct {
    /// Required parts declared by the author. Older libraries omitted this.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<ActPart>,
    pub name: String,
    /// The first line of what its file says of it: what a mind chooses it by.
    pub line: String,
    /// The sha256 of its file and of each file of the library it names: two lamps that have the same one
    /// do the same act.
    pub digest: String,
    /// Its file says that another lamp may ask for it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
    /// How the voice says the words the act is marked on, in plain words (`whispers`; contract 0.221).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    /// It has that and asks nothing of the body or the light.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub voice_only: bool,
    /// What the act itself says as it goes (contract 0.256), as its file has it written out: the voice
    /// makes each ahead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub says: Vec<String>,
    /// Its file says that it is a reflex (contract 0.304): the lamp does it by itself for what was done to it, and no
    /// mind is offered it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reflex: bool,
}

/// The name an act's own sound is asked of the voice under (`voice/say`'s `skill`, contract 0.256).
pub const ACT_SOUND_SKILL: &str = "act";

/// Every act the lamp can do (`act/library`, contract 0.197), as the files of its library say. Told each
/// second, so that a mind that begins to listen has it too, and at once when a file changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActLibrary {
    /// Absent from old publishers. The complete inventory stays in `acts`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available: Option<ActParts>,
    pub acts: Vec<NamedAct>,
}

impl ActLibrary {
    pub const TYPE: &str = "pai_msgs/ActLibrary";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "act/library";
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &[pai_bus::Writer] = ActTurn::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).every(ActNow::EVERY)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        self.acts.iter().try_for_each(NamedAct::check)
    }

    /// The acts that move the lamp or light it, which an agent and a computer may ask for by name. One
    /// that is only how the voice says some words has nothing to do without them, and a reflex is the lamp's own.
    pub fn moves(&self) -> impl Iterator<Item = &str> {
        let moves = (self.acts.iter()).filter(|act| !act.voice_only && !act.reflex);
        moves.map(|act| act.name.as_str())
    }

    /// Whether `name` is one of the [`Self::moves`].
    pub fn has_move(&self, name: &str) -> bool {
        self.moves().any(|there| there == name)
    }
}

impl NamedAct {
    /// Old files predate declarations. Their voice-only flag is authoritative.
    pub fn playable(&self, now: ActParts) -> bool {
        if self.needs.is_empty() {
            return if self.voice_only { now.voice } else { now.body };
        }
        self.needs.iter().all(|&part| now.has(part))
    }

    /// A name an ask may give, and one line of words.
    pub fn check(&self) -> Result<(), Invalid> {
        if self
            .needs
            .iter()
            .enumerate()
            .any(|(i, p)| self.needs[..i].contains(p))
            || (!self.needs.is_empty()
                && ((self.voice_only && self.needs != [ActPart::Voice])
                    || ((self.voice.is_some() || !self.says.is_empty())
                        && !self.needs.contains(&ActPart::Voice))))
        {
            return invalid("an act needs its parts once each, including its voice".into());
        }
        if RobotOutcome::act("act", Some(&self.name)).is_none() {
            return invalid(format!("{:?} is no act's name", self.name));
        }
        let hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        if self.digest.len() != 64 || !self.digest.bytes().all(hex) {
            return invalid(format!("{:?} is no act's digest", self.digest));
        }
        let most = crate::ThoughtStep::TEXT_MOST;
        check_text("an act's line", &self.line, most, false)?;
        for words in &self.says {
            check_text("what an act says", words.trim(), most, false)?;
        }
        match &self.voice {
            Some(voice) => crate::WordMark::check_voice(voice),
            None if self.voice_only => {
                invalid(format!("{:?} says nothing for the voice", self.name))
            }
            None => Ok(()),
        }
    }
}

impl ActHeld {
    fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        if let Some(asked_by) = &self.asked_by {
            check_id("asked_by", asked_by)?;
        }
        if let Some(cause) = &self.cause {
            check_id("cause", cause)?;
        }
        if let Some(what) = &self.what
            && crate::RobotOutcome::act("run", Some(what)).is_none()
        {
            return invalid("what is a move's or a skill's name".into());
        }
        Ok(())
    }
}

/// What `act/ask` answers at once (stage 1, seam 1). The request is an
/// [`crate::ActRequest`], as on `act/request`; the service is for an ask that
/// answers a person, whose asker words its next line from the answer. How the
/// act ended comes on `act/progress` under the request's id. Private: a
/// part's answer may hold words.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ActAskReply {
    /// One of [`ActAskReply::TURNS`]: `given` (its part took it), `waits`
    /// (for its device, behind `behind`), or `refused` (`why` says why).
    pub turn: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The part's own note to the asker and its result (`skills/run`,
    /// `actions/call`, `schedule/call`), as they came: never kept, never journaled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
}

impl ActAskReply {
    pub const SERVICE: &str = "act/ask";
    pub const STEM: &str = "pai_msgs/ActAsk";
    pub const REQUEST_TYPE: &str = "pai_msgs/ActAskRequest";
    pub const REQUEST_TOPIC: &str = "act/ask/request";
    pub const TYPE: &str = "pai_msgs/ActAskReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "act/ask/reply";
    /// What became of the ask.
    pub const TURNS: [&str; 3] = ["given", "waits", "refused"];
    /// Its askers, as the kernel names them: the talker; a skill's run, whose step may be part of
    /// what a person asked for and has to know how it went; the door of computers and of agents;
    /// `pai-tasks`, for an agent's work; and for what a person asks another way the voice's own
    /// tools, the app's and the developer's bridge. Each for itself alone ([`Self::may_ask`]).
    pub const CALLERS: &[pai_bus::Writer] = &[
        pai_bus::Writer::new(Self::TALKER, "pai"),
        pai_bus::Writer::new(Self::SKILLS, "pai"),
        pai_bus::Writer::new(Self::VOICE, "root"),
        pai_bus::Writer::new(Self::DOOR, "pai"),
        pai_bus::Writer::new("pai-tasks.service", "pai"),
        pai_bus::Writer::new(Self::APP, "pai"),
        pai_bus::Writer::new(Self::BRIDGE, "pai"),
        pai_bus::Writer::new(Self::PARTS[0], "root"),
        pai_bus::Writer::new(Self::PARTS[1], "root"),
        pai_bus::Writer::new(Self::PARTS[2], "root"),
        pai_bus::Writer::new(Self::PARTS[3], "root"),
        pai_bus::Writer::new(Self::PARTS[4], "root"),
        // As a person's Update now is about to start the lamp again.
        pai_bus::Writer::new(Self::UPDATER, "root"),
        // The eyes' promise: what they look for, said before they look.
        pai_bus::Writer::new("pai-seen.service", "pai"),
    ];
    /// Set-up's own: a changed Wi-Fi, the hotspot, the pinhole, the wipe and the shutdown.
    pub const PARTS: [&str; 5] = [
        "pai-setup-wifi@.service",
        "pai-setup-recover.service",
        "pai-setup-reset.service",
        "pai-setup-wipe.service",
        "lamp-setup-shutdown.service",
    ];
    pub const UPDATER: &str = "lamp-update.service";
    const TALKER: &str = "pai-mind.service";
    const SKILLS: &str = "pai-skills.service";
    const VOICE: &str = "pai-voice.service";
    const DOOR: &str = "pai-control.service";
    const APP: &str = "pai-cloud.service";
    const BRIDGE: &str = "pai-bridge.service";

    /// Whether `unit` may ask as `from`: the talker for itself, `pai-skills` for a step of a run,
    /// the voice for what a person said, the app's for the app, `pai-control` for a computer, an
    /// agent, or the person at a computer (`app`, the volume), `pai-bridge` for a developer's program,
    /// or as the app for the volume, the timers and the light of the programs already out, and
    /// `pai-tasks` for an agent, and set-up, the updater, the eyes and the app's page for themselves. No unit is named off a lamp, where one user runs them all.
    pub fn may_ask(unit: Option<&str>, from: ActFrom) -> bool {
        match unit {
            None => true,
            Some(Self::TALKER) => from == ActFrom::Talk,
            Some(Self::SKILLS) => from == ActFrom::Skill,
            Some(Self::VOICE) => from == ActFrom::Talk,
            Some(Self::DOOR) => {
                matches!(from, ActFrom::App | ActFrom::Agent | ActFrom::Computer)
            }
            // For the person at the app, and for what its pages have to say.
            Some(Self::APP) => matches!(from, ActFrom::App | ActFrom::Part),
            Some(Self::BRIDGE) => {
                matches!(from, ActFrom::App | ActFrom::Computer | ActFrom::Program)
            }
            // An instance of a template has its own number: every unit but `pai-tasks` that may ask at all is a part.
            Some("pai-tasks.service") => from == ActFrom::Agent,
            Some(_) => from == ActFrom::Part,
        }
    }

    /// Whether `unit` may ask under the name `source` of a computer: a paired one's is
    /// `pai-control`'s to give, a developer's program's the bridge's.
    pub fn may_name(unit: Option<&str>, source: Option<&str>) -> bool {
        // Only pai-act itself puts this source on the ring, after it has
        // recognized an answer to a call from expression.
        if source == Some(crate::LightRequest::CALLED) {
            return false;
        }
        let paired = source.is_some_and(|source| source.starts_with("control:"));
        match unit {
            Some(Self::DOOR) => source.is_none() || paired,
            Some(_) => !paired,
            None => true,
        }
    }

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn request_declaration() -> Declaration {
        Declaration::new(Self::REQUEST_TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if !Self::TURNS.contains(&self.turn.as_str()) {
            return invalid(format!(
                "turn {:?} is not one of {:?}",
                self.turn,
                Self::TURNS
            ));
        }
        if let Some(behind) = &self.behind {
            check_id("behind", behind)?;
        }
        if self.behind.is_some() && self.turn != "waits" {
            return invalid("only an ask that waits is behind another".into());
        }
        if self.why.is_some() != (self.turn == "refused") {
            return invalid("a refusal says why, and only a refusal".into());
        }
        if let Some(why) = &self.why {
            check_code("why", why)?;
        }
        Ok(())
    }
}

/// The action layer's own topics: what `declaration_of` finds for each.
pub fn brain_act_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (ActTurn::TOPIC, ActTurn::declaration()),
        (ActNow::TOPIC, ActNow::declaration()),
        (ActLibrary::TOPIC, ActLibrary::declaration()),
        (
            ActAskReply::REQUEST_TOPIC,
            ActAskReply::request_declaration(),
        ),
        (ActAskReply::TOPIC, ActAskReply::declaration()),
    ]
}
