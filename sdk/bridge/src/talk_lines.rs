//! `voice/heard` and `voice/said` as released programs read them, made from the
//! lines of the parts that hear and speak, and from the old voice's while it runs.
//! The old voice also writes the two topics itself, piece by piece, before anybody
//! can know whether a line is marked: on a lamp those never pass. On the virtual
//! lamp they do, for nobody is heard there, and the old voice's lines beside them
//! are left alone, so nothing is told twice. `voice/line` itself passes through here, with
//! the request's number put in ([`numbered`]).
//!
//! Only what was in the old topics is made: the words, that they are whole, and
//! the request, the old voice's own number or one made from the heard line's id, on
//! both so that a program can pair them. Never who spoke, or anything else
//! a line carries.
//!
//! A line marked `care` or `harm` reads as one with no words made out, and what
//! is said to it is told on neither `voice/said` nor `voice/line`. Whoever writes
//! `hearing/line` marks it: the hearing part, the old voice, or the mind for a
//! typed one. The marks are kept once for the whole bridge, from its start
//! ([`Marks`]), so a program that subscribes late misses none. An answer is told
//! only if the bridge itself heard its line: of one from before it started, and of
//! the mind's own word after a marked line that it is still here, it can't know
//! better. The lamp's notes and a task's news answer no line, and are told. What
//! the old voice had the mind word is a note by its id ([`is_note`]), told unless
//! the newest line heard is a marked one or has no words.
//!
//! A marked line looks like one with no words on every other topic too: what the
//! lamp does because of it, by the ids that grow from the line's, is not told,
//! and no message says of any line whether it had words ([`NOT_TOLD`]).
//! Whether somebody talks is told by the turn, not by the words ([`Marks::talks`]).
//! `voice/state` still says that the lamp speaks, as it does for its own notes: a
//! program must not talk over it. It never says why.
//!
//! `mind/decision` says in `withheld` that its answer is for nobody else: whatever the reason it
//! gives, neither that decision nor that answer is told ([`decided`]).

use crate::feeds::GateFrom;
use pai_bus::{Bus, Kind, Message, Subscriber};
use pai_msgs::{
    ActNow, ActRequest, ActTurn, AppCall, GateHold, HearingLine, HearingTurn, LightRequest,
    LightShow, LineBy, LineSource, MindCause, MindDecision, MindMomentReply, OwnLine, ReadAgain,
    Rules, SaidLine, Speech, SpokeKind, TalkingTo, VoiceNow, VoiceState, WorldEvent, WorldState,
};
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
    io,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// The topics told here, each with its type.
pub const TOPICS: [(&str, &str); 3] = [
    (Speech::TOPICS[0], Speech::TYPE),
    (Speech::TOPICS[1], Speech::TYPE),
    (SaidLine::TOPIC, SaidLine::TYPE),
];
const HEARD: &str = Speech::TOPICS[0];
const SAID: &str = Speech::TOPICS[1];

/// The writers of the lines, as their product units run them.
const HEARD_BY: &[pai_bus::Writer] = &[
    pai_bus::Writer::new("pai-hear.service", "pai"),
    pai_bus::Writer::new("pai-voice.service", "root"),
    pai_bus::Writer::new("pai-mind.service", "pai"),
];
const SAID_BY: &[pai_bus::Writer] = &[
    pai_bus::Writer::new("pai-speak.service", "pai"),
    pai_bus::Writer::new("pai-voice.service", "root"),
];
/// The fields that say of a line whether it had words, or of what the lamp says whether it answers
/// one: no program is told them. A hold names no line either. `hear2/turn` is the hearing part's while
/// it runs beside the old voice: its `faint` stays on the lamp as `hearing/turn`'s does (`pai_msgs::FIELDS_STAY_ON_THE_LAMP`).
/// An object left with nothing in it goes too: that it is there would say the same.
const NOT_TOLD: &[(&str, &str)] = &[
    (HearingTurn::TOPIC, "words"),
    ("hear2/turn", "words"),
    ("hear2/turn", "faint"),
    ("voice/stt", "used"),
    (VoiceState::TOPIC, "remark"),
    (VoiceState::TOPIC, "holds"),
    (VoiceNow::TOPIC, "owed"),
    (VoiceNow::TOPIC, "silent"),
    (VoiceNow::TOPIC, "heard"),
    (GateHold::TOPIC, "told_to_wait"),
    ("schedule/due", "skill"),
    ("schedule/due", "missed_skill"),
    ("schedule/due", "yours"),
    (WorldState::TOPIC, "heard.spoke_ms_ago"),
    (WorldState::TOPIC, "self.light.asked_by"),
    // The light as the lamp chose it stays on the lamp.
    (LightShow::TOPIC, "chosen"),
    (LightShow::TOPIC, "more_at_ms"),
    (Rules::TOPIC, "no_start"),
    // Why a light went back is told on `act/progress`.
    (LightRequest::TOPIC, "gone"),
    (LightShow::TOPIC, "request.gone"),
    (LightShow::TOPIC, "under.gone"),
    // Which models the lamp asks is its own matter, and so is how it came to an act.
    (MindDecision::TOPIC, "models"),
    (MindDecision::TOPIC, "acts.looked_back"),
];
/// The fields made of another one of their message, each with that one: told with it or not at all.
const MADE_OF: &[(&str, &str, &str)] = &[
    (LightShow::TOPIC, "taken_at_us", "request"),
    (LightShow::TOPIC, "under", "request"),
    (WorldState::TOPIC, "self.light_for", "self.light"),
];
/// A remark the lamp kept back is told as any line that waited past its time (contract 0.394), and in the mind's own
/// answer and decision as one that is held.
const OTHERS_TALK: &str = "others_are_talking";
/// `world/state`'s field for what the lamp's last words were, told as any other words.
const SPOKE_KIND: &str = "lamp_last_spoke_kind";
/// The topics said again and again, and at once on a change, with their beat.
const BEATS: [(&str, Duration); 3] = [
    (VoiceNow::TOPIC, VoiceNow::EVERY),
    (ActNow::TOPIC, ActNow::EVERY),
    (GateHold::TOPIC, GateHold::EVERY),
];
/// The fields that name a line as one that was heard, on the topics that tell every line alike: they
/// alone may hold a marked line's id. Any other that does says what the message is because of.
const NAMES_A_LINE: [(&str, &str); 3] = [
    (HearingTurn::TOPIC, "line"),
    ("hear2/turn", "line"),
    (WorldEvent::TOPIC, "ref"),
];
/// The fields by which an act names what it came of. One that names a line belongs to it, so what
/// becomes of an act whose line the bridge never heard is not told.
const OF_A_LINE: [&str; 4] = ["asked_by", "by_ask", "cause", "of"];
/// Who says what of the room is seen in `world/state` and `world/events`.
const WORLD: &str = "lamp_world";
/// How long after somebody spoke they still talk, and a voice was there lately, as `pai-world` has it.
const TALKS_US: u64 = 2_000_000;
const VOICE_LATELY_US: u64 = 60_000_000;
/// `world/events`' two words of it.
const TALKING: &str = "talking";
const TALKING_OVER: &str = "talking_over";
/// The line ids kept, of those told and of those marked.
const KEPT: usize = 256;
/// The wait for the topic itself, the others read without one.
const WAIT: Duration = Duration::from_millis(20);

/// The decision in `body`, and whether it says in `withheld` that its answer is for nobody else. Any
/// reason counts, one this build has no name for too.
fn decided(mut body: Value) -> Option<(MindDecision, bool)> {
    let why = body.as_object_mut()?.remove("withheld");
    let decision = serde_json::from_value(body).ok()?;
    Some((decision, why.is_some_and(|why| !why.is_null())))
}

fn marked(line: &HearingLine) -> bool {
    line.care || line.harm
}

/// The request number of the heard line `id`, one a program's JSON reader holds
/// exactly.
fn request(id: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    hasher.finish() >> 11
}

/// Whether `id` is one the old voice gives a note it hands to the mind to word, an app's line or a
/// task's news: never on `hearing/line`, whose own ids are `TAG-line-N` or `typed-`. It goes with
/// the old voice; should the form change, the notes are not told.
fn is_note(id: &str) -> bool {
    id.starts_with("voice-") && !id.contains("-line-")
}

/// The line in `id`: a "wait" is asked by `wait-<line>` (contract 0.346), any other id is itself.
fn line_of(id: &str) -> &str {
    id.strip_prefix("wait-").unwrap_or(id)
}

/// Whether `id` is a line's of `hearing/line`.
fn is_line(id: &str) -> bool {
    id.contains("-line-") || id.starts_with("typed-")
}

/// What `hearing/line` adds to `voice/heard`: a line that is over, its second
/// reading too. One with no words made out has an empty text, as the old voice
/// told it, and a marked one reads the same.
fn heard(line: &HearingLine, is_marked: bool, number: Option<u64>) -> Option<Value> {
    if !line.r#final || line.words_unknown || line.again == Some(ReadAgain::Coming) {
        return None;
    }
    let words = line.words.as_deref().filter(|_| !is_marked);
    Some(json!({
        "text": words.unwrap_or_default(),
        "finished": true,
        "request": number.unwrap_or_else(|| request(&line.line)),
    }))
}

/// What `voice/line` adds to `voice/said`: the lamp's answer, never a
/// computer's or a skill's line or one of the lamp's fixed ones.
fn said(line: &SaidLine) -> Option<Value> {
    if line.by != LineBy::Lamp || line.source != LineSource::Reply || line.text.is_empty() {
        return None;
    }
    let mut said = json!({"text": line.text, "finished": true});
    // The old voice's number, else one of the line's.
    if let Some(number) = answered(line) {
        said["request"] = number.into();
    }
    Some(said)
}

/// The number of the request `line` answers, if it answers one: its own, else the heard line's.
fn answered(line: &SaidLine) -> Option<u64> {
    line.request.or(line.answers.as_deref().map(request))
}

/// `message`, one of `voice/line`'s, with the number of the request it answers, as `voice/said` has it:
/// what speaks names the heard line alone.
fn numbered(mut message: Message) -> Message {
    let line = message.parse::<SaidLine>().ok();
    let number = line
        .filter(|line| line.request.is_none())
        .as_ref()
        .and_then(answered);
    if let Some(number) = number
        && let Ok(Value::Object(mut line)) = message.json()
    {
        line.insert("request".to_owned(), number.into());
        if let Ok(payload) = serde_json::to_vec(&line) {
            message.payload = payload;
        }
    }
    message
}

/// `message` as the old `topic` has it, saying `words`.
fn old(topic: &str, mut message: Message, words: &Value) -> Option<Message> {
    message.header.topic = topic.to_owned();
    message.header.kind = Kind::Event;
    message.header.type_name = Some(Speech::TYPE.to_owned());
    message.payload = serde_json::to_vec(words).ok()?;
    Some(message)
}

/// Line ids, the oldest first.
#[derive(Default)]
struct Ids(VecDeque<String>);

impl Ids {
    fn has(&self, id: &str) -> bool {
        self.0.iter().any(|kept| kept == id)
    }

    /// Keeps `id`; false if it was kept already.
    fn add(&mut self, id: &str) -> bool {
        if self.has(id) {
            return false;
        }
        if self.0.len() == KEPT {
            self.0.pop_front();
        }
        self.0.push_back(id.to_owned());
        true
    }
}

/// Which lines are marked, read once for every feed from the bridge's start.
pub struct Marks {
    hearing: Subscriber,
    /// The old voice's number of each line, by which its other topics name it.
    turns: Subscriber,
    numbers: VecDeque<(String, u64)>,
    /// The mind's decisions: the other lines an answer is to, and the answers
    /// it keeps back for care.
    decided: Subscriber,
    /// What is asked of `pai-act`, the turn it is given, and an app's calls: the ids that grow from
    /// a marked line.
    acts: [Subscriber; 3],
    grown: Ids,
    /// The lines that are over with no words in them. What the lamp does because of one is not told
    /// either: else a marked line would differ from it.
    wordless: Ids,
    /// What each of [`BEATS`] last told a program, and when it was published.
    last: HashMap<&'static str, (Value, u64)>,
    /// The lines heard: an answer to any other is not told, but to a note ([`is_note`]).
    known: Ids,
    marked: Ids,
    /// What answers these says a sign-in's code or account: lines, and the
    /// mind's decisions.
    secret: Ids,
    /// The newest line with words, or known to have none: when it began, and its id.
    newest: Option<(u64, String)>,
    /// When somebody last spoke: by a turn, or by a line as it is over, with words or not.
    spoke_us: Option<u64>,
    over: Ids,
}

/// A part's subscription to `line`, taken from `writers` alone on a lamp.
fn part(
    bus: &Bus,
    from: GateFrom,
    line: &str,
    type_name: &str,
    writers: &'static [pai_bus::Writer],
) -> io::Result<Subscriber> {
    match from {
        GateFrom::Service => bus.subscribe_from(line, crate::feeds::NAME, type_name, writers),
        GateFrom::Simulator => bus.subscribe_typed(line, crate::feeds::NAME, type_name),
    }
}

/// Takes the field at the dotted `path` out of `body`, from every item of a list on the way, and each
/// object that is left empty by it. An item of a list stays: how many there are is told.
fn remove(body: &mut Map<String, Value>, path: &str) -> bool {
    let Some((head, rest)) = path.split_once('.') else {
        return body.remove(path).is_some();
    };
    match body.get_mut(head) {
        Some(Value::Object(inner)) => {
            let took = remove(inner, rest);
            if took && inner.is_empty() {
                body.remove(head);
            }
            took
        }
        Some(Value::Array(items)) => items
            .iter_mut()
            .filter_map(Value::as_object_mut)
            .fold(false, |took, item| remove(item, rest) | took),
        _ => false,
    }
}

/// Tells each `why` in `value` that is [`OTHERS_TALK`] as `instead`; whether there was one.
fn why_kept_back(value: &mut Value, instead: &str) -> bool {
    let mut took = false;
    match value {
        Value::Object(body) => {
            for (field, item) in body {
                if field == "why" && item == OTHERS_TALK {
                    *item = instead.into();
                    took = true;
                } else {
                    took |= why_kept_back(item, instead);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                took |= why_kept_back(item, instead);
            }
        }
        _ => {}
    }
    took
}

/// Whether messages of `topic` may tell of a line: the lamp's own do, a program's own never. Asked
/// once for a feed, as it starts.
pub fn is_judged(topic: &str) -> bool {
    pai_msgs::declaration_of(topic).is_some() || NOT_TOLD.iter().any(|(says, _)| *says == topic)
}

/// All that is there, after waiting up to `wait` for the first.
fn drain(subscriber: &mut Subscriber, mut wait: Duration) -> Vec<Message> {
    let mut all = Vec::new();
    loop {
        match subscriber.recv(wait) {
            Ok(Some(message)) => all.push(message),
            Ok(None) => return all,
            Err(_) => {
                std::thread::sleep(WAIT);
                return all;
            }
        }
        wait = Duration::ZERO;
    }
}

impl Marks {
    pub fn on(bus: &Bus, from: GateFrom) -> io::Result<Arc<Mutex<Self>>> {
        Ok(Arc::new(Mutex::new(Self {
            hearing: part(bus, from, HearingLine::TOPIC, HearingLine::TYPE, HEARD_BY)?,
            turns: part(bus, from, HearingTurn::TOPIC, HearingTurn::TYPE, HEARD_BY)?,
            numbers: VecDeque::new(),
            decided: part(
                bus,
                from,
                MindDecision::TOPIC,
                MindDecision::TYPE,
                MindDecision::WRITERS,
            )?,
            acts: [
                part(
                    bus,
                    from,
                    ActRequest::TOPIC,
                    ActRequest::TYPE,
                    ActRequest::WRITERS,
                )?,
                part(bus, from, ActTurn::TOPIC, ActTurn::TYPE, ActTurn::WRITERS)?,
                part(
                    bus,
                    from,
                    AppCall::TOPIC,
                    AppCall::TYPE,
                    MindDecision::WRITERS,
                )?,
            ],
            grown: Ids::default(),
            wordless: Ids::default(),
            last: HashMap::new(),
            known: Ids::default(),
            marked: Ids::default(),
            secret: Ids::default(),
            newest: None,
            spoke_us: None,
            over: Ids::default(),
        })))
    }

    /// Takes in the lines and decisions there are now.
    pub fn read(&mut self) {
        for message in drain(&mut self.turns, Duration::ZERO) {
            self.spoke_us = self.spoke_us.max(Some(message.header.at_us));
            if let Ok(turn) = message.parse::<HearingTurn>()
                && let Some(number) = turn.request
                && self.number(&turn.line) != Some(number)
            {
                // It counts from one again after a new start.
                (self.numbers).retain(|(line, kept)| *line != turn.line && *kept != number);
                if self.numbers.len() == KEPT {
                    self.numbers.pop_front();
                }
                self.numbers.push_back((turn.line, number));
            }
        }
        for message in drain(&mut self.hearing, Duration::ZERO) {
            let Ok(line) = message.parse::<HearingLine>() else {
                continue;
            };
            self.known.add(&line.line);
            if line.r#final && self.over.add(&line.line) {
                self.spoke_us = self.spoke_us.max(Some(message.header.at_us));
            }
            if marked(&line) {
                self.marked.add(&line.line);
            }
            let wordless =
                line.r#final && line.words.is_none() && line.again != Some(ReadAgain::Coming);
            if wordless {
                self.wordless.add(&line.line);
            }
            // An earlier line said again is no newer one.
            if (line.words.is_some() || wordless)
                && (self.newest.as_ref()).is_none_or(|(start_us, _)| *start_us <= line.start_us)
            {
                self.newest = Some((line.start_us, line.line));
            }
        }
        for message in drain(&mut self.decided, Duration::ZERO) {
            let Some((decision, withheld)) = message.json().ok().and_then(decided) else {
                continue;
            };
            // Lines answered together: one marked marks the answer to all.
            let lines = || std::iter::once(&decision.cause_id).chain(&decision.also);
            if withheld {
                for id in lines().chain([&decision.id]) {
                    self.secret.add(id);
                }
            }
            if lines().any(|line| self.marked.has(line)) {
                for line in lines() {
                    self.marked.add(line);
                }
            }
            let unheard = |line: &String| self.unheard(line);
            if lines().all(|line| self.untold(line))
                || decision.cause == MindCause::Line && lines().any(unheard)
            {
                self.grown.add(&decision.id);
            }
        }
        for at in 0..self.acts.len() {
            for message in drain(&mut self.acts[at], Duration::ZERO) {
                if let Ok(Value::Object(body)) = message.json() {
                    self.grows(&body);
                }
            }
        }
    }

    /// Keeps the id of `body`, an ask, its turn or an app's call, if it is because of a marked line.
    fn grows(&mut self, body: &Map<String, Value>) {
        // An app's call has an id of its own, by which its answer names it, and one line.
        let call = body.get("call");
        let asked_in = call.and(body.get("line")).and_then(Value::as_str);
        let answers = asked_in.is_some_and(|line| self.unheard(line));
        let care = body.get("withheld").and_then(Value::as_str) == Some("care");
        if (answers || care || self.because("", body))
            && let Some(id) = body.get("id").or(call).and_then(Value::as_str)
        {
            self.grown.add(id);
        }
    }

    /// Whether `body` is because of a marked line, or is something that grew from one: by the ids it
    /// holds, whatever their fields are called.
    fn because(&self, topic: &str, body: &Map<String, Value>) -> bool {
        body.iter().any(|(field, value)| {
            value.as_str().map(line_of).is_some_and(|id| {
                self.grown.has(id)
                    || self.untold(id) && !NAMES_A_LINE.contains(&(topic, field.as_str()))
                    || field == "answers" && self.unheard(id)
                    || OF_A_LINE.contains(&field.as_str()) && is_line(id) && self.unheard(id)
            })
        })
    }

    /// Takes out of `value` each thing in it that is because of a marked line; whether it took any.
    fn takes_out(&self, value: &mut Value) -> bool {
        let hidden = |value: &Value| match value {
            Value::Object(body) => self.because("", body),
            Value::String(id) => self.grown.has(id),
            _ => false,
        };
        match value {
            Value::Array(items) => {
                let had = items.len();
                let line = |item: &Value| item.as_str().is_some_and(|id| self.untold(id));
                items.retain(|item| !hidden(item) && !line(item));
                let mut took = items.len() < had;
                for item in items {
                    took |= self.takes_out(item);
                }
                took
            }
            Value::Object(body) => {
                let had = body.len();
                body.retain(|_, item| !hidden(item));
                let mut took = body.len() < had;
                for item in body.values_mut() {
                    took |= self.takes_out(item);
                }
                took
            }
            _ => false,
        }
    }

    /// Whether somebody spoke within `within_us` before `at_us`, whatever the words were.
    fn spoke_within(&self, within_us: u64, at_us: u64) -> bool {
        (self.spoke_us).is_some_and(|spoke| at_us.saturating_sub(spoke) <= within_us)
    }

    /// Whether somebody talks at `at_us`: by the turn, not by the words.
    fn talks(&self, at_us: u64) -> bool {
        self.spoke_within(TALKS_US, at_us)
    }

    /// Tells in `body`, `world/state` of `at_us`, who talks by the turn.
    fn talks_in(&self, body: &mut Map<String, Value>, at_us: u64) {
        let talks = self.talks(at_us);
        let mut tell = |field: &str, value: Value| {
            if let Some(told) = body.get_mut(field) {
                *told = value;
            }
        };
        tell("someone_talking", talks.into());
        let lately = self.spoke_within(VOICE_LATELY_US, at_us);
        tell("voices_recent", u8::from(lately).into());
        // Whom a line was for is told of one that is told itself.
        if (self.newest.as_ref()).is_some_and(|(_, line)| self.untold(line)) {
            tell("talking_to", json!(TalkingTo::Unknown));
        }
        // Somebody alone in view is who talks.
        if let Some([alone]) = (body.get_mut("people"))
            .and_then(Value::as_array_mut)
            .map(Vec::as_mut_slice)
            && let Some(speaking) = alone.get_mut("speaking")
        {
            *speaking = talks.into();
        }
    }

    /// `message` of any topic but the mind's decisions, without what tells of a marked line.
    fn other_for_programs(&mut self, mut message: Message) -> Option<Message> {
        let Ok(mut body) = message.json() else {
            return Some(message);
        };
        let topic = message.header.topic.as_str();
        let mut took = false;
        if topic == WorldState::TOPIC
            && let Some(own) = body.get_mut("self").and_then(Value::as_object_mut)
            && let Some(line) = own
                .get("light")
                .and_then(|light| light["asked_by"].as_str())
            && self.untold(line_of(line))
        {
            own.remove("light");
            took = true;
        }
        for (_, field) in NOT_TOLD.iter().filter(|(of, _)| *of == topic) {
            took |= (body.as_object_mut()).is_some_and(|body| remove(body, field));
        }
        let instead = match topic == MindMomentReply::TOPIC {
            true => "held",
            false => "expired",
        };
        took |= why_kept_back(&mut body, instead);
        if topic == WorldState::TOPIC
            && let Some(kind) = body.get_mut(SPOKE_KIND)
        {
            *kind = json!(SpokeKind::Other);
            took = true;
        }
        if message.header.source == WORLD {
            // [`Talks`] tells them.
            if topic == WorldEvent::TOPIC
                && [TALKING, TALKING_OVER].contains(&body["kind"].as_str().unwrap_or_default())
            {
                return None;
            }
            if topic == WorldState::TOPIC
                && let Some(body) = body.as_object_mut()
            {
                self.talks_in(body, message.header.at_us);
                took = true;
            }
        }
        if body
            .as_object()
            .is_some_and(|body| self.because(topic, body))
        {
            // It says again and again whom the lamp answers: nobody, then.
            if topic != VoiceNow::TOPIC {
                return None;
            }
            let body = body.as_object_mut()?;
            body.insert("answers".into(), Value::Null);
            took = true;
        }
        took |= self.takes_out(&mut body);
        for (_, field, of) in MADE_OF.iter().filter(|(on, ..)| *on == topic) {
            if body
                .pointer(&format!("/{}", of.replace('.', "/")))
                .is_none()
            {
                took |= (body.as_object_mut()).is_some_and(|body| remove(body, field));
            }
        }
        if took {
            message.payload = serde_json::to_vec(&body).ok()?;
        }
        let beat = BEATS.iter().find(|(of, _)| *of == topic);
        beat.is_none_or(|(topic, every)| {
            self.in_its_beat(topic, *every, body, message.header.at_us)
        })
        .then_some(message)
    }

    /// Whether `body` of `topic`, published at `at_us`, tells something new or comes when it is due:
    /// sooner, and the same as before, it would tell that something is not told.
    fn in_its_beat(
        &mut self,
        topic: &'static str,
        every: Duration,
        mut body: Value,
        at_us: u64,
    ) -> bool {
        if let Some(body) = body.as_object_mut() {
            body.remove("at_us");
        }
        let early = (self.last.get(topic)).is_some_and(|(last, told_us)| {
            *last == body && at_us.saturating_sub(*told_us) < every.as_micros() as u64
        });
        if early && !(self.marked.0.is_empty() && self.wordless.0.is_empty()) {
            return false;
        }
        self.last.insert(topic, (body, at_us));
        true
    }

    /// The old voice's number of the line `id`.
    fn number(&self, id: &str) -> Option<u64> {
        let mut numbers = self.numbers.iter();
        numbers.find(|(line, _)| line == id).map(|(_, of)| *of)
    }

    /// Whether the line `id` is told as one with no words, and nothing that answers it.
    fn untold(&self, id: &str) -> bool {
        self.marked.has(id) || self.wordless.has(id)
    }

    /// Whether `id` is a line's that the bridge never heard, so whether it was marked is unknown.
    fn unheard(&self, id: &str) -> bool {
        !self.known.has(id) && !is_note(id)
    }

    /// Whether what answers `id` may be told: the bridge heard that line or it is a note, and
    /// nothing keeps it.
    fn may_answer(&self, id: &str) -> bool {
        let held =
            is_note(id) && (self.newest.as_ref()).is_none_or(|(_, newest)| self.untold(newest));
        !self.unheard(id) && !self.untold(id) && !self.secret.has(id) && !held
    }

    /// Whether a program may get the lamp's line: not one of its own for care,
    /// nor an answer that may not be told ([`Self::may_answer`]). One that
    /// answers no line is known by the ask it says.
    fn may_say(&self, line: &SaidLine) -> bool {
        let asked = line.ask.as_deref().and_then(|ask| ask.rsplit_once("-s"));
        let numbered = |(id, of): &(String, u64)| Some(*of) == line.request && self.untold(id);
        line.own != Some(OwnLine::Care)
            && !self.numbers.iter().any(numbered)
            && !line.ask.as_deref().is_some_and(|ask| self.grown.has(ask))
            && line.answers.as_deref().is_none_or(|id| self.may_answer(id))
            && !asked.is_some_and(|(decision, _)| self.secret.has(decision))
    }

    /// A message as programs get it: none of what tells of a marked line. Of
    /// `mind/decision` none of an answer that may not be told, whole.
    pub fn for_programs(&mut self, mut message: Message) -> Option<Message> {
        if message.header.topic != MindDecision::TOPIC {
            return self.other_for_programs(message);
        }
        let mut body = message.json().ok()?;
        let (decision, withheld) = decided(body.clone())?;
        let mut lines = std::iter::once(&decision.cause_id).chain(&decision.also);
        // One with no words among others hides nothing of theirs.
        let told = !withheld
            && !lines.clone().all(|id| self.untold(id))
            && lines.all(|id| {
                !self.marked.has(id)
                    && !self.grown.has(id)
                    && !self.secret.has(id)
                    && (decision.cause != MindCause::Line
                        || self.wordless.has(id)
                        || self.may_answer(id))
            });
        if !told {
            return None;
        }
        let fields = body.as_object_mut()?;
        fields.remove("withheld");
        for (_, field) in NOT_TOLD.iter().filter(|(of, _)| *of == MindDecision::TOPIC) {
            remove(fields, field);
        }
        if fields.get("quiet").is_some_and(|why| why == OTHERS_TALK) {
            fields.insert("quiet".to_owned(), "held".into());
        }
        message.payload = serde_json::to_vec(&body).ok()?;
        Some(message)
    }
}

/// `world/events`' "talking" and "talking_over" as programs get them, by the turn.
pub struct Talks(bool);

impl Talks {
    /// From `now_us` on: who talks already is no news.
    pub fn since(marks: &mut Marks, now_us: u64) -> Self {
        marks.read();
        Self(marks.talks(now_us))
    }

    /// The event to tell at `now_us`, if there is one.
    pub fn news(&mut self, marks: &mut Marks, now_us: u64) -> Option<Value> {
        marks.read();
        let talks = marks.talks(now_us);
        if talks == std::mem::replace(&mut self.0, talks) {
            return None;
        }
        let kind = if talks { TALKING } else { TALKING_OVER };
        Some(json!({"kind": kind, "at_us": now_us, "ref": null, "since_us": now_us}))
    }
}

/// The subscribers one topic is told from.
pub struct Talk {
    topic: &'static str,
    /// The topic itself, as it is on the bus.
    bus: Subscriber,
    /// The hearing part's lines, for `voice/heard`.
    hearing: Option<Subscriber>,
    /// The speaking part's lines, for `voice/said`.
    speaking: Option<Subscriber>,
    /// Whether the topic's own messages never pass, but the lines alone.
    by_lines: bool,
    told: Ids,
    marks: Arc<Mutex<Marks>>,
}

impl Talk {
    /// `topic`, one of [`TOPICS`].
    pub fn on(
        bus: &Bus,
        topic: &'static str,
        from: GateFrom,
        marks: Arc<Mutex<Marks>>,
    ) -> io::Result<Self> {
        Ok(Self {
            topic,
            bus: bus.subscribe(topic, crate::feeds::NAME)?,
            hearing: (topic == HEARD)
                .then(|| part(bus, from, HearingLine::TOPIC, HearingLine::TYPE, HEARD_BY))
                .transpose()?,
            speaking: (topic == SAID)
                .then(|| part(bus, from, SaidLine::TOPIC, SaidLine::TYPE, SAID_BY))
                .transpose()?,
            by_lines: from == GateFrom::Service && topic != SaidLine::TOPIC,
            told: Ids::default(),
            marks,
        })
    }

    /// The next messages of the topic, waited for a moment.
    pub fn next(&mut self) -> Vec<Message> {
        let own = drain(&mut self.bus, WAIT);
        let speaking = self.speaking.as_mut();
        let speaking = speaking.map(|speaking| drain(speaking, Duration::ZERO));
        let hearing = self.hearing.as_mut();
        let hearing = hearing.map(|hearing| drain(hearing, Duration::ZERO));
        // Read after what may answer them, so that a mark is known by then.
        let mut marks = self.marks.lock().unwrap_or_else(PoisonError::into_inner);
        marks.read();
        let mut told = Vec::new();
        for message in hearing.into_iter().flatten() {
            let by = message.header.source.as_str();
            if (by == "hear" || self.by_lines && by == "voice")
                && let Ok(line) = message.parse::<HearingLine>()
                && let Some(words) = heard(
                    &line,
                    marks.marked.has(&line.line),
                    marks.number(&line.line),
                )
                && self.told.add(&line.line)
            {
                told.extend(old(HEARD, message, &words));
            }
        }
        let lines = self.topic == SaidLine::TOPIC;
        told.extend(
            own.into_iter()
                .filter(|message| !self.by_lines && (!lines || passes(&marks, message)))
                .map(|message| if lines { numbered(message) } else { message }),
        );
        for message in speaking.into_iter().flatten() {
            if (self.by_lines || message.header.source == "speak")
                && passes(&marks, &message)
                && let Ok(line) = message.parse::<SaidLine>()
                && let Some(words) = said(&line)
            {
                told.extend(old(SAID, message, &words));
            }
        }
        told
    }
}

/// Whether a program may get `message`, one of `voice/line`'s whatever type it
/// names: all but an answer that may not be told ([`Marks::may_answer`]), and
/// the lamp's own line that goes beside an answer to a marked one.
fn passes(marks: &Marks, message: &Message) -> bool {
    let line = message.json().ok();
    line.and_then(|line| serde_json::from_value::<SaidLine>(line).ok())
        .is_some_and(|line| marks.may_say(&line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn line(more: Value) -> Value {
        let mut line = json!({
            "line": "l1", "final": true, "called": {"open": true}, "face": "f1", "faced": true,
            "start_us": 1, "words": "what is the time",
        });
        for (key, value) in more.as_object().unwrap() {
            line[key] = value.clone();
        }
        line
    }

    fn told(line: Value) -> Option<Value> {
        let line = serde_json::from_value(line).unwrap();
        heard(&line, marked(&line), None)
    }

    fn words(text: &str) -> Value {
        json!({"text": text, "finished": true, "request": request("l1")})
    }

    /// Whether `api.d.ts` has `path` in the message of `topic`, through its lists and shared types.
    fn typed(types: &str, topic: &str, path: &str) -> bool {
        let of = |text: &str| {
            let name = text.trim_start_matches("Array<");
            let end = name.find(|c: char| !c.is_alphanumeric() && c != '_');
            name[..end.unwrap_or(name.len())].to_owned()
        };
        let Some((_, message)) = types.split_once(&format!("Topic<\"{topic}\", ")) else {
            return false;
        };
        let mut name = of(message);
        path.split('.').all(|field| {
            let declared = types.split_once(&format!("export type {name} = "));
            let body = declared.and_then(|(_, body)| body.lines().next());
            let found = body.and_then(|body| {
                [": ", "?: "].iter().find_map(|is| {
                    let (_, kind) = body.split_once(&format!(" {field}{is}"))?;
                    Some(of(kind))
                })
            });
            name = found.clone().unwrap_or_default();
            found.is_some()
        })
    }

    /// The pages a program's author reads list what a program really gets: both catalogues and the
    /// types, which are made with `topics.md` from one source (`gen.py`, `LEFT_OUT`).
    #[test]
    fn the_pages_list_what_a_program_really_gets() {
        let python = include_str!("../../python/src/pai/catalog.json");
        let types = include_str!("../../js/src/api.d.ts");
        assert_eq!(python, include_str!("../../js/src/catalog.json"));
        let catalog: Value = serde_json::from_str(python).unwrap();
        let shown = |topic: &str, path: &str| {
            let said = &catalog["topics"][topic];
            let row = (said["fields"].as_array().into_iter().flatten())
                .any(|row| row["name"].as_str() == Some(path));
            let mut at = &said["example"];
            let example = path.split('.').all(|field| {
                at = at.get(0).unwrap_or(at).get(field).unwrap_or(&Value::Null);
                !at.is_null()
            });
            row || example || typed(types, topic, path)
        };
        // The way to look finds what is there.
        assert!(shown(MindDecision::TOPIC, "said") && shown(MindDecision::TOPIC, "acts.verb"));
        assert!(typed(types, MindDecision::TOPIC, "acts.verb"));
        let named: Vec<_> = [(MindDecision::TOPIC, "withheld")]
            .iter()
            .chain(NOT_TOLD)
            .chain(pai_msgs::FIELDS_STAY_ON_THE_LAMP)
            .filter(|(topic, path)| shown(topic, path))
            .collect();
        assert!(named.is_empty(), "on the pages, and not sent: {named:?}");
    }

    #[test]
    fn somebody_talks_as_long_as_pai_world_says() {
        let its_own = (pai_world::TALKING_US, pai_world::VOICES_US);
        assert_eq!((TALKS_US, VOICE_LATELY_US), its_own);
        assert_eq!(WORLD, pai_world::PUBLISHER);
    }

    #[test]
    fn a_line_that_is_over_is_heard_and_a_marked_one_as_one_with_no_words() {
        assert_eq!(told(line(json!({}))), Some(words("what is the time")));
        assert_eq!(told(line(json!({"final": false}))), None);
        assert_eq!(told(line(json!({"again": "coming"}))), None);
        let mut silent = line(json!({}));
        silent.as_object_mut().unwrap().remove("words");
        assert_eq!(told(silent.clone()), Some(words("")));
        // Nothing of it says why.
        assert_eq!(told(line(json!({"care": true}))), told(silent.clone()));
        assert_eq!(
            told(line(json!({"care": true, "harm": true}))),
            told(silent)
        );
    }

    /// What `topic` tells as `parts` say their messages in turn: each the
    /// topic, the part's name and the message.
    fn run(topic: &'static str, tag: &str, parts: &[(&str, &str, Value)]) -> Vec<Value> {
        // Short: a bus socket's path has a length limit.
        let root = std::env::temp_dir().join(format!("{tag}{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut talk = Talk::on(
            &bus,
            topic,
            GateFrom::Simulator,
            Marks::on(&bus, GateFrom::Simulator).unwrap(),
        )
        .unwrap();
        let mut publishers = Vec::new();
        let mut all = Vec::new();
        for (on, name, message) in parts {
            let declaration = match *on {
                MindDecision::TOPIC => MindDecision::declaration(),
                HearingLine::TOPIC => HearingLine::declaration(),
                SaidLine::TOPIC => SaidLine::declaration(),
                _ => Speech::declaration(),
            };
            let mut publisher = bus.publisher_declared(on, &declaration, name).unwrap();
            publisher
                .publish_json(pai_bus::monotonic_us(), message)
                .unwrap();
            publishers.push(publisher);
            for _ in 0..3 {
                all.extend(talk.next().iter().map(|message| {
                    assert_eq!(message.header.topic, topic);
                    message.json().unwrap()
                }));
            }
        }
        drop(talk);
        let _ = std::fs::remove_dir_all(root);
        all
    }

    fn hears(more: Value) -> (&'static str, &'static str, Value) {
        (HearingLine::TOPIC, "hear", line(more))
    }

    #[test]
    fn a_line_is_heard_once_whoever_of_the_two_says_it() {
        let old = json!({"text": "what is the time", "finished": true, "request": 4});
        // The old voice: its own words, and its line beside them is left alone.
        let all = run(
            HEARD,
            "th",
            &[
                (HEARD, "voice", old.clone()),
                (HearingLine::TOPIC, "voice", line(json!({}))),
                hears(json!({})),
                // Its second reading: the same line, final again.
                hears(json!({"words": "what's the time", "again": "better"})),
            ],
        );
        assert_eq!(all, [old, words("what is the time")]);
    }

    #[test]
    fn a_line_read_again_waits_for_that_reading() {
        let better = hears(json!({"words": "turn off the light", "again": "better"}));
        let all = run(
            HEARD,
            "tr",
            &[
                hears(json!({"words": "turn of the light", "again": "coming"})),
                better.clone(),
                better,
            ],
        );
        assert_eq!(all, [words("turn off the light")]);
    }

    fn says(name: &'static str, more: Value) -> (&'static str, &'static str, Value) {
        let mut said = json!({"text": "Noon.", "by": "lamp", "source": "reply"});
        for (key, value) in more.as_object().unwrap() {
            said[key] = value.clone();
        }
        (SaidLine::TOPIC, name, said)
    }

    #[test]
    fn what_is_said_to_a_marked_line_is_on_neither_topic() {
        for (topic, tag, name) in [(SAID, "ts", "speak"), (SaidLine::TOPIC, "tl", "voice")] {
            let all = run(
                topic,
                tag,
                &[
                    hears(json!({"care": true})),
                    hears(json!({"line": "l2"})),
                    says(name, json!({"answers": "l1"})),
                    says(name, json!({"answers": "l2"})),
                ],
            );
            assert_eq!(all.len(), 1, "{topic}");
        }
        let care = says("voice", json!({"text": "", "own": "care"}));
        assert_eq!(run(SaidLine::TOPIC, "to", &[care]), [] as [Value; 0]);
    }

    #[test]
    fn a_line_has_the_number_of_the_request_it_answers() {
        let parts = [
            hears(json!({})),
            says("speak", json!({"answers": "l1", "cut": true, "later": 1})),
            says("speak", json!({"answers": "l1", "request": 7})),
            says(
                "speak",
                json!({"by": "skill", "source": "exact", "app": "tea"}),
            ),
        ];
        let all = run(SaidLine::TOPIC, "nr", &parts);
        // Its question on `voice/heard`, and the answer on `voice/said`, have the same.
        assert_eq!(all[0]["request"], words("")["request"]);
        assert_eq!(
            all[0]["request"],
            run(SAID, "nq", &parts[..2])[0]["request"]
        );
        // What else it carries stays, also what this bridge doesn't know.
        assert_eq!(
            (&all[0]["cut"], &all[0]["later"]),
            (&json!(true), &json!(1))
        );
        assert_eq!(all[1]["request"], 7);
        assert_eq!(all[2].get("request"), None, "it answers nobody");
    }

    #[test]
    fn a_mark_counts_whoever_of_the_three_writes_it() {
        for (writer, tag) in [("voice", "mv"), ("mind", "mm")] {
            let marked = (
                HearingLine::TOPIC,
                writer,
                line(json!({"care": true, "harm": true})),
            );
            let answer = says("voice", json!({"answers": "l1"}));
            let all = run(SaidLine::TOPIC, tag, &[marked, answer]);
            assert_eq!(all, [] as [Value; 0], "{writer}");
        }
    }

    #[test]
    fn a_note_s_answer_is_told_once_a_line_has_been_heard() {
        let note = says("speak", json!({"answers": "voice-19b.7-0"}));
        assert_eq!(
            run(SAID, "au", std::slice::from_ref(&note)),
            [] as [Value; 0]
        );
        assert_eq!(run(SAID, "an", &[hears(json!({})), note]).len(), 1);
    }

    #[test]
    fn a_note_waits_while_the_newest_line_is_marked_or_has_no_words() {
        let note = || says("speak", json!({"answers": "voice-19b.7-0"}));
        let care = hears(json!({"care": true, "harm": true, "start_us": 5}));
        let mut sound = line(json!({"line": "l2", "start_us": 9}));
        sound.as_object_mut().unwrap().remove("words");
        let sound = (HearingLine::TOPIC, "hear", sound);
        let parts = [care.clone(), note(), sound.clone(), note()];
        assert_eq!(run(SAID, "nw", &parts), [] as [Value; 0]);
        // One with no words alone, on both topics.
        let plain = || hears(json!({"line": "l0", "start_us": 1}));
        for (topic, tag) in [(SAID, "ns"), (SaidLine::TOPIC, "nl")] {
            let parts = [plain(), sound.clone(), note()];
            assert_eq!(run(topic, tag, &parts), [] as [Value; 0], "{topic}");
        }
        let later = || hears(json!({"line": "l3", "start_us": 12}));
        assert_eq!(run(SAID, "nf", &[care, later(), note()]).len(), 1);
        assert_eq!(run(SAID, "ng", &[sound, later(), note()]).len(), 1);
    }

    #[test]
    fn an_answer_to_a_line_the_bridge_never_heard_is_not_told() {
        // Heard before the bridge started, or the mind's own "still here" after a marked line.
        for (n, unheard) in ["19b7-line-4", "typed-7-1", "n-19b.7-3", "h-19b.7-1"]
            .into_iter()
            .enumerate()
        {
            let answer = || says("speak", json!({"answers": unheard}));
            let parts = [answer(), hears(json!({"start_us": 9})), answer()];
            for (topic, tag) in [(SAID, "ua"), (SaidLine::TOPIC, "ub")] {
                assert!(
                    run(topic, &format!("{tag}{n}"), &parts).is_empty(),
                    "{unheard}"
                );
            }
        }
        // The lamp's own news answers no line.
        assert_eq!(
            run(SAID, "uc", &[says("speak", json!({"ask": "d1-s1"}))]).len(),
            1
        );
    }

    #[test]
    fn a_line_marked_while_it_is_said_stays_marked() {
        let parts = [
            hears(json!({"final": false, "care": true})),
            hears(json!({})),
            says("speak", json!({"answers": "l1"})),
        ];
        assert_eq!(run(HEARD, "ma", &parts), [words("")]);
        assert!(run(SAID, "mb", &parts).is_empty());
    }

    #[test]
    fn a_line_that_names_no_type_is_judged_too() {
        let root = std::env::temp_dir().join(format!("nt{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, GateFrom::Simulator).unwrap();
        let mut talk = Talk::on(&bus, SaidLine::TOPIC, GateFrom::Simulator, marks).unwrap();
        let mut voice = bus
            .publisher(SaidLine::TOPIC, Kind::Event, "voice")
            .unwrap();
        let care = json!({"text": "", "by": "lamp", "source": "reply", "own": "care"});
        voice.publish_json(pai_bus::monotonic_us(), &care).unwrap();
        assert!(talk.next().is_empty());
        drop(talk);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_withheld_answer_is_told_by_neither_topic_whatever_the_reason() {
        let decided = |why: &str| {
            (
                MindDecision::TOPIC,
                "mind",
                json!({"id": "d1", "cause": "line", "cause_id": "l1", "said": true,
                       "withheld": why}),
            )
        };
        // By the line it answers, and, answering none, by the ask it says.
        for (tag, answer) in [
            ("sl", json!({"answers": "l1"})),
            ("sa", json!({"ask": "d1-s1"})),
        ] {
            for why in ["sign_in", "care", "forgot", "a_reason_not_known_here"] {
                let answer = says("speak", answer.clone());
                let all = run(SAID, tag, &[hears(json!({})), decided(why), answer]);
                assert_eq!(all, [] as [Value; 0], "{tag} {why}");
            }
        }
    }

    /// A marked line, a plain question whose answer is withheld, and the same question again once
    /// nothing is: that last answer alone is told.
    #[test]
    fn the_answers_are_told_again_once_nothing_is_withheld() {
        for (topic, tag, name) in [(SAID, "ws", "speak"), (SaidLine::TOPIC, "wl", "speak")] {
            let decision = |n: u8, more: Value| {
                let mut body = json!({"id": format!("d{n}"), "cause": "line",
                    "cause_id": format!("l{n}"), "said": true});
                for (key, value) in more.as_object().unwrap() {
                    body[key] = value.clone();
                }
                (MindDecision::TOPIC, "mind", body)
            };
            let all = run(
                topic,
                tag,
                &[
                    hears(json!({"care": true})),
                    decision(1, json!({})),
                    says(name, json!({"answers": "l1", "text": "one"})),
                    hears(json!({"line": "l2"})),
                    decision(2, json!({"withheld": "care"})),
                    says(name, json!({"answers": "l2", "text": "two"})),
                    // As the end of that answer is told.
                    decision(2, json!({"withheld": "care", "over": "whole"})),
                    hears(json!({"line": "l3"})),
                    decision(3, json!({})),
                    says(name, json!({"answers": "l3", "text": "three"})),
                ],
            );
            let texts: Vec<_> = all.iter().map(|line| line["text"].clone()).collect();
            assert_eq!(texts, ["three"], "{topic}");
        }
    }

    /// The light at rest is told as the lamp shows it, without the ask a person made for it.
    #[test]
    fn the_light_at_rest_is_told_without_who_asked_for_it() {
        let root = std::env::temp_dir().join(format!("lr{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, GateFrom::Simulator).unwrap();
        let mut hearing = bus
            .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "hear")
            .unwrap();
        let mut world = bus
            .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
            .unwrap();
        let mut reads = bus.subscribe(WorldState::TOPIC, "test").unwrap();
        hearing
            .publish_json(pai_bus::monotonic_us(), &line(json!({"line": "a-line-1"})))
            .unwrap();
        let light = |more: Value| {
            let mut light = json!({"rgb": [0, 80, 0], "whose": "lamp", "ask": "k1", "drawn": true});
            for (key, value) in more.as_object().unwrap() {
                light[key] = value.clone();
            }
            json!({"seq": 1, "self": {"health": "ok", "light": light, "light_for": "somebody"}})
        };
        // A line this bridge heard, one from before it began, a touch, and nobody.
        let mut tell = |body: &Value| {
            world.publish_json(pai_bus::monotonic_us(), body).unwrap();
            let message = reads.recv(Duration::from_secs(1)).unwrap().unwrap();
            let mut marks = marks.lock().unwrap();
            marks.read();
            marks.for_programs(message).unwrap().json().unwrap()
        };
        for asked_by in [
            json!({"asked_by": "a-line-1"}),
            json!({"asked_by": "a-line-0"}),
            json!({"asked_by": "touch-1"}),
            json!({}),
        ] {
            assert_eq!(
                tell(&light(asked_by.clone())),
                light(json!({})),
                "{asked_by}"
            );
        }
        // A line that isn't told takes its light with it, and whom that is for.
        for (id, more) in [
            ("a-line-2", json!({"care": true})),
            ("a-line-3", json!({"words": null})),
        ] {
            let mut of = line(more);
            of["line"] = json!(id);
            hearing.publish_json(pai_bus::monotonic_us(), &of).unwrap();
            let body = light(json!({"asked_by": id}));
            let rest = json!({"seq": 1, "self": {"health": "ok"}});
            assert_eq!(tell(&body), rest, "{id}");
        }
        drop((reads, world, hearing, marks));
        let _ = std::fs::remove_dir_all(root);
    }

    /// What programs get of `light/show` after a line that is told and one that isn't.
    fn shown(name: &str) -> [Value; 2] {
        let root = std::env::temp_dir().join(format!("{name}{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, GateFrom::Simulator).unwrap();
        let mut hearing = bus
            .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "hear")
            .unwrap();
        let mut shows = bus
            .publisher_declared(LightShow::TOPIC, &LightShow::declaration(), "light")
            .unwrap();
        let mut reads = bus.subscribe(LightShow::TOPIC, "test").unwrap();
        let told = [("l1", json!({})), ("l2", json!({"words": null}))].map(|(id, more)| {
            let mut of = line(more);
            of["line"] = json!(id);
            hearing.publish_json(pai_bus::monotonic_us(), &of).unwrap();
            let mut show = light_show(id);
            show["chosen"] = json!({"on": true, "colour": "pink", "level": 1});
            show["request"]["gone"] = json!({"why": "stop"});
            shows.publish_json(pai_bus::monotonic_us(), &show).unwrap();
            let message = reads.recv(Duration::from_secs(1)).unwrap().unwrap();
            let mut marks = marks.lock().unwrap();
            marks.read();
            marks.for_programs(message).unwrap().json().unwrap()
        });
        drop((reads, shows, hearing, marks));
        let _ = std::fs::remove_dir_all(root);
        told
    }

    /// The person's own light with one over it that came of `line`.
    fn light_show(line: &str) -> Value {
        json!({
            "person": {"on": true, "colour": "warm", "level": 2},
            "person_at_ms": 7,
            "request": {"id": "k1", "cause": line, "light": {"on": true, "colour": "pink", "level": 2}},
            "taken_at_us": 5,
        })
    }

    #[test]
    fn light_shows_chosen_stays_on_the_lamp() {
        for told in shown("lc") {
            assert_eq!(told.get("chosen"), None, "{told}");
        }
    }

    /// What lies under a sign is told as the request over it is, and with it.
    #[test]
    fn the_light_under_a_sign_is_told_as_a_request_is() {
        let root = std::env::temp_dir().join(format!("lu{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, GateFrom::Simulator).unwrap();
        let mut hearing = bus
            .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "hear")
            .unwrap();
        let mut shows = bus
            .publisher_declared(LightShow::TOPIC, &LightShow::declaration(), "light")
            .unwrap();
        let mut reads = bus.subscribe(LightShow::TOPIC, "test").unwrap();
        for (id, more) in [("l1", json!({})), ("l2", json!({"words": null}))] {
            let mut of = line(more);
            of["line"] = json!(id);
            hearing.publish_json(pai_bus::monotonic_us(), &of).unwrap();
        }
        for (over, id) in [("l1", "l1"), ("l1", "l2"), ("l2", "l1")] {
            let under = json!({"id": "k0", "cause": id, "light": {"on": true, "colour": "blue", "level": 3}});
            let mut show = light_show(over);
            let mut want = show.clone();
            show["under"] = under.clone();
            show["under"]["gone"] = json!({"why": "stop"});
            if over == "l2" {
                let want = want.as_object_mut().unwrap();
                want.remove("request");
                want.remove("taken_at_us");
            } else if id == "l1" {
                want["under"] = under;
            }
            shows.publish_json(pai_bus::monotonic_us(), &show).unwrap();
            let message = reads.recv(Duration::from_secs(1)).unwrap().unwrap();
            let mut marks = marks.lock().unwrap();
            marks.read();
            let told = marks.for_programs(message).unwrap().json().unwrap();
            assert_eq!(told, want, "{over} {id}");
        }
        drop((reads, shows, hearing, marks));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn light_requests_gone_stays_on_the_lamp() {
        let root = std::env::temp_dir().join(format!("lg{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, GateFrom::Simulator).unwrap();
        let mut asks = bus
            .publisher(LightRequest::TOPIC, Kind::Event, "act")
            .unwrap();
        let mut reads = bus.subscribe(LightRequest::TOPIC, "test").unwrap();
        let back = json!({
            "claim": {"source": "pai-act", "priority": 1, "clock_id": "c", "until_us": 1},
            "light": {"on": true, "colour": "pink", "level": 2},
            "id": "k1",
        });
        for gone in [
            json!({"why": "stop"}),
            json!({"why": "stop", "by": "person", "by_ask": "s1"}),
        ] {
            let mut asked = back.clone();
            asked["gone"] = gone;
            asks.publish_json(pai_bus::monotonic_us(), &asked).unwrap();
            let message = reads.recv(Duration::from_secs(1)).unwrap().unwrap();
            let told = marks.lock().unwrap().for_programs(message).unwrap();
            assert_eq!(told.json().unwrap(), back);
        }
        drop((reads, asks, marks));
        let _ = std::fs::remove_dir_all(root);
    }

    /// The fields that may stand beside something that isn't always told and are made of none of it, by who looked at
    /// each. Those that are stand in [`MADE_OF`].
    const BY_THEMSELVES: &[(&str, &str)] = &[
        (
            ActNow::TOPIC,
            "head voice skills posture head.now head.waiting voice.now voice.waiting skills.now skills.waiting",
        ),
        (LightShow::TOPIC, "person person_at_ms request"),
        (
            WorldState::TOPIC,
            "people_in_view known_in_view facing_lamp someone_talking talking_to voices_recent lamp_last_spoke_ms_ago \
             lamp_last_spoke_kind conversation_open window_left_ms tasks_running privacy muted quiet_hours room at_ms seq \
             self turn here hold people air focus touch heard seen news watching_s zone air_unavailable unknown \
             self.condition self.doing self.failed_since_us self.first_start self.hand self.health self.last self.light \
             self.meeting self.mood self.motors self.passed self.posture self.ready self.ready_us \
             self.signed_out_since_us self.waiting",
        ),
    ];

    /// The fields beside each thing in `topic` that names the act or the line it came of, at every level above it.
    fn beside(topic: &str, fields: &str, within: &str) -> BTreeSet<String> {
        let paths: Vec<_> = within.split_whitespace().collect();
        let mut levels = BTreeSet::new();
        for path in &paths {
            let Some((thing, field)) = path.rsplit_once('.') else {
                continue;
            };
            if field == "ask" || OF_A_LINE.contains(&field) {
                levels.extend(thing.match_indices('.').map(|(at, _)| &thing[..at]));
                levels.insert("");
            }
        }
        let always = |field: &str| NOT_TOLD.contains(&(topic, field));
        (fields.split_whitespace().chain(paths))
            .filter(|path| levels.contains(path.rsplit_once('.').map_or("", |(above, _)| above)))
            .filter(|path| !always(path))
            .map(str::to_owned)
            .collect()
    }

    /// A new field beside something that isn't always told: whoever adds it says whether it is made of that.
    #[test]
    fn of_each_field_beside_what_may_go_somebody_has_said_what_it_is_made_of() {
        let lists = |file: &'static str| {
            (file.lines())
                .filter(|line| !line.starts_with('#'))
                .filter_map(|line| line.split_once(": "))
                .collect::<HashMap<_, _>>()
        };
        // The first part of the list: what says something of a line, or of what is done because of it.
        let looked_at = include_str!("../tests/looked_at.txt");
        let (of_lines, _) = looked_at.split_once("# Shows what the lamp does").unwrap();
        let within = lists(include_str!("../tests/looked_within.txt"));
        let mut asked = 0;
        for (topic, fields) in lists(of_lines) {
            let found = beside(
                topic,
                fields,
                within.get(topic).copied().unwrap_or_default(),
            );
            let own = (BY_THEMSELVES.iter()).filter(|(on, _)| *on == topic);
            let own = own.flat_map(|(_, fields)| fields.split_whitespace());
            let made = (MADE_OF.iter()).filter(|(on, ..)| *on == topic);
            let said: BTreeSet<_> = own
                .chain(made.map(|(_, field, _)| *field))
                .map(str::to_owned)
                .collect();
            let new: Vec<_> = found.difference(&said).collect();
            assert!(
                new.is_empty(),
                "{topic} {new:?}: made of a field beside it? Then into MADE_OF with that one, else into BY_THEMSELVES"
            );
            let gone: Vec<_> = said.difference(&found).collect();
            assert!(
                gone.is_empty(),
                "{topic} {gone:?}: no longer there, take it out"
            );
            asked += usize::from(!found.is_empty());
        }
        assert_eq!(asked, BY_THEMSELVES.len());
    }

    #[test]
    fn what_is_made_of_a_field_is_told_with_it_or_not_at_all() {
        let root = std::env::temp_dir().join(format!("mo{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, GateFrom::Simulator).unwrap();
        let mut marks = marks.lock().unwrap();
        for id in ["a-line-1", "a-line-2"] {
            marks.known.add(id);
        }
        marks.marked.add("a-line-2");
        marks.grown.add("k2");
        for (topic, field, of) in MADE_OF {
            let mut publisher = bus.publisher(topic, Kind::Event, "part").unwrap();
            let mut heard = bus.subscribe(topic, "test").unwrap();
            // Whether `field` is told beside `of` as it is here, or beside none.
            let mut told = |source: Option<Value>| {
                let mut body = json!({"seq": 1});
                for (path, value) in [(field, Some(json!(5))), (of, source)] {
                    let Some(value) = value else { continue };
                    let mut at = &mut body;
                    for step in path.split('.') {
                        at = &mut at[step];
                    }
                    *at = value;
                }
                publisher.publish_json(1, &body).unwrap();
                let message = heard.recv(Duration::from_secs(1)).unwrap().unwrap();
                let body = marks.for_programs(message).unwrap().json().unwrap();
                let there = |path: &str| {
                    body.pointer(&format!("/{}", path.replace('.', "/")))
                        .is_some()
                };
                assert_eq!(there(field), there(of), "{topic} {field}: {body}");
                there(field)
            };
            // By its line, or by the act that grew from it.
            for (name, hidden) in [
                ("asked_by", "a-line-2"),
                ("cause", "a-line-2"),
                ("ask", "k2"),
            ] {
                assert!(
                    told(Some(json!({name: "a-line-1", "on": true}))),
                    "{topic} {name}"
                );
                assert!(
                    !told(Some(json!({name: hidden, "on": true}))),
                    "{topic} {name}"
                );
            }
            assert!(!told(None), "{topic}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_lights_time_goes_with_the_light_it_belongs_to() {
        let [mut with, mut without] = shown("lt");
        for told in [&mut with, &mut without] {
            told.as_object_mut().unwrap().remove("chosen");
        }
        assert_eq!(with, light_show("l1"));
        let mut own = light_show("l2");
        for gone in ["request", "taken_at_us"] {
            own.as_object_mut().unwrap().remove(gone);
        }
        assert_eq!(without, own);
    }

    #[test]
    fn a_decision_on_a_marked_line_or_a_withheld_one_is_not_told_at_all() {
        let root = std::env::temp_dir().join(format!("dd{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, GateFrom::Simulator).unwrap();
        let mut hearing = bus
            .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "hear")
            .unwrap();
        let mut decides = bus
            .publisher_declared(MindDecision::TOPIC, &MindDecision::declaration(), "mind")
            .unwrap();
        let mut reads = bus.subscribe(MindDecision::TOPIC, "test").unwrap();
        for more in [json!({"care": true}), json!({"line": "l2"})] {
            hearing
                .publish_json(pai_bus::monotonic_us(), &line(more))
                .unwrap();
        }
        let mut told = |more: Value| {
            let mut body = json!({"id": "d1", "cause": "line", "said": true});
            for (key, value) in more.as_object().unwrap() {
                body[key] = value.clone();
            }
            decides
                .publish_json(pai_bus::monotonic_us(), &body)
                .unwrap();
            let message = reads.recv(Duration::from_secs(1)).unwrap().unwrap();
            let mut marks = marks.lock().unwrap();
            marks.read();
            let message = marks.for_programs(message);
            message.map(|message| message.json().unwrap())
        };
        assert_eq!(told(json!({"cause_id": "l1"})), None);
        assert_eq!(told(json!({"cause_id": "l2", "withheld": "sign_in"})), None);
        // Whatever its reason and its cause.
        for why in ["care", "forgot", "a_reason_not_known_here"] {
            let kept = json!({"id": "d2", "cause_id": "l3", "cause": "moment", "withheld": why});
            assert_eq!(told(kept), None, "{why}");
        }
        // One with none goes on, and which models it asked stays on the lamp.
        let kept = json!({"id": "d3", "cause_id": "l4", "cause": "moment", "models": ["a", "b"]});
        assert_eq!(
            told(kept),
            Some(json!({"id": "d3", "cause_id": "l4", "cause": "moment", "said": true}))
        );
        // Nor how it came to an act, of each of them; the acts are told.
        let acts = json!([
            {"actor": "light", "verb": "set", "setting": "red", "looked_back": true},
            {"actor": "body", "verb": "nod"},
            {"actor": "voice", "verb": "say", "looked_back": true},
        ]);
        let acts = told(json!({"cause_id": "l5", "cause": "moment", "acts": acts}));
        assert_eq!(
            acts.unwrap()["acts"],
            json!([
                {"actor": "light", "verb": "set", "setting": "red"},
                {"actor": "body", "verb": "nod"},
                {"actor": "voice", "verb": "say"},
            ])
        );
        drop((reads, decides, hearing, marks));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_line_answered_with_a_marked_one_hides_the_answer() {
        let decided = json!({
            "id": "d1", "cause": "line", "cause_id": "l1", "also": ["l2"], "said": true,
        });
        let all = run(
            SAID,
            "am",
            &[
                (HearingLine::TOPIC, "hear", line(json!({"care": true}))),
                (HearingLine::TOPIC, "hear", line(json!({"line": "l2"}))),
                (MindDecision::TOPIC, "mind", decided),
                says("speak", json!({"answers": "l2"})),
            ],
        );
        assert_eq!(all, [] as [Value; 0]);
    }

    #[test]
    fn a_line_with_no_words_hides_its_own_answer_alone() {
        let mut sound = line(json!({}));
        sound.as_object_mut().unwrap().remove("words");
        let decided = json!({
            "id": "d1", "cause": "line", "cause_id": "l2", "also": ["l1"], "said": true,
        });
        let parts = [
            (HearingLine::TOPIC, "hear", sound),
            says("speak", json!({"answers": "l1"})),
            hears(json!({"line": "l2"})),
            (MindDecision::TOPIC, "mind", decided),
            says("speak", json!({"answers": "l2", "ask": "d1-s1"})),
        ];
        let all = run(SAID, "aw", &parts);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0]["request"], request("l2"));
    }

    /// What programs get of `topic` on a lamp with the old voice, which heard `line` and answered
    /// it: it writes both topics itself, piece by piece, and the lines beside them.
    fn of_the_old_voice(topic: &'static str, tag: &str, line: Value) -> Vec<Value> {
        let root = std::env::temp_dir().join(format!("{tag}{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, GateFrom::Simulator).unwrap();
        let mut talk = Talk::on(&bus, topic, GateFrom::Simulator, marks).unwrap();
        talk.by_lines = true;
        let piece =
            |text: &str, finished: bool| json!({"text": text, "finished": finished, "request": 7});
        let answer = json!({"text": "It is noon.", "by": "lamp", "source": "reply", "request": 7,
            "answers": "l1"});
        let turn = json!({"line": "l1", "state": "ended", "since_us": 2, "request": 7});
        let mut all = Vec::new();
        for (on, declaration, message) in [
            (HEARD, Speech::declaration(), piece("what is", false)),
            (
                HEARD,
                Speech::declaration(),
                piece("what is the time", true),
            ),
            (HearingTurn::TOPIC, HearingTurn::declaration(), turn),
            (HearingLine::TOPIC, HearingLine::declaration(), line),
            (SAID, Speech::declaration(), piece("It is", false)),
            (SAID, Speech::declaration(), piece("It is noon.", true)),
            (SaidLine::TOPIC, SaidLine::declaration(), answer),
        ] {
            let mut voice = bus.publisher_declared(on, &declaration, "voice").unwrap();
            voice
                .publish_json(pai_bus::monotonic_us(), &message)
                .unwrap();
            all.extend(talk.next().iter().map(|message| message.json().unwrap()));
        }
        drop(talk);
        let _ = std::fs::remove_dir_all(root);
        all
    }

    #[test]
    fn the_old_voice_s_words_come_once_their_line_is_known() {
        let told = |text: &str| json!({"text": text, "finished": true, "request": 7});
        let plain = || line(json!({}));
        assert_eq!(
            of_the_old_voice(HEARD, "oh", plain()),
            [told("what is the time")]
        );
        assert_eq!(of_the_old_voice(SAID, "os", plain()), [told("It is noon.")]);
        let mut silent = plain();
        silent.as_object_mut().unwrap().remove("words");
        let marked = || line(json!({"care": true}));
        assert_eq!(of_the_old_voice(HEARD, "om", marked()), [told("")]);
        assert_eq!(of_the_old_voice(HEARD, "ow", silent.clone()), [told("")]);
        for line in [marked(), silent] {
            assert!(of_the_old_voice(SAID, "on", line.clone()).is_empty());
            assert!(of_the_old_voice(SaidLine::TOPIC, "ol", line).is_empty());
        }
    }

    /// As any line that waited past its time (contract 0.394), each as its part says it.
    #[test]
    fn a_remark_kept_back_is_told_as_any_other_that_waited() {
        let root = std::env::temp_dir().join(format!("kb{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, GateFrom::Simulator).unwrap();
        let told = |topic: &str, message: Value| {
            assert!(is_judged(topic), "{topic}");
            let mut publisher = bus.publisher(topic, Kind::Event, "part").unwrap();
            let mut heard = bus.subscribe(topic, "test").unwrap();
            publisher.publish_json(1, &message).unwrap();
            let message = heard.recv(Duration::from_secs(1)).unwrap().unwrap();
            let message = marks.lock().unwrap().for_programs(message).unwrap();
            message.json().unwrap()
        };
        let end = |why: &str| {
            json!({"id": "d5-1-s1", "status": "stopped", "kind": "speech", "what": "say", "cause": "d5-1",
                "heard": 0, "why": why, "began": false, "at_us": 9_000_000, "took_ms": 6_000})
        };
        let passed = |why: &str| json!({"self": {"passed": [{"ask": "d5-1-s1", "act": "say", "outcome": "dropped", "why": why}]}});
        let moment = |why: &str| json!({"taken": [], "why": why});
        let expired = [end("expired"), passed("expired"), moment("held")];
        let topics = ["act/progress", WorldState::TOPIC, MindMomentReply::TOPIC];
        for (at, sent) in [end(OTHERS_TALK), passed(OTHERS_TALK), moment(OTHERS_TALK)]
            .into_iter()
            .enumerate()
        {
            let (topic, other) = (topics[at], expired[at].clone());
            assert_eq!(told(topic, sent), told(topic, other.clone()), "{topic}");
            assert_eq!(told(topic, other.clone()), other, "{topic}");
        }
        let decision = |why: &str| json!({"id": "d5-1", "cause": "moment", "cause_id": "m5", "said": false, "quiet": why});
        assert_eq!(
            told(MindDecision::TOPIC, decision(OTHERS_TALK)),
            decision("held")
        );
        // Any other reason goes on as it was said.
        for (topic, other) in [
            ("act/progress", end("user_interrupted")),
            (MindDecision::TOPIC, decision("superseded")),
        ] {
            assert_eq!(told(topic, other.clone()), other, "{topic}");
        }
    }

    /// The word is the lamp's own: renamed there, it has to be renamed here.
    #[test]
    fn the_parts_say_it_by_the_word_that_is_looked_for() {
        let word = format!("const OTHERS_TALK: &str = \"{OTHERS_TALK}\";");
        for part in [
            "speak/src/desk.rs",
            "act/src/turns.rs",
            "mind/src/moment.rs",
        ] {
            let file = format!("{}/../../os/crates/{part}", env!("CARGO_MANIFEST_DIR"));
            assert!(
                std::fs::read_to_string(&file).unwrap().contains(&word),
                "{part}"
            );
        }
    }

    #[test]
    fn what_holds_a_hidden_id_is_not_told_whatever_its_field_is_called() {
        let root = std::env::temp_dir().join(format!("hi{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, GateFrom::Simulator).unwrap();
        let mut marks = marks.lock().unwrap();
        marks.known.add("l1");
        marks.known.add("19b7-line-5");
        marks.marked.add("l1");
        marks.grown.add("t1-1");
        let mut told = |topic: &str, message: Value| {
            let mut publisher = bus.publisher(topic, Kind::Event, "part").unwrap();
            let mut heard = bus.subscribe(topic, "test").unwrap();
            publisher.publish_json(1, &message).unwrap();
            let message = heard.recv(Duration::from_secs(1)).unwrap().unwrap();
            marks.for_programs(message).map(|told| told.json().unwrap())
        };
        for field in ["id", "ask", "ref", "cause", "whatever"] {
            let ended = json!({field: "t1-1", "status": "done"});
            assert_eq!(told("a/b", ended), None, "{field}");
        }
        // A line that starts a program had words.
        let starts = json!({"line": "l1", "app": "tea", "phrase": "tea time"});
        assert_eq!(told("apps/trigger", starts), None);
        for (topic, field) in NAMES_A_LINE {
            let named = json!({field: "l1"});
            assert_eq!(told(topic, named.clone()), Some(named));
        }
        assert_eq!(
            told(
                "a/b",
                json!({"now": {"by": "t1-1"}, "all": ["t1-1", "t2-1"], "n": 1})
            ),
            Some(json!({"all": ["t2-1"], "n": 1}))
        );
        // An act belongs to its line, also one from before the bridge started; what no line asked for
        // is told.
        for field in OF_A_LINE {
            for unheard in ["19b7-line-4", "typed-7-1", "wait-19b7-line-4", "wait-l1"] {
                assert_eq!(told("act/progress", json!({field: unheard})), None);
            }
            for other in ["touch-3000000", "d4-1", "19b7-line-5", "wait-19b7-line-5"] {
                let act = json!({field: other});
                assert_eq!(told("act/progress", act.clone()), Some(act), "{other}");
            }
        }
        // Whom the lamp answers is nobody, and that an answer is owed would say that there was a line.
        let owed = json!({"answers": "l1", "at_us": 1, "owed": true});
        let nobody = json!({"answers": null, "at_us": 1});
        assert_eq!(told(VoiceNow::TOPIC, owed), Some(nobody));
        // Nor that it stands still, and how much of it was heard.
        let silent = json!({"answers": "19b7-line-5", "at_us": 1, "silent": true, "heard": 14});
        let answers = json!({"answers": "19b7-line-5", "at_us": 1});
        assert_eq!(told(VoiceNow::TOPIC, silent), Some(answers));
        // "Wait" was a word, in whichever line it was said: nothing is held, and that is all.
        // Said again unchanged within its second, it would be told once: two scopes here.
        for (line, scope) in [("l1", "talk"), ("l2", "body")] {
            let waits = json!({"scopes": [scope], "told_to_wait": {"line": line, "since_us": 1}});
            assert_eq!(
                told(GateHold::TOPIC, waits),
                Some(json!({"scopes": [scope]}))
            );
        }
        // A marked line's own id in a list.
        let lines = json!({"of": ["l1", "l2"], "n": 1});
        assert_eq!(told("a/b", lines), Some(json!({"of": ["l2"], "n": 1})));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn many_pieces_of_the_old_voice_come_at_once() {
        let root = std::env::temp_dir().join(format!("tm{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut talk = Talk::on(
            &bus,
            SAID,
            GateFrom::Simulator,
            Marks::on(&bus, GateFrom::Simulator).unwrap(),
        )
        .unwrap();
        let mut voice = bus
            .publisher_declared(SAID, &Speech::declaration(), "voice")
            .unwrap();
        for n in 0..50 {
            let piece = json!({"text": n.to_string(), "finished": false});
            voice.publish_json(pai_bus::monotonic_us(), &piece).unwrap();
        }
        // Far under a wait for each.
        assert_eq!(talk.next().len(), 50);
        drop(talk);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn only_the_lamp_s_answers_are_said() {
        // The answer to a heard line carries that line's number.
        let answer = says("speak", json!({"answers": "l1"})).2;
        assert_eq!(
            said(&serde_json::from_value(answer).unwrap()).unwrap()["request"],
            words("")["request"]
        );
        assert!(request("l1") < 1 << 53 && request("l1") != request("l2"));
        let spoken = |by: &str, source: &str| {
            said(
                &serde_json::from_value(
                    says("speak", json!({"by": by, "source": source, "request": 7})).2,
                )
                .unwrap(),
            )
        };
        assert_eq!(
            spoken("lamp", "reply"),
            Some(json!({"text": "Noon.", "finished": true, "request": 7}))
        );
        for (by, source) in [
            ("computer", "exact"),
            ("skill", "exact"),
            ("lamp", "cached"),
            ("lamp", "recording"),
            ("lamp", "exact"),
        ] {
            assert_eq!(spoken(by, source), None, "{by} {source}");
        }
    }
}
