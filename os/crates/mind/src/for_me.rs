//! Was this line said to the lamp? One short question of its own to the stream's model, or with `--judge talk`, as on the lamp,
//! to the talk's ([`YOURS_FIRST`]), one word
//! back (the one mind, step 3). Its words are `for_me.md`; what it is told is the line and what
//! the room was like as it was said. A line with the lamp's name or a hand on it is for the lamp
//! already, and nobody is asked.
//!
//! At a pause in a line still open the same is asked of the words so far, and beside it whether they
//! have finished (`at_a_pause.md`): two short questions at once. In one, each answer was worse
//! (hear-m2, #12964, 25 Dec).
//!
//! It only says what the model answered. No answer is told as no answer, never as a yes or a no:
//! what then happens to the line is the caller's.
use crate::model::{A_WORD, Ask, Model, Piece, Taken};
use pai_msgs::{
    CallKind, FACED_BEFORE_US, HearingLine, SaidBy, SeenTurned, WorldEventKind, WorldView,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::Duration;
use tokio::sync::mpsc;

/// The question.
pub const QUESTION: &str = include_str!("for_me.md");
/// The same question, with what goes on from the lamp's own words first: asked of the talk's model where that is asked
/// ([`super::call::run::Asking::talks`]). In the words above it let go of lines right after the lamp's own, 16 of 24;
/// in these of none (Quiet 2's words, Bench M2 (b)'s count, #12992, 26 Dec).
pub const YOURS_FIRST: &str = include_str!("for_me_yours.md");
/// What it says instead when a noise is likelier than speech. Asked who somebody spoke to, the
/// model named one for 20 of 20 noises of the lamp's motors, whatever it was told of the sound; asked so, for 4
/// (core-loop-m2's words and count on #12964, 26 Dec). With nothing from the ears it is asked as ever.
const OR_NOBODY: [(&str, &str); 2] = [
    (
        "Somebody in the room just said something. Decide who it was said to.",
        "You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all.",
    ),
    (
        "Answer with one word: lamp, person, phone, self, pet or radio.",
        "Answer with one word: lamp, person, phone, self, pet, radio, or nobody when no person said it.",
    ),
];

/// A timed reading from the start of the line, with speech on either side of the name.
pub const CALLER_WORDS: &str = include_str!("caller_words.md");
/// Whether what it heard over its own voice was that voice ([`own_words`]).
const OWN_WORDS: &str = include_str!("own_words.md");
/// Whether a sound like "stop" over its own voice was a stop or a "wait", and whether it was that voice ([`told_to_stop`]).
const STOP_WORD: &str = include_str!("stop_word.md");
const OWN_WORD: &str = include_str!("own_word.md");
/// Whether they answer what the lamp asked ([`answers_it`]).
pub const ANSWERS: &str = include_str!("answers.md");
/// The same question where its last words were an answer to somebody: whether they go on with that talk ([`answers_it`]).
pub const TALKS_ON: &str = include_str!("talks_on.md");
/// Whether a line goes on with the one before it ([`goes_on`]).
const GOES_ON: &str = include_str!("goes_on.md");
/// The question at a pause.
pub const AT_A_PAUSE: &str = include_str!("at_a_pause.md");
/// The same for the talk's model, in the order a listener goes by: are the words whole as they stand, and only if not,
/// are they in the middle of it (core-loop-m2's words and count, #12992, 27 Dec).
pub const AT_A_PAUSE_YOURS: &str = include_str!("at_a_pause_yours.md");
/// Asked instead once the model has said that they hadn't finished and it stayed silent: whether to go on waiting, or to
/// say something now (core-loop-m2's words and count, #12964, 26 Dec).
pub const AT_A_LONGER_PAUSE: &str = include_str!("at_a_longer_pause.md");

/// What stands for words of the lamp's that the list doesn't tell.
const UNTOLD: &str = "(your words aren't told here)";

/// Who said something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    Lamp,
    /// Somebody told apart from the others by a passing id, such as the face the eyes saw saying it
    /// (`hearing/line`'s `face`), or the number of their voice (its `sound.voice`): never told, only
    /// as "voice A".
    Voice(String),
    /// Nobody was seen saying it.
    Somebody,
}

/// Something said before the line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Before {
    /// The world's event number. A line's age changes between pause and final.
    pub event: u64,
    pub ago_s: u64,
    pub who: Who,
    pub words: String,
}

/// What the lamp said, and nobody has said a word since: a question of its own, or what it answered somebody.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waits {
    pub said: String,
    /// None while its last words have only just sounded, and aren't in the room's list.
    pub ago_s: Option<u64>,
    /// Who had said what it answered, and their words. None where it spoke of its own accord.
    pub to: Option<(Who, String)>,
}

/// How the one who spoke stood to the lamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turned {
    /// They turned to it as they began.
    AsTheyBegan,
    /// They faced it before that too.
    Already,
    /// They didn't look at it: by their eyes where those were read, else by their head ([`pai_msgs::Face::turned_to_lamp`]).
    /// Whoever faces it and reads their screen is here too, so it isn't told as turned away.
    Away,
}

/// What the eyes can say of who is here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// How many faces they see.
    Faces(usize),
    /// The camera may not look.
    Shut,
    /// It may, and there is no look to go by.
    NotKnown,
}

/// What was heard in a line's sound beside its words, by the lamp's two other models of sound.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sounds {
    /// The strongest hearing of the name: milliseconds from the first speech
    /// (negative when heard just before it) and the detector's score.
    pub name: Option<(i64, f32)>,
    /// It sounded like "stop" or "wait", and the lamp went still for it.
    pub stop: bool,
    /// Voice state at the start, even when no words of the lamp's are available.
    pub over_words: bool,
}

/// The line, and the room as it was said.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub words: String,
    pub who: Who,
    /// None when that wasn't seen.
    pub turned: Option<Turned>,
    pub view: View,
    /// What was said before it, the lamp's own words too, in any order.
    pub before: Vec<Before>,
    pub sounds: Sounds,
    /// How sure the ears are that a person spoke in it, in hundredths (`hearing/line`'s `person_sure`).
    pub person_sure: Option<u8>,
    /// How sure the ear is by their voice alone that they had finished, in hundredths (`hearing/line`'s `sound.finished`). Only
    /// for the question whether they have.
    pub sounded_finished: Option<u8>,
    /// Length of speech in the sound, if measured.
    pub speech_ms: Option<u32>,
    /// What the lamp itself was saying as the line was heard: its last words aren't among those before until it is over.
    pub saying: Option<String>,
    /// It had said all of that before they began: their words were read from sound further back (`hearing/line`'s `read_from_us`).
    /// Whose the words are hangs on that sound; whether somebody answers it, or speaks over it, on when they began.
    pub said_before: bool,
    /// What it said from the line's start to its end, also behind their last sound: all of that is in the sound its words were
    /// read from. Only for the question whether they are its own ([`own_words`]).
    pub until_its_end: Option<String>,
    /// Whether the sentence it was in then is a question.
    pub asking: bool,
    /// What the lamp has said that isn't among those before yet, up to where [`Self::saying`] begins: an answer is in the room's list
    /// only once it is over, and whoever goes on with it behind its last word looked like somebody nobody had spoken to
    /// (#13006, 27 Dec).
    pub so_far: Option<String>,
    /// What the lamp said, while somebody may still go on with it ([`waits`]). Only for the question whom a line was said to.
    pub waits: Option<Waits>,
    /// In which language `words` were read, and what the reader told another language had of the same sound (contract 0.540).
    pub other_reading: Option<(String, pai_msgs::OtherReading)>,
}

/// Room evidence for a provisional verdict. Keep neither the words of earlier
/// lines nor their changing ages. The world numbers each event once.
#[derive(Debug, PartialEq)]
pub(crate) struct Room {
    who: Who,
    turned: Option<Turned>,
    view: View,
    sounds: Sounds,
    before: Vec<(u64, Who)>,
    words: String,
    other_words: Option<String>,
    saying: Option<String>,
    waits: bool,
    overlap: Option<String>,
    noise: Option<u8>,
    oldest: Option<u64>,
    forgot_us: Option<u64>,
}

impl Sounds {
    /// Both facts as told in the question: milliseconds and hundredths.
    fn name_heard(self) -> Option<(i64, f32)> {
        self.name.map(|(at, score)| (at, (score * 100.0).round()))
    }
}

impl Room {
    pub(crate) fn asked_with(&self, words: &str) -> bool {
        crate::aloud::same_words(&self.words, words)
    }

    /// Only the shared window and new speech count. A head turn can evict
    /// an old utterance from a full list without changing the conversation.
    pub(crate) fn still_applies(&self, now: &Self, same_source: bool) -> bool {
        let gone = self
            .before
            .partition_point(|(event, _)| now.oldest.is_some_and(|oldest| *event < oldest));
        self.forgot_us == now.forgot_us
            && self.asked_with(&now.words)
            && match (&self.other_words, &now.other_words) {
                (Some(then), Some(now)) => crate::aloud::same_words(then, now),
                (then, now) => then == now,
            }
            && self.noise == now.noise
            && self.overlap == now.overlap
            && self.saying == now.saying
            && self.waits == now.waits
            && self.turned == now.turned
            && self.view == now.view
            && self.sounds.stop == now.sounds.stop
            && self.sounds.name_heard() == now.sounds.name_heard()
            && self.same_speakers(gone, now, same_source)
    }

    /// The judge knows voice A and B, never the tracking IDs.
    fn same_speakers(&self, gone: usize, now: &Self, same_source: bool) -> bool {
        let shared = &self.before[gone..];
        if shared.len() != now.before.len() {
            return false;
        }
        if self.who == now.who && shared == now.before {
            return true;
        }
        let (mut old, mut new) = (Voices::default(), Voices::default());
        // An expired line may have been the only link from a voice to
        // its face. Compare the remaining conversation alone then. If
        // the source itself changed, also check whether it switched
        // away from (or back to) the speaker of an expired line.
        if !same_source {
            for (_, who) in &self.before[..gone] {
                old.told(who);
                new.told(who);
            }
        }
        for ((event, who), (other, speaker)) in shared.iter().zip(&now.before) {
            if event != other || old.told(who) != new.told(speaker) {
                return false;
            }
        }
        old.told(&self.who) == new.told(&now.who)
    }
}

impl Heard {
    fn stop_while_speaking(&self) -> bool {
        self.sounds.stop && (self.sounds.over_words || self.over_its_voice())
    }

    /// The lamp said something from when they began on.
    fn over_its_voice(&self) -> bool {
        self.saying.is_some() && !self.said_before
    }

    /// Compare exactly what the judge saw, including rounding. A duration
    /// on its own changes nothing when the lamp was quiet.
    fn overlap(&self) -> Option<String> {
        self.stop_while_speaking().then(|| {
            let mut fact = "You were speaking when this sound came".to_owned();
            if let Some(ms) = self.speech_ms {
                let _ = write!(fact, " and {}", crate::held::speech_duration(ms));
            }
            fact.push('.');
            fact
        })
    }

    pub(crate) fn room(&self, world: &WorldView) -> Room {
        let list = world.happened.as_ref();
        Room {
            oldest: list
                .and_then(|list| list.reaches_back_to())
                .map(|entry| entry.n),
            forgot_us: list.and_then(|list| list.forgot_us),
            who: self.who.clone(),
            words: self.words.clone(),
            other_words: (self.other_reading.as_ref()).map(|(_, other)| other.words.clone()),
            saying: self.saying.clone(),
            waits: self.waits.is_some(),
            overlap: self.overlap(),
            noise: noise_likelier(self.person_sure),
            turned: self.turned,
            view: self.view,
            sounds: self.sounds,
            before: self
                .before
                .iter()
                .map(|line| (line.event, line.who.clone()))
                .collect(),
        }
    }

    /// The line, over at `over_us`, with what `world/state` has of the room: all it still tells of
    /// what was said before, a line of self-harm (`care`) and the answer to it too: without them
    /// the next line of such a talk looks like one for somebody else. None without words, as nobody
    /// can say whom a sound was for.
    pub fn of(line: &HearingLine, over_us: u64, world: &WorldView) -> Option<Self> {
        let words = line.words.clone()?;
        let entries = || {
            let list = world.happened.iter().flat_map(|list| &list.entries);
            list.filter(move |entry| entry.at_us <= over_us)
        };
        let before = entries().filter_map(|entry| {
            let (who, words) = match (&entry.heard, &entry.said) {
                (Some(heard), _) if entry.r#ref.as_ref() != Some(&line.line) => {
                    let voice = heard.sound.and_then(|sound| sound.voice);
                    let who = who_said(heard.said_by(), voice, world);
                    (who, heard.words.clone()?)
                }
                // The voice's own line of care is in the list without its words.
                (_, Some(said)) if said.text.is_empty() => (Who::Lamp, UNTOLD.to_owned()),
                (_, Some(said)) => (Who::Lamp, said.text.clone()),
                _ => return None,
            };
            let ago_s = (over_us - entry.at_us) / 1_000_000;
            Some(Before {
                event: entry.n,
                ago_s,
                who,
                words,
            })
        });
        let voice = line.sound.and_then(|sound| sound.voice);
        let who = who_said(line.said_by(), voice, world);
        let turned = || {
            // Of the face seen saying this very line: a voice alone can be another's, much alike.
            line.face.as_ref()?;
            let Who::Voice(track) = &who else { return None };
            let last = entries().rev().find(|entry| {
                matches!(
                    entry.kind,
                    WorldEventKind::Facing | WorldEventKind::FacingAway
                ) && entry.r#ref.as_ref() == Some(track)
            });
            let them = world.people.iter().find(|person| person.track == *track);
            let began_us = line.start_us.saturating_sub(FACED_BEFORE_US);
            // Could the eyes tell it as they began, and ever since the turn or that beginning? `pai-world` says since when they
            // can't, and since when they can again, also of somebody who has left the picture. How they stand now says nothing
            // of a moment nobody saw.
            let (unsure, again) = match (last, them) {
                (Some(turn), _) => (turn.unsure_us, turn.again_us),
                (None, them) => (None, them.and_then(|person| person.again_us)),
            };
            if unsure.is_some_and(|us| us < began_us) || again.is_some_and(|us| us >= began_us) {
                return None;
            }
            match last.map(|entry| (entry.kind, entry.since_us >= began_us)) {
                Some((WorldEventKind::Facing, true)) => Some(Turned::AsTheyBegan),
                Some((WorldEventKind::Facing, false)) => Some(Turned::Already),
                // They turned away while they spoke: neither is so of the whole line.
                Some((_, true)) => None,
                Some((_, false)) => Some(Turned::Away),
                // No turn is told any more: as they stand now is how they stood.
                None => {
                    them.and_then(pai_msgs::WorldPerson::seen_turned)
                        .map(|turned| match turned {
                            SeenTurned::To => Turned::Already,
                            SeenTurned::Away => Turned::Away,
                        })
                }
            }
        };
        let signals = world.signals.as_ref();
        let faces = signals.and_then(|signals| signals.faces.as_ref());
        Some(Self {
            turned: turned(),
            words,
            view: match (signals.map(|signals| signals.camera), faces) {
                (Some(false), _) => View::Shut,
                (_, Some(look)) => View::Faces(look.it.faces.faces.len()),
                _ => View::NotKnown,
            },
            before: before.collect(),
            who,
            sounds: Sounds::default(),
            sounded_finished: line.sound.as_ref().and_then(|sound| sound.finished),
            speech_ms: line.sound.map(|sound| sound.for_ms),
            person_sure: line.person_sure,
            saying: None,
            said_before: false,
            until_its_end: None,
            asking: false,
            so_far: None,
            waits: None,
            other_reading: line.language.clone().zip(line.other_reading.clone()),
        })
    }
}

/// What the lamp waits to have gone on with as `line` is said, if nobody has said anything since its last words, and those
/// were said to the end. While the talk is open (`conversation_open`) that is its last answer to somebody, also behind what
/// it added to that of its own accord: a friend tells a thing in more than one sentence, and "My cat died." "I'm so sorry."
/// "She was sixteen." went to nobody (the test lamp, 29 Dec). Once that talk is over, what follows by day is mostly a murmur
/// out of a meeting: 24 of 24 on 28 Dec, begun 20 s and more after its words. Else it is a question its last words were.
/// What it said unasked and asks nothing isn't waited on: that is often said into others' talk, and then the next line is
/// theirs. Its last words are the end of `so_far` ([`Heard::so_far`]) while the room's list doesn't have them yet. Whoever
/// speaks next has answered it, or has gone on with something else, and then it has lapsed, as among people: left open until
/// somebody answered, it stood over a hundred lines of others' talk a day, a minute and more after it. No time ends a
/// question. A sound that was nobody's words, or the lamp's own voice come back, is nobody speaking.
pub(crate) fn waits(
    line: &HearingLine,
    over_us: u64,
    world: &WorldView,
    so_far: Option<&str>,
) -> Option<Waits> {
    use pai_msgs::SaidTo;
    // As `aloud::same_words` has them: each language writes its own.
    let is_question = |words: &str| words.trim_end().ends_with(['?', '？', '؟']);
    let list = world
        .happened
        .as_ref()
        .map(|happened| &happened.entries[..]);
    let list = list.unwrap_or_default();
    // The last word on a line may stand in an entry of its own.
    let nobodys = |of: &Option<String>| {
        let said_to = list.iter().rev().filter(|one| one.r#ref == *of);
        said_to
            .filter_map(|one| one.said_to)
            .next()
            .is_some_and(|to| matches!(to, SaidTo::Own | SaidTo::Nobody))
    };
    if let Some(own) = so_far {
        if is_question(own) {
            return Some(Waits {
                said: own.to_owned(),
                ago_s: None,
                to: None,
            });
        }
        // In an open talk its words just said are an answer too, a long one of a story as well: the line behind them goes on
        // with it as often as not (the second line into its own story: 9 of 20 taken, #13321). What it answers is the newest
        // words of somebody in the list, if they were said to the lamp. Were they others' talk, somebody has spoken since, and
        // told as what it had answered, the next line of that talk would go on with it.
        if !world.state.conversation_open {
            return None;
        }
        let happened = world.happened.as_ref()?;
        let newest = (list.iter().rev())
            .filter(|entry| entry.r#ref.as_ref() != Some(&line.line) && !nobodys(&entry.r#ref))
            .find(|entry| (entry.heard.as_ref()).is_some_and(|heard| heard.words.is_some()))?;
        let to_it = happened.to_the_lamp(newest) == Some(true);
        let heard = newest.heard.as_ref().filter(|_| to_it)?;
        let voice = heard.sound.and_then(|sound| sound.voice);
        return Some(Waits {
            said: own.to_owned(),
            ago_s: None,
            to: Some((
                who_said(heard.said_by(), voice, world),
                heard.words.clone()?,
            )),
        });
    }
    world.happened.as_ref()?;
    let before = || list.iter().rev().filter(|entry| entry.at_us <= over_us);
    let (asked_us, said) = before().find_map(|entry| Some((entry.at_us, entry.said.as_ref()?)))?;
    // Somebody's words that are neither the lamp's own nor this very line.
    let is_theirs = |entry: &pai_msgs::Happened| {
        entry.r#ref.as_ref() != Some(&line.line)
            && (entry.heard.as_ref()).is_some_and(|heard| heard.words.is_some())
            && !nobodys(&entry.r#ref)
    };
    // A line that had begun as the lamp was still asking says nothing to its question. Nor does one begun after `line`: that is
    // asked about once more when its better words are there, and somebody else has often spoken by then.
    let somebody_spoke = before().any(|entry| {
        entry.since_us >= asked_us && entry.since_us < line.start_us && is_theirs(entry)
    });
    let whole = |said: &pai_msgs::HappenedSaid| !said.cut && said.ended.is_none();
    if !whole(said) || somebody_spoke {
        return None;
    }
    let ago_s = |at_us: u64| Some((over_us - at_us) / 1_000_000);
    // Back over what it added to its answer, and no further than anybody else's words.
    let answer = || {
        let is_answer = |said: &pai_msgs::HappenedSaid| said.answers.is_some();
        let own = before()
            .filter(|entry| entry.at_us <= asked_us)
            .find(|entry| entry.said.as_ref().is_some_and(is_answer) || is_theirs(entry))?;
        // Its own line of care is in the list without its words.
        let said = (own.said.as_ref()).filter(|said| whole(said) && !said.text.is_empty())?;
        let mut theirs = list.iter().filter(|entry| entry.r#ref == said.answers);
        let heard = theirs.find_map(|entry| entry.heard.as_ref())?;
        let voice = heard.sound.and_then(|sound| sound.voice);
        let who = who_said(heard.said_by(), voice, world);
        Some(Waits {
            said: said.text.clone(),
            ago_s: ago_s(own.at_us),
            to: Some((who, heard.words.clone()?)),
        })
    };
    let asked = || Waits {
        said: said.text.clone(),
        ago_s: ago_s(asked_us),
        to: None,
    };
    (world.state.conversation_open.then(answer).flatten())
        .or_else(|| is_question(&said.text).then(asked))
}

/// Whose face said it: the person who has it now or had it before, as the eyes give a face they
/// lost and found again another id.
///
/// With no face seen saying it, whose voice it was: the face that voice was seen with on another
/// line, so one person is never told as two, or else its number. Also where that face was in view and was
/// seen not to say it (`not_by`): told as another voice then, it lost 2 of 10 calls from behind the lamp and
/// won 3 of 8 lines from the hall (core-loop-m2, 27 Dec), too few to go by.
fn who_said(by: SaidBy<'_>, voice: Option<u64>, world: &WorldView) -> Who {
    let face = match by {
        SaidBy::Somebody { face, .. } => Some(face),
        SaidBy::NobodyInView | SaidBy::CantTell => voice.and_then(|voice| face_of(voice, world)),
    };
    let Some(face) = face else {
        return voice.map_or(Who::Somebody, |voice| Who::Voice(format!("voice {voice}")));
    };
    let them = world
        .people
        .iter()
        .find(|person| person.track == face || person.ids.iter().any(|id| id == face));
    Who::Voice(them.map_or(face, |person| &person.track).to_owned())
}

/// The face the voice of that number was last seen with.
fn face_of(voice: u64, world: &WorldView) -> Option<&str> {
    let mut entries = world.happened.iter().flat_map(|list| &list.entries).rev();
    entries.find_map(|entry| {
        let heard = entry.heard.as_ref()?;
        let said_by = heard.sound.and_then(|sound| sound.voice);
        let SaidBy::Somebody { face, .. } = heard.said_by() else {
            return None;
        };
        (said_by == Some(voice)).then_some(face)
    })
}

/// Who the line was said to, as the model says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    Lamp,
    Person,
    Phone,
    Themselves,
    Pet,
    Radio,
    /// No person said it. This one only of a line the ears said something of.
    Nobody,
    /// To the lamp, and it tells it to stop. This one and the next only of a line that sounded so.
    Stop,
    Wait,
    /// The lamp itself, whose microphone hears its voice too. Only of a line that sounded so while it spoke.
    Own,
}

impl To {
    /// What the question may be answered with.
    const WORDS: [&str; 10] = [
        "lamp", "person", "phone", "self", "pet", "radio", "nobody", "stop", "wait", "own",
    ];

    /// Keep the judge's answer beside the call, without changing what opens one.
    pub(crate) fn said_to(self) -> Option<pai_msgs::SaidTo> {
        use pai_msgs::SaidTo;
        Some(match self {
            Self::Person => SaidTo::Person,
            Self::Phone => SaidTo::Phone,
            Self::Themselves => SaidTo::Themselves,
            Self::Pet => SaidTo::Pet,
            Self::Radio => SaidTo::Radio,
            Self::Own => SaidTo::Own,
            Self::Nobody => SaidTo::Nobody,
            Self::Lamp | Self::Stop | Self::Wait => return None,
        })
    }

    fn of(word: &str) -> Option<Self> {
        Some(match word.to_ascii_lowercase().as_str() {
            "lamp" => Self::Lamp,
            "person" => Self::Person,
            "phone" => Self::Phone,
            "self" => Self::Themselves,
            "pet" => Self::Pet,
            "radio" => Self::Radio,
            "nobody" => Self::Nobody,
            "stop" => Self::Stop,
            "wait" => Self::Wait,
            "own" => Self::Own,
            _ => return None,
        })
    }

    pub fn for_lamp(self) -> bool {
        self == Self::Lamp
    }

    /// Somebody said it, and not to the lamp. Never where the model doubts that anybody did ([`Self::Nobody`]): with ears
    /// that doubt it, it takes most first halves meant for the lamp for nobody's (hear-m2 on #12964, 26 Dec).
    pub fn for_others(self) -> bool {
        matches!(
            self,
            Self::Person | Self::Phone | Self::Themselves | Self::Pet | Self::Radio
        )
    }

    /// The stop or the pause it asks of the lamp.
    pub fn asks(self) -> Option<CallKind> {
        match self {
            Self::Stop => Some(CallKind::Stop),
            Self::Wait => Some(CallKind::Pause),
            _ => None,
        }
    }
}

/// Why there is no answer: a code for the journal, never the model's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoAnswer(pub String);

impl NoAnswer {
    /// It answered, with another word than those asked for.
    const ANOTHER_WORD: &str = "another word";
    /// It was over with no word at all.
    const NOTHING_WRITTEN: &str = "nothing written";
    /// It asked for an act.
    const A_CALL: &str = "a call";

    /// Whether the model answered, though with nothing that can be used: it is in reach.
    pub fn in_reach(&self) -> bool {
        [Self::ANOTHER_WORD, Self::NOTHING_WRITTEN, Self::A_CALL].contains(&self.0.as_str())
    }
}

/// "voice A", "voice B" …, in the order they are first told.
#[derive(Default)]
struct Voices(HashMap<String, usize>);

impl Voices {
    fn told(&mut self, who: &Who) -> String {
        match who {
            Who::Lamp => "you".into(),
            Who::Somebody => "somebody".into(),
            Who::Voice(id) => {
                let next = self.0.len();
                let at = *self.0.entry(id.clone()).or_insert(next);
                match u8::try_from(at).ok().filter(|at| *at < 26) {
                    Some(at) => format!("voice {}", char::from(b'A' + at)),
                    None => "another voice".into(),
                }
            }
        }
    }
}

/// Somebody's words on one line, so that nothing said can look like a line of ours.
pub(crate) fn quoted(words: &str) -> String {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("\"{}\"", words.replace('"', "'"))
}

/// What the model is told of the line and the room.
pub fn told(heard: &Heard) -> String {
    told_with(heard, &mut Voices::default())
}

/// The same, with the letters its voices got, for whoever names one of them behind it.
fn told_with(heard: &Heard, voices: &mut Voices) -> String {
    let mut text = match heard.view {
        View::Shut => "Your camera is shut, so you can't see who is here.\n".to_owned(),
        View::NotKnown => String::new(),
        View::Faces(0) => "In view: nobody.\n".to_owned(),
        View::Faces(1) => "In view: one person.\n".to_owned(),
        View::Faces(2) => "In view: two people.\n".to_owned(),
        View::Faces(more) => format!("In view: {more} people.\n"),
    };
    text.push_str(match heard.turned {
        None => "",
        Some(Turned::AsTheyBegan) => "The one who spoke turned to you as they began.\n",
        Some(Turned::Already) => "The one who spoke was facing you before they spoke too.\n",
        Some(Turned::Away) => "The one who spoke wasn't looking at you.\n",
    });
    text.push_str("Said before, oldest first:\n");
    let mut before: Vec<&Before> = heard.before.iter().collect();
    before.sort_by_key(|said| std::cmp::Reverse(said.ago_s));
    for said in &before {
        let who = voices.told(&said.who);
        let words = quoted(&said.words);
        let _ = writeln!(text, "- {} s ago, {who} said: {words}", said.ago_s);
    }
    if let Some(own) = &heard.so_far {
        let _ = writeln!(text, "- just now, you said: {}", quoted(own));
    } else if before.is_empty() {
        text.push_str("- nothing\n");
    }
    let sure = crate::call::LEAST_SCORE * 100.0;
    // A sure sound whose line has no lamp in it isn't told: whoever hears of it takes others' talk for a call. Of seven such lines among people
    // the judge took three, told of it, and none without, and kept as many calls (the PM's count on #13080, 29 Dec).
    let in_words = pai_msgs::address::has_name(&heard.words)
        || (heard.other_reading.as_ref())
            .is_some_and(|(_, other)| pai_msgs::address::has_name(&other.words));
    let told_of = |(_, score): &(i64, f32)| in_words || *score < sure;
    if let Some((at, score)) = heard.sounds.name_heard().filter(told_of) {
        let when = if at < 0 { "before" } else { "after" };
        let _ = writeln!(
            text,
            "{} ms {when} the start of this line you heard something much like your name: {score} of 100, and from {sure} you are sure. A name there may be yours, written down wrong: that happens often. Or it was somebody's name that sounds like yours.",
            at.unsigned_abs()
        );
    }
    if heard.sounds.stop {
        // What "wait" means is said: a line that only began with the word was taken for one, and got silence for an answer
        // (tests-9674's twenty and Builder 4's count on #12964, 26 Dec).
        text.push_str(
            "Something in the sound of what was just said was much like \"stop\" or \"wait\", so \
             you went still in the middle of what you were at. Its words may be written down wrong \
             then. If all they want is that you stop, answer stop. If all they want is that you hold \
             on for now, also because something else needs them just then, answer wait. If they want \
             anything more of you, it is lamp, also when it begins with such a word: they ask \
             something, put something right, or tell you when to go on. Your name said by itself can \
             sound like that too, and then it is lamp. ",
        );
        if heard.stop_while_speaking() {
            text.push_str(
                "Your microphone hears you too: words out of what you yourself were saying just then \
                 are your own, also with one written wrong, and then answer own. ",
            );
        }
        text.push_str("For anything else answer as ever.\n");
    }
    if let Some(fact) = heard.overlap() {
        let _ = writeln!(text, "{fact}");
    }
    let who = voices.told(&heard.who);
    let words = quoted(&heard.words);
    // Right beside the line: further up it brought little (hear-m2's count on #12964, 26 Dec).
    let _ = match (&heard.saying, &heard.who) {
        (None, _) => write!(text, "Just now, {who} said: {words}"),
        (Some(own), Who::Somebody) => write!(
            text,
            "Just now, while you yourself were saying {}, your microphone heard: {words}",
            quoted(own)
        ),
        (Some(own), _) => write!(
            text,
            "Just now, while you yourself were saying {}, {who} said: {words}",
            quoted(own)
        ),
    };
    if let Some((language, other)) = &heard.other_reading {
        let name = |code: &str| {
            let known = pai_msgs::LANGUAGES.iter().find(|(known, _)| *known == code);
            known.map_or("another language", |(_, name)| name)
        };
        let _ = write!(
            text,
            "\nPeople here speak two languages, and you heard that as each of them. That is it as {}, of which you are surer. As {} \
             the same sound was: {}",
            name(language),
            name(&other.language),
            quoted(&other.words)
        );
    }
    text
}

/// How long somebody who paused has said nothing.
#[derive(Clone, Copy, Debug)]
pub struct Quiet {
    /// Since their last word.
    pub word: Duration,
    /// Since the last sound in the line, where one without a word came after that.
    pub sound: Option<Duration>,
    /// For how long it had been when the model said that somebody else had spoken on after them: the one of the times it was asked
    /// before at which it didn't say "middle".
    pub others: Option<Duration>,
}

impl Quiet {
    /// What the model said as it had been `then`, in the words the next question tells it.
    fn said(&self, then: Duration) -> &'static str {
        match self.others == Some(then) {
            true => "that somebody else had spoken on after them",
            false => "middle",
        }
    }
}

/// The same at a pause, and, once the model has waited, each time it did and how long the silence is
/// now. A length alone moved its answer little, and told at the first ask it made whole sentences
/// look cut (hear-m2, #12964, 25 Dec).
pub fn told_at_a_pause(heard: &Heard, waited: &[Duration], quiet: Quiet) -> String {
    let mut text = told(heard);
    if waited.is_empty() {
        by_the_sound(&mut text, heard);
        return text;
    }
    if let Some(sound) = quiet.sound {
        text.push_str("\nThen no word more.");
        for then in waited {
            let (said, then) = (quiet.said(*then), then.as_secs_f32());
            let _ = write!(
                text,
                " After {then:.1} s you said {said}, and no word came."
            );
        }
        let _ = write!(text, " {}", since_both(quiet.word, sound));
        return text;
    }
    text.push_str("\nThen silence.");
    for then in waited {
        let (said, then) = (quiet.said(*then), then.as_secs_f32());
        let _ = write!(
            text,
            " After {then:.1} s you said {said}, and it stayed silent."
        );
    }
    let quiet = quiet.word.as_secs_f32();
    let _ = write!(text, " That is {quiet:.1} s of silence now.");
    text
}

fn since_both(word: Duration, sound: Duration) -> String {
    format!(
        "That is {:.1} s since their last word now, and {:.1} s since a sound without one.",
        word.as_secs_f32(),
        sound.as_secs_f32()
    )
}

/// Words broken off can read like a whole sentence, and hardly ever sound like one: told both, the model let 9 of 80 go
/// and not 19, and knew 78 of 80 whole ones where it had known 77 (#13080, 29 Dec).
fn by_the_sound(text: &mut String, heard: &Heard) {
    if let Some(sure) = heard.sounded_finished {
        let _ = write!(
            text,
            "\nHow they sounded as they stopped, by the melody of their voice alone and not by the words: {sure} of 100 that they had finished."
        );
    }
}

/// Only evidence for a noise changes the ordinary question about speech.
/// Compare the same evidence when the final line follows a pause.
pub(crate) fn noise_likelier(person_sure: Option<u8>) -> Option<u8> {
    let person = person_sure?;
    let noise = 100_u8.saturating_sub(person);
    (noise > person).then_some(noise)
}

/// The whole ask.
pub fn ask_of(heard: &Heard) -> Ask {
    asked_in(QUESTION, heard)
}

/// The same, with the question in the words of `question`.
fn asked_in(question: &str, heard: &Heard) -> Ask {
    let (question, text) = (question.trim_end(), told(heard));
    let Some(nobody) = noise_likelier(heard.person_sure) else {
        return Ask::line(question, &text, Vec::new()).of("who a line is for", A_WORD);
    };
    let question = OR_NOBODY
        .iter()
        .fold(question.to_owned(), |question, (as_ever, now)| {
            question.replace(as_ever, now)
        });
    let sound = format!(
        "By the sound alone you are {nobody} of 100 sure that nobody spoke just now, and that it was a noise, as your own motors make."
    );
    Ask::line(&question, &format!("{text}\n{sound}"), Vec::new()).of("who a line is for", A_WORD)
}

/// The first word of `text`, once it is whole: something follows it, the answer is `over`, or it is one of those `asked` for,
/// none of which begins another.
fn first_word<'a>(text: &'a str, over: bool, asked: &[&str]) -> Option<&'a str> {
    let text = text.trim_start_matches(|c: char| !c.is_alphabetic());
    let end = text.find(|c: char| !c.is_alphabetic());
    match end {
        Some(end) => Some(&text[..end]),
        None => {
            let whole = over || asked.iter().any(|word| word.eq_ignore_ascii_case(text));
            (whole && !text.is_empty()).then_some(text)
        }
    }
}

/// Asks who the line was said to.
pub async fn ask(model: &dyn Model, heard: &Heard) -> Result<To, NoAnswer> {
    ask_in(QUESTION, model, heard, std::sync::Arc::new(|_: &str| {})).await
}

/// The same, in the words of `question`; `taken` as the service has it.
pub async fn ask_in(
    question: &str,
    model: &dyn Model,
    heard: &Heard,
    taken: Taken,
) -> Result<To, NoAnswer> {
    let word = one_of(
        model.ask_telling(asked_in(question, heard), taken),
        &To::WORDS,
    )
    .await?;
    To::of(&word)
        .filter(|to| match to {
            To::Own => heard.stop_while_speaking(),
            to => heard.sounds.stop || to.asks().is_none(),
        })
        .ok_or_else(|| NoAnswer(NoAnswer::ANOTHER_WORD.into()))
}

/// Whether the word behind the greeting is its name, written down wrong. A question by itself, and its yes counts only of a
/// line that is for the lamp ([`whom_and`]): asked in one with whom the person spoke to, other people's names called it.
/// A missing or unclear answer leaves the transcript and the call alone.
pub async fn confirm_name(model: &dyn Model, heard: &Heard) -> bool {
    let Some(range) = crate::call::address(&heard.words) else {
        return false;
    };
    let question = "They called you by your name, Lamp. Speech to text sometimes writes the name \
                    down as another word, and sometimes leaves it out, so that the first word after \
                    the greeting is already part of what they want. You are given the line and that \
                    word. Is that word your name, written down wrong? Answer with one word: yes or no.";
    let words = format!(
        "Transcript: {}\nProposed word after the greeting: {}",
        quoted(&heard.words),
        quoted(&heard.words[range])
    );
    yes_or_no(
        model,
        Ask::line(question, &words, Vec::new()).of("whether a word is its name", A_WORD),
    )
    .await
    .is_ok_and(|word| word.eq_ignore_ascii_case("yes"))
}

/// Whether what the microphone heard over the lamp's own voice was that voice: asked by itself, and only where it was
/// speaking. The question stands behind what was said and heard, and names somebody else as the other answer: in front, and
/// without that, 19 of 20 short answers were taken for its own words (Bench M2 (b)'s counts on #13006, 27 Dec). A noise may open
/// a line, and the lamp's voice begin before it ends: "One oh four" was read as "104." there, nobody asked, and the lamp broke
/// off its own answer for it (the test lamp, 29 Dec).
pub async fn own_words(model: &dyn Model, heard: &Heard) -> bool {
    let Some(own) = heard.until_its_end.as_ref().or(heard.saying.as_ref()) else {
        return false;
    };
    let asking = if heard.asking {
        " You were asking them something."
    } else {
        ""
    };
    let words = format!(
        "You were saying: {}{asking}\nYour microphone heard: {}\nAre these your own words, come back?",
        quoted(own),
        quoted(&heard.words)
    );
    yes_or_no(
        model,
        Ask::line(OWN_WORDS.trim_end(), &words, Vec::new()).of("whether words are its own", A_WORD),
    )
    .await
    .is_ok_and(|word| word.eq_ignore_ascii_case("yes"))
}

/// Whether somebody told the lamp to stop or to wait, by the `words` in a sound like that, heard as the lamp was `saying`
/// something; `noticed`, whether the ears had noticed somebody speaking in it. Two small questions side by side, each with only
/// what it needs: what they wanted, by their words alone, and whether what differs from the lamp's words is its own, written
/// wrong. That they wanted nothing is enough by itself, and a stop needs both. Whom the line was said to, asked in place of
/// that, lost 32 of 64 real ones ("Lamp, stop." was said to the lamp, and that is no stop yet; #13080, 29 Dec). A scrap has an answer of its own: what a reader makes of the lamp's voice is most often "Good."
/// or "What", and among stop, wait and something said to somebody else that was a stop.
pub async fn told_to_stop(
    model: &dyn Model,
    words: &str,
    saying: &str,
    noticed: bool,
) -> Result<Option<CallKind>, NoAnswer> {
    // Nothing but its own words: nobody else said a thing.
    let Some(remark) = crate::differs::remark(saying, words) else {
        return Ok(None);
    };
    let began = std::time::Instant::now();
    // Each says for itself when it answered: one that nobody waited for says nothing.
    let small = |system: &str, what: &'static str, told: String| {
        let word = one_word(
            model,
            Ask::line(system.trim_end(), &told, Vec::new()).of(what, A_WORD),
        );
        async move {
            let word = word.await;
            let ms = began.elapsed().as_millis();
            let none = if word.is_ok() { "" } else { ", no answer" };
            eprintln!("pai-call: a stop word: {what}: after {ms} ms{none}");
            word
        }
    };
    let (want, own) = (
        small(
            STOP_WORD,
            "what a stop word was",
            format!(
                "They said: {}\nWhat did they want of the lamp?",
                quoted(&remark)
            ),
        ),
        small(
            OWN_WORD,
            "whether a stop word was its own",
            format!(
                "You were saying: {}\nYour microphone heard: {}\n{}\nYour ears noticed {} speaking just then.\nIs all of it your own voice?",
                quoted(saying),
                quoted(words),
                crate::differs::told(saying, words),
                if noticed { "somebody" } else { "nobody" }
            ),
        ),
    );
    let wanted = |want: Result<String, NoAnswer>| match want?.to_ascii_lowercase().as_str() {
        "stop" => Ok(Some(CallKind::Stop)),
        "wait" => Ok(Some(CallKind::Pause)),
        "else" | "scrap" => Ok(None),
        _ => Err(NoAnswer(NoAnswer::ANOTHER_WORD.into())),
    };
    // With no answer to that one a clear "stop" is still a stop.
    let its_own =
        |own: Result<String, NoAnswer>| own.is_ok_and(|own| own.eq_ignore_ascii_case("yes"));
    // The arm stands still until this is known. That they wanted nothing settles it by itself, and isn't kept waiting by the other.
    // That it was the lamp's own voice doesn't: with no word of what they wanted, a stop over a move stands (`word_judged`).
    tokio::pin!(want, own);
    let (want, own) = tokio::select! {
        biased;
        said = &mut want => match wanted(said)? {
            Some(want) => (want, own.await),
            None => return Ok(None),
        },
        said = &mut own => match wanted(want.await)? {
            Some(want) => (want, said),
            None => return Ok(None),
        },
    };
    Ok((!its_own(own)).then_some(want))
}

/// Whether the line answers what the lamp asked, or goes on with the talk its last words were an answer in: asked by itself, and only
/// while nobody has. Among six to choose from the talk's model gave 16 of 40 such answers to somebody else, "Just had one." or "I hate
/// it.", though it is told that they are the lamp's (the laptop team's count on #13038, 28 Dec). And five of eight second sentences of a
/// friend, with nobody in view (#13080, 29 Dec): that the lamp had just answered this talk stood only in the list.
pub async fn answers_it(model: &dyn Model, heard: &Heard) -> bool {
    let Some(waits) = may_answer(heard) else {
        return false;
    };
    let when = match waits.ago_s {
        Some(ago_s) => format!("{ago_s} s ago"),
        None => "just now".to_owned(),
    };
    let mut voices = Voices::default();
    let room = told_with(heard, &mut voices);
    let own = quoted(&waits.said);
    // By itself behind the list, and not only in it, where the model had to find it first.
    let (question, behind) = match &waits.to {
        None => (
            ANSWERS,
            format!("You had asked, {when}: {own}\nAre the words just said the answer to that?"),
        ),
        Some((who, words)) => {
            // The words of `brain-counts/second_sentence`, to the letter.
            let who = match who {
                Who::Somebody => "Somebody".to_owned(),
                who => voices.told(who).replacen("voice", "Voice", 1),
            };
            let theirs = quoted(words);
            (
                TALKS_ON,
                format!(
                    "{who} had said to you: {theirs}\nYou had answered, {when}: {own}\n\
                     Were the words just said said to you?"
                ),
            )
        }
    };
    let ask = Ask::line(
        question.trim_end(),
        &format!("{room}\n\n{behind}"),
        Vec::new(),
    );
    yes_or_no(model, ask.of("whether it was answered", A_WORD))
        .await
        .is_ok_and(|word| word.eq_ignore_ascii_case("yes"))
}

/// Asks whether the words `then` are the rest of `first`, a line that was ended at a pause. Only a yes is one. Shown the two
/// alone, 25 of 40 rests were known; with both in one go as well 40 of 40, and none of 80 lines of a neighbour's was taken for one
/// (29 Dec, #13080).
pub(crate) async fn goes_on(model: &dyn Model, first: &str, then: &str) -> bool {
    let words = format!(
        "First: {}\nRight behind it: {}\nIn one go: {}",
        quoted(first),
        quoted(then),
        quoted(&in_one_go(first, then))
    );
    let ask = Ask::line(GOES_ON.trim_end(), &words, Vec::new());
    yes_or_no(
        model,
        ask.of("whether it goes on with the line before", A_WORD),
    )
    .await
    .is_ok_and(|word| word.eq_ignore_ascii_case("yes"))
}

/// Both without what speech to text puts at a pause: a full stop or a question mark, and a capital behind it.
fn in_one_go(first: &str, then: &str) -> String {
    let bare = |words: &str| -> String {
        let ends = |c: char| c.is_whitespace() || ".?!".contains(c);
        words.trim_start().trim_end_matches(ends).to_owned()
    };
    let (first, then) = (bare(first), bare(then));
    let mut letters = then.chars();
    let says_i = (then.split(|c: char| !c.is_alphanumeric()).next()) == Some("I");
    let then = match letters.next() {
        Some(capital) if !says_i => capital.to_lowercase().chain(letters).collect(),
        _ => then,
    };
    format!("{first} {then}")
}

/// What the lamp had asked, or answered, that this line may be the answer to: only then is [`answers_it`] asked at all.
pub(crate) fn may_answer(heard: &Heard) -> Option<&Waits> {
    let waits = heard.waits.as_ref();
    waits.filter(|_| !heard.over_its_voice() && !heard.sounds.stop)
}

/// For the journal, behind whom a line was said to: what [`answers_it`] had to do with it. `judged` is the judge's word by itself,
/// none where it had no answer; `asked` is [`may_answer`]. The line has its id there, so nobody has to pair two prints by their time.
pub(crate) fn how_settled(judged: Option<To>, to: To, asked: bool) -> String {
    match (judged, to.for_lamp()) {
        (Some(judged), true) if judged.for_others() => {
            format!("; the judge said {judged:?}, but it answers what the lamp asked")
        }
        (None, true) => "; the judge had no answer, but it answers what the lamp asked".to_owned(),
        (_, false) if asked && to.for_others() => {
            "; it doesn't answer what the lamp asked".to_owned()
        }
        _ => String::new(),
    }
}

/// Both at once: to whom, and whether it `answers` what the lamp asked. Such an answer is the lamp's, whoever else it was taken
/// to be for. Only a line that isn't taken for the lamp's waits for that.
pub(crate) async fn whom_or_answers(
    whom: impl Future<Output = Result<To, NoAnswer>>,
    answers: impl Future<Output = bool>,
) -> Result<To, NoAnswer> {
    let (mut whom, mut answers) = (std::pin::pin!(whom), std::pin::pin!(answers));
    let (to, known) = tokio::select! {
        // Whom first: the two go out in this order.
        biased;
        to = &mut whom => (to, None),
        known = &mut answers => (whom.await, Some(known)),
    };
    if to.as_ref().is_ok_and(|to| !to.for_others()) {
        return to;
    }
    let answers = match known {
        Some(known) => known,
        None => answers.await,
    };
    if !answers {
        return to;
    }
    eprintln!("pai-call: that line answers what the lamp asked, so it is the lamp's");
    Ok(To::Lamp)
}

/// Both at once: to whom, and one thing `more` that only matters of a line for the lamp, as whether it is the lamp's own
/// voice. Only a line that is taken for the lamp's waits for that, and of any other it is no.
pub(crate) async fn whom_and(
    whom: impl Future<Output = Result<To, NoAnswer>>,
    more: impl Future<Output = bool>,
) -> Result<(To, bool), NoAnswer> {
    let (mut whom, mut more) = (std::pin::pin!(whom), std::pin::pin!(more));
    let (to, known) = tokio::select! {
        // Whom first: the two go out in this order.
        biased;
        to = &mut whom => (to?, None),
        known = &mut more => (whom.await?, Some(known)),
    };
    let more = to.for_lamp()
        && match known {
            Some(known) => known,
            None => more.await,
        };
    Ok((to, more))
}

/// How somebody who has paused stands ([`finished`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtPause {
    /// They are in the middle of it.
    Middle,
    Finished,
    /// Somebody else has spoken on after them, as a radio does: the last words aren't theirs.
    OthersFollow,
    /// In the middle of it still, and quiet for so long that the lamp says something.
    SaySomething,
}

/// How [`AT_A_LONGER_PAUSE`] says what the model answered before, and how where that was that somebody else had spoken on. Told "you said
/// middle" there, it was told what it never said, and two who spoke up over the lamp waited 3 and 6 s (`second.json`, #13392, 1 Jan).
const SAID_MIDDLE: &str = "You said middle a moment ago.";
const SAID_OTHERS: &str = "You said a moment ago that it isn't time to answer.";

/// What [`finished`] may be answered with, at first and once the model has said "middle".
const AT_FIRST: [&str; 3] = ["done", "middle", "another"];
const LATER: [&str; 3] = ["done", "wait", "ask"];

/// Asks, of a line whose speaker has said no word for `quiet`, whether to answer it now: they have finished, or have
/// been silent for so long in the middle of it that the lamp says something. Which of the two, the talk sees by the words.
/// `at_first`: the question while the model hasn't said yet that they are in the middle of it. `waited`: how long it had
/// been each time it said so. `taken` is called as its service has the question.
pub async fn finished(
    model: &dyn Model,
    at_first: &str,
    heard: &Heard,
    waited: &[Duration],
    quiet: Quiet,
    taken: Taken,
) -> Result<AtPause, NoAnswer> {
    let told = told_at_a_pause(heard, waited, quiet);
    let first = waited.is_empty();
    let question = match quiet.others {
        _ if first => at_first.to_owned(),
        None => AT_A_LONGER_PAUSE.to_owned(),
        Some(_) => AT_A_LONGER_PAUSE.replace(SAID_MIDDLE, SAID_OTHERS),
    };
    let ask =
        Ask::line(question.trim_end(), &told, Vec::new()).of("whether they have finished", A_WORD);
    let words = if first { AT_FIRST } else { LATER };
    let word = one_of(model.ask_telling(ask, taken), &words).await?;
    match word.to_ascii_lowercase().as_str() {
        "done" => Ok(AtPause::Finished),
        "middle" if first => Ok(AtPause::Middle),
        "another" if first => Ok(AtPause::OthersFollow),
        "wait" if !first => Ok(AtPause::Middle),
        "ask" if !first => Ok(AtPause::SaySomething),
        _ => Err(NoAnswer(NoAnswer::ANOTHER_WORD.into())),
    }
}

/// [`finished`], and once the model has said "middle" two questions at once: whether it is time to say something, as there,
/// and the first one afresh, with the silence and how they sounded and nothing of its own answer. Told that it had said
/// "middle", it said so again of 39 whole lines in 40 (#13080, 29 Dec): it read its answer and not the words. A "done" of either
/// is one. So too where sounds without a word came after they stopped, their chair or others across the room: among people that
/// is most of the silence behind a finished line, and one stood open there for a quarter of a minute (#13122, 29 Dec).
pub async fn finished_by_now(
    model: &dyn Model,
    at_first: &str,
    heard: &Heard,
    waited: &[Duration],
    quiet: Quiet,
    taken: Taken,
) -> Result<AtPause, NoAnswer> {
    let as_told = finished(model, at_first, heard, waited, quiet, taken);
    if waited.is_empty() {
        return as_told.await;
    }
    let mut text = told(heard);
    by_the_sound(&mut text, heard);
    let _ = match quiet.sound {
        None => write!(
            text,
            "\nThen silence, {:.1} s now.",
            quiet.word.as_secs_f32()
        ),
        Some(sound) => write!(
            text,
            "\nThen no word more. {}",
            since_both(quiet.word, sound)
        ),
    };
    let afresh = async {
        let ask = Ask::line(at_first.trim_end(), &text, Vec::new())
            .of("whether they have finished, afresh", A_WORD);
        let word = one_of(model.ask(ask), &AT_FIRST).await;
        word.is_ok_and(|word| word.eq_ignore_ascii_case("done"))
    };
    tokio::pin!(as_told, afresh);
    tokio::select! {
        biased;
        said = &mut as_told => match said {
            Ok(AtPause::Middle) if afresh.await => Ok(AtPause::Finished),
            said => said,
        },
        done = &mut afresh => match done {
            true => Ok(AtPause::Finished),
            false => as_told.await,
        },
    }
}

/// The caller's words in the exact reading hearing kept to cut. None while
/// the caller may still be speaking. With no other words behind them they are theirs up to the last: hearing knows whether
/// somebody goes on whom it can't make out.
pub async fn caller_words(
    model: &dyn Model,
    words: &[&str],
    position: pai_msgs::NameInLine,
) -> Result<Option<(u16, u16)>, NoAnswer> {
    #[derive(Deserialize)]
    struct Answer {
        theirs: String,
        finished: bool,
    }
    let at = usize::from(position.word);
    let word = words
        .get(at)
        .ok_or_else(|| NoAnswer("no word there".into()))?;
    let voice = |other| match other {
        Some(true) => "different",
        Some(false) => "same",
        None => "unknown",
    };
    // Whose voice it is takes a moment to say, and they speak on meanwhile.
    let compared = match position.after_words {
        Some((from, to)) if usize::from(to) < words.len() => format!(
            "the voice in words {} to {to} is {}. Whose voice the words after those are in isn't known yet",
            from + 1,
            voice(position.after_other)
        ),
        _ => format!("the latest voice is {}", voice(position.after_other)),
    };
    let heard = format!(
        "Your name sounded near word {} (counting from one), {}.\nCompared with the caller, the first voice is {} and {compared}.\nHeard: {}",
        at + 1,
        quoted(word),
        voice(position.before_other),
        quoted(&words.join(" "))
    );
    let ask =
        Ask::line(CALLER_WORDS.trim_end(), &heard, Vec::new()).of("whose words they are", 500);
    let mut pieces = model.ask(ask);
    let mut text = String::new();
    loop {
        match pieces.recv().await {
            Some(Piece::Text(more)) => text.push_str(&more),
            Some(Piece::Done) => break,
            Some(Piece::Calls(_)) => return Err(NoAnswer("a call".into())),
            Some(Piece::Failed(why)) => return Err(NoAnswer(why)),
            Some(Piece::UsageLimit(_)) => {
                return Err(NoAnswer(crate::model::USAGE_LIMIT_WHY.into()));
            }
            None => return Err(NoAnswer("cut".into())),
        }
    }
    let answer = text.find('{').zip(text.rfind('}'));
    let answer = answer.and_then(|(from, to)| text.get(from..=to));
    let answer: Answer = (answer.and_then(|answer| serde_json::from_str(answer).ok()))
        .ok_or_else(|| NoAnswer("no answer it can read".into()))?;
    if !answer.finished && answer.theirs.trim().is_empty() {
        // The hearing waits either way. Which it was, only this line says.
        eprintln!("pai-call: whose words they are: nobody's who called, by the model");
        return Ok(None);
    }
    let (from, to) = where_they_stand(&answer.theirs, words, at)?;
    if !answer.finished {
        return Ok(None);
    }
    Ok(u16::try_from(from).ok().zip(u16::try_from(to).ok()))
}

/// Where the `copied` words stand in `words`, by their letters and figures alone.
fn where_they_stand(copied: &str, words: &[&str], name: usize) -> Result<(usize, usize), NoAnswer> {
    let bare = |word: &str| -> String {
        let kept = word.chars().filter(|c| c.is_alphanumeric());
        kept.flat_map(char::to_lowercase).collect()
    };
    let copied: Vec<String> = copied.split_whitespace().map(bare).collect();
    let copied: Vec<&String> = copied.iter().filter(|word| !word.is_empty()).collect();
    // A mark that stands alone among them is nobody's word.
    let all = words.iter().map(|word| bare(word)).enumerate();
    let all: Vec<(usize, String)> = all.filter(|(_, word)| !word.is_empty()).collect();
    // A second call over the same radio can repeat the first verbatim.
    // Use the sound only to disambiguate exact copies. Keep the original
    // word indexes, including marks with no letters of their own.
    let matches = all
        .windows(copied.len().max(1))
        .enumerate()
        .filter_map(|(at, these)| {
            if !these
                .iter()
                .map(|(_, word)| word)
                .eq(copied.iter().copied())
            {
                return None;
            }
            let to = all
                .get(at + copied.len())
                .map_or(words.len(), |(next, _)| *next);
            Some((all[at].0, to))
        });
    matches
        .min_by_key(|&(from, to)| name.abs_diff(name.clamp(from, to - 1)))
        .ok_or_else(|| NoAnswer("other words".into()))
}

/// The first whole word of the model's answer; what it may write after it isn't waited for.
pub(crate) async fn one_word(model: &dyn Model, ask: Ask) -> Result<String, NoAnswer> {
    first_word_of(model.ask(ask)).await
}

/// The same, of a question that is answered with yes or no.
async fn yes_or_no(model: &dyn Model, ask: Ask) -> Result<String, NoAnswer> {
    one_of(model.ask(ask), &["yes", "no"]).await
}

/// The same, of an ask already with the model.
pub(crate) async fn first_word_of(pieces: mpsc::Receiver<Piece>) -> Result<String, NoAnswer> {
    one_of(pieces, &[]).await
}

/// The same, of a question that is answered with one of these `words`: said, it is the answer. The end of the stream
/// brings nothing more, and somebody waits for the lamp meanwhile.
async fn one_of(mut pieces: mpsc::Receiver<Piece>, words: &[&str]) -> Result<String, NoAnswer> {
    let mut text = String::new();
    while let Some(piece) = pieces.recv().await {
        match piece {
            Piece::Text(more) => {
                text.push_str(&more);
                if let Some(word) = first_word(&text, false, words) {
                    return Ok(word.to_owned());
                }
            }
            Piece::Done => {
                return match first_word(&text, true, words) {
                    Some(word) => Ok(word.to_owned()),
                    None => Err(NoAnswer(NoAnswer::NOTHING_WRITTEN.into())),
                };
            }
            Piece::Calls(_) => return Err(NoAnswer(NoAnswer::A_CALL.into())),
            Piece::Failed(why) => return Err(NoAnswer(why)),
            Piece::UsageLimit(_) => return Err(NoAnswer(crate::model::USAGE_LIMIT_WHY.into())),
        }
    }
    Err(NoAnswer("cut".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{End, Scripted, Turn};
    use std::sync::Arc;

    fn voice(id: &str) -> Who {
        Who::Voice(id.into())
    }

    fn before(ago_s: u64, who: Who, words: &str) -> Before {
        Before {
            event: 0,
            ago_s,
            who,
            words: words.into(),
        }
    }

    /// As it was counted (`tools/brain-counts/goes_on`).
    #[tokio::test]
    async fn a_rest_is_shown_by_itself_and_in_one_go() {
        for (first, then, whole) in [
            (
                "Who was the first person?",
                "To walk on the moon.",
                "Who was the first person to walk on the moon",
            ),
            (
                "Remind me ",
                "I'm late at six!",
                "Remind me I'm late at six",
            ),
            (
                "Ngày mai.",
                "Ở Huế có mưa không?",
                "Ngày mai ở Huế có mưa không",
            ),
            ("Hello?", "", "Hello "),
        ] {
            assert_eq!(in_one_go(first, then), whole);
        }
        let model = crate::model::Scripted::new(vec![
            crate::model::Turn::says(&["Yes."]),
            crate::model::Turn::says(&["Perhaps."]),
        ]);
        let (first, then) = ("What was the first film?", "That had sound in it.");
        assert!(goes_on(&*model, first, then).await);
        assert!(!goes_on(&*model, first, then).await);
        assert_eq!(
            model.asked()[0].words,
            "First: \"What was the first film?\"\nRight behind it: \"That had sound in it.\"\nIn one go: \"What was the first film that had sound in it\""
        );
    }

    /// In a home with two languages the judge sees what each reader had: the lamp's name can stand in the other one alone. An answer
    /// given on one other reading isn't kept for another.
    #[test]
    fn the_judge_is_told_the_line_in_both_languages() {
        let with = |other: &str| Heard {
            words: "Mấy giờ rồi?".into(),
            other_reading: Some((
                "vi".into(),
                pai_msgs::OtherReading {
                    language: "en".into(),
                    words: other.into(),
                },
            )),
            ..logo()
        };
        let text = told(&with("Hey Lamp, may you roy"));
        assert!(text.contains("That is it as Vietnamese"), "{text}");
        assert!(
            text.ends_with("As English the same sound was: \"Hey Lamp, may you roy\""),
            "{text}"
        );
        assert!(!told(&logo()).contains("two languages"));
        let world = world(look(1), serde_json::json!([]));
        let room = |other: &str| with(other).room(&world);
        assert!(room("Hey Lamp, may you roy").still_applies(&room("hey lamp may you roy."), true));
        assert!(!room("May you roy").still_applies(&room("Hey Lamp, may you roy"), true));
        assert!(
            !logo()
                .room(&world)
                .still_applies(&room("May you roy"), true)
        );
    }

    fn logo() -> Heard {
        Heard {
            words: "The one on the box.".into(),
            who: voice("v7"),
            turned: Some(Turned::Already),
            view: View::Faces(2),
            before: vec![
                before(4, voice("v2"), "Which one?"),
                before(8, voice("v7"), "Can you make the logo a bit brighter?"),
            ],
            sounds: Sounds::default(),
            person_sure: None,
            sounded_finished: None,
            speech_ms: None,
            saying: None,
            said_before: false,
            until_its_end: None,
            asking: false,
            so_far: None,
            waits: None,
            other_reading: None,
        }
    }

    /// Both wordings have the sentences that change once the ears have said how sure they are.
    #[test]
    fn either_question_can_say_that_nobody_spoke() {
        for question in [QUESTION, YOURS_FIRST] {
            for (as_ever, _) in OR_NOBODY {
                assert_eq!(question.matches(as_ever).count(), 1, "{as_ever}");
            }
        }
    }

    /// The caller's words are found by their letters, wherever they begin. Words that weren't heard, or none, are no answer.
    #[tokio::test]
    async fn the_copied_words_are_found_where_they_stand() {
        let heard = "line. Hey Lamp, who wrote Hamlet? - For a third day in a row.";
        let words: Vec<&str> = heard.split_whitespace().collect();
        let said = |theirs: &str, finished: bool| {
            serde_json::json!({"theirs": theirs, "finished": finished}).to_string()
        };
        let name = pai_msgs::NameInLine {
            word: 2,
            before_other: None,
            after_other: Some(true),
            after_words: None,
        };
        for (copied, theirs) in [
            ("Hey Lamp, who wrote Hamlet?", Ok(Some((1, 7)))),
            ("hey lamp who wrote hamlet", Ok(Some((1, 7)))),
            ("line. Hey Lamp, who wrote Hamlet?", Ok(Some((0, 7)))),
            (heard, Ok(Some((0, 14)))),
            (
                "Hey Lamp, who wrote Hamlet? For a third day in a row.",
                Ok(Some((1, 14))),
            ),
            ("Hey Lamp, who wrote Macbeth?", Err("other words")),
            ("", Err("other words")),
        ] {
            let model = Scripted::new(vec![Turn::says(&[&said(copied, true)])]);
            let answer = caller_words(&*model, &words, name).await;
            let theirs = theirs.map_err(|why: &str| NoAnswer(why.into()));
            assert_eq!(answer, theirs, "{copied}");
        }
        // They stopped in the middle of it, while others talk; or it isn't the answer that was asked for.
        let midway = said("Hey Lamp, who wrote Hamlet?", false);
        let fenced = format!(
            "```json\n{}\n```",
            said("Hey Lamp, who wrote Hamlet?", true)
        );
        for (text, theirs) in [
            (midway.as_str(), Ok(None)),
            (&fenced, Ok(Some((1, 7)))),
            ("Hey Lamp, who wrote Hamlet?", Err("no answer it can read")),
            ("}{", Err("no answer it can read")),
        ] {
            let model = Scripted::new(vec![Turn::says(&[text])]);
            let theirs = theirs.map_err(|why: &str| NoAnswer(why.into()));
            assert_eq!(caller_words(&*model, &words, name).await, theirs, "{text}");
        }
        let cut = Scripted::new(vec![Turn::says(&["Hey Lamp,"]).ending(End::Failed)]);
        assert!(caller_words(&*cut, &words, name).await.is_err());
    }

    /// The comparison is evidence even when only one voice was identified.
    /// Nothing in it chooses either boundary on the caller's behalf.
    #[tokio::test]
    async fn the_request_before_a_call_can_belong_to_the_caller() {
        let words = ["news", "What's", "the", "weather,", "hey", "Lamp?", "news"];
        let comparisons = [
            (Some(true), "different"),
            (Some(false), "same"),
            (None, "unknown"),
        ];
        for (before_other, before) in comparisons {
            for (after_other, after) in comparisons {
                let name = pai_msgs::NameInLine {
                    word: 5,
                    before_other,
                    after_other,
                    after_words: None,
                };
                let answer =
                    serde_json::json!({"theirs":"What's the weather, hey Lamp?", "finished":true});
                let model = Scripted::new(vec![Turn::says(&[&answer.to_string()])]);
                let found = caller_words(&*model, &words, name).await;
                assert_eq!(found, Ok(Some((1, 6))));
                let asked = model.asked();
                assert_eq!(asked.len(), 1);
                assert_eq!(asked[0].messages[0]["content"], CALLER_WORDS.trim_end());
                assert!(asked[0].words.contains(&format!(
                    "first voice is {before} and the latest voice is {after}."
                )));
                assert!(asked[0].words.contains(&words.join(" ")));
            }
        }
    }

    /// A guest speaks right behind the call: the comparison is still of the caller's own words, and is told as just that.
    #[tokio::test]
    async fn a_comparison_is_told_of_the_words_it_was_made_in() {
        let words = [
            "Hey", "Lamp,", "what's", "the", "time?", "I", "like", "tea.",
        ];
        for (of, told) in [
            (
                Some((2, 5)),
                "the voice in words 3 to 5 is same. Whose voice the words after those are in isn't known yet.",
            ),
            (Some((5, 8)), "the latest voice is same."),
            (None, "the latest voice is same."),
        ] {
            let name = pai_msgs::NameInLine {
                word: 1,
                before_other: None,
                after_other: Some(false),
                after_words: of,
            };
            let model = Scripted::new(vec![Turn::says(&[r#"{"theirs":"","finished":false}"#])]);
            assert_eq!(caller_words(&*model, &words, name).await, Ok(None));
            assert!(
                model.asked()[0].words.contains(told),
                "{}",
                model.asked()[0].words
            );
        }
    }

    #[tokio::test]
    async fn a_mention_or_a_request_still_in_progress_does_not_cut_the_line() {
        let name = pai_msgs::NameInLine {
            word: 2,
            before_other: None,
            after_other: None,
            after_words: None,
        };
        for (text, copy, finished, result) in [
            ("Bought a lamp yesterday.", "", false, Ok(None)),
            (
                "News Hey Lamp when is rain",
                "Hey Lamp when is",
                false,
                Ok(None),
            ),
            (
                "News Hey Lamp when is rain",
                "Hey Lamp when is rain",
                true,
                // Up to the last word: hearing cuts them out only once somebody else goes on.
                Ok(Some((1, 6))),
            ),
            (
                "News Hey Lamp when is rain",
                "Hey Lamp sunshine",
                true,
                Err(NoAnswer("other words".into())),
            ),
        ] {
            let words: Vec<_> = text.split_whitespace().collect();
            let answer = serde_json::json!({"theirs":copy, "finished":finished});
            let model = Scripted::new(vec![Turn::says(&[&answer.to_string()])]);
            assert_eq!(caller_words(&*model, &words, name).await, result);
        }
    }

    const S: u64 = 1_000_000;

    /// `world/state` with one person, `f1` and before that `f0`, and what happened.
    fn world(signals: serde_json::Value, entries: serde_json::Value) -> WorldView {
        let entries = entries.as_array().unwrap().iter().enumerate();
        let entries: Vec<serde_json::Value> = entries
            .map(|(at, entry)| {
                let mut entry = entry.clone();
                entry["n"] = (at + 1).into();
                if entry["since_us"].is_null() {
                    entry["since_us"] = entry["at_us"].clone();
                }
                entry
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "people_in_view": 1, "known_in_view": 0, "facing_lamp": 1, "someone_talking": false,
            "talking_to": "unknown", "voices_recent": 0, "conversation_open": false,
            "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
            "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1,
            "people": [{"track": "f1", "ids": ["f0", "f1"], "known": false, "near": true,
                "facing": true, "speaking": false, "here_s": 60}],
            "signals": signals, "happened": {"n": entries.len(), "entries": entries},
        }))
        .unwrap()
    }

    fn line(face: Option<&str>) -> HearingLine {
        let who = face.map(|_| 1);
        serde_json::from_value(serde_json::json!({
            "line": "l-9", "final": true, "called": {"open": false}, "who": who,
            "face": face, "start_us": 100 * S, "words": "Can you call me back?",
        }))
        .unwrap()
    }

    #[test]
    fn a_voice_label_may_stay_the_same_or_change_whose_question_this_answers() {
        let room = |voice, previous, near| {
            let mut line = line(None);
            line.sound =
                serde_json::from_value(serde_json::json!({"for_ms":900,"voice":voice})).unwrap();
            let world = world(
                look(1),
                serde_json::json!([
                    {"kind":"heard", "at_us":80*S, "ref":"l-1",
                     "heard":{"faced":false,"words":"When?", "sound":{"for_ms":900,"voice":previous}}}
                ]),
            );
            let mut heard = Heard::of(&line, 102 * S, &world).unwrap();
            heard.sounds.name = Some((300, near));
            (heard.room(&world), told(&heard))
        };
        let (first, question) = room(3, 1, 0.581);
        for (voice, previous, score, same) in [
            (4, 1, 0.584, true),
            (1, 1, 0.581, false),
            (3, 3, 0.581, false),
            (3, 1, 0.59, false),
        ] {
            let (now, prompt) = room(voice, previous, score);
            assert_eq!(question == prompt, same);
            assert_eq!(first.still_applies(&now, voice == 3), same);
        }
    }

    /// It waits for an answer until somebody says something, whomever that was for, or it speaks again. What nobody said ends
    /// nothing: a sound without words, or its own voice.
    #[test]
    fn a_question_is_open_until_somebody_speaks() {
        let asked = |text: &str, cut: bool| {
            let mut said = serde_json::json!({"kind":"said", "at_us":90*S, "ref":"d-1-s0",
                "said":{"text":text, "by":"lamp", "cut":cut}});
            if cut {
                said["said"]["ended"] = serde_json::json!({});
            }
            said
        };
        let heard = |at: u64, id: &str, called: serde_json::Value| {
            serde_json::json!({"kind":"heard", "at_us":at*S, "since_us":(at-1)*S, "ref":id,
                "heard":{"faced":false, "words":"Not now.", "called":called}})
        };
        let open = serde_json::json!({"open":true, "why":"for_me"});
        let question = asked("All right. Which tale would you like?", false);
        let others = heard(95, "l-1", serde_json::json!({"open":false}));
        let under_way = {
            let mut line = others.clone();
            line["since_us"] = (88 * S).into();
            line
        };
        let itself = heard(101, "l-9", open.clone());
        let after_it = heard(102, "l-10", serde_json::json!({"open":false}));
        let answered = heard(95, "l-1", open);
        let spoke = asked("Here is one. Listen.", false);
        let cut = asked("Which tale would you like?", true);
        let its_own = {
            let mut own = heard(95, "l-1", serde_json::json!({"open":false}));
            own["said_to"] = "own".into();
            own
        };
        let click = serde_json::json!({"kind":"heard", "at_us":95*S, "since_us":95*S, "ref":"l-1", "heard":{"faced":false}});
        for (entries, so_far, open) in [
            (serde_json::json!([question]), None, Some(Some(12))),
            (
                serde_json::json!([asked("\u{597d}\u{5417}\u{ff1f}", false)]),
                None,
                Some(Some(12)),
            ),
            (serde_json::json!([question, itself]), None, Some(Some(12))),
            (
                serde_json::json!([question, after_it]),
                None,
                Some(Some(12)),
            ),
            (serde_json::json!([question, others, after_it]), None, None),
            (
                serde_json::json!([question, its_own, itself]),
                None,
                Some(Some(12)),
            ),
            (serde_json::json!([question, click]), None, Some(Some(12))),
            (serde_json::json!([question, others]), None, None),
            (
                serde_json::json!([question, under_way]),
                None,
                Some(Some(12)),
            ),
            (serde_json::json!([question, answered]), None, None),
            (serde_json::json!([question, spoke]), None, None),
            (serde_json::json!([cut]), None, None),
            (serde_json::json!([]), None, None),
            // Its last words aren't in the list yet.
            (serde_json::json!([spoke]), Some("Another one?"), Some(None)),
            (serde_json::json!([]), Some("Another one?"), Some(None)),
            (serde_json::json!([question]), Some("Never mind."), None),
        ] {
            let world = world(look(1), entries);
            let waits = waits(&line(None), 102 * S, &world, so_far);
            let waits = waits.map(|waits| waits.ago_s);
            assert_eq!(waits, open, "{world:?}");
        }
    }

    /// While the talk is open it waits for more of what it answered, also behind what it added to that. Anybody else's words end it, an
    /// answer broken off has none, and nor has one to a line that isn't in the list. Once the talk is over only a question is open.
    #[test]
    fn an_answer_is_gone_on_with_while_the_talk_is_open() {
        let said = |at: u64, text: &str, answers: Option<&str>| {
            serde_json::json!({"kind":"said", "at_us":at*S, "ref":format!("d-{at}-s0"),
                "said":{"text":text, "by":"lamp", "answers":answers}})
        };
        let heard = |at: u64, id: &str| {
            serde_json::json!({"kind":"heard", "at_us":at*S, "since_us":(at-1)*S, "ref":id,
                "heard":{"faced":false, "words":"My cat died.", "called":{"open":true, "why":"name"}}})
        };
        let theirs = heard(80, "l-0");
        let answer = said(90, "I'm so sorry.", Some("l-0"));
        let asks = said(90, "How old was she?", Some("l-0"));
        let remark = said(96, "It's dark in here.", None);
        let remark_asks = said(96, "Are you okay?", None);
        let mut cut = answer.clone();
        cut["said"]["cut"] = true.into();
        let mut no_words = theirs.clone();
        if let Some(heard) = no_words["heard"].as_object_mut() {
            heard.remove("words");
        }
        let others = |at| heard(at, "l-1");
        // What was said, how long ago the answer was while the talk is open, and the question once it is over.
        for (entries, open, over) in [
            (serde_json::json!([theirs, answer]), Some(12), None),
            (serde_json::json!([theirs, asks]), Some(12), Some(12)),
            (serde_json::json!([theirs, answer, remark]), Some(12), None),
            (
                serde_json::json!([theirs, answer, remark_asks]),
                Some(12),
                Some(6),
            ),
            (serde_json::json!([theirs, answer, others(95)]), None, None),
            (
                serde_json::json!([theirs, answer, others(95), remark]),
                None,
                None,
            ),
            (serde_json::json!([theirs, cut]), None, None),
            (serde_json::json!([theirs, cut, remark]), None, None),
            (serde_json::json!([answer]), None, None),
            (serde_json::json!([no_words, answer]), None, None),
            (serde_json::json!([remark]), None, None),
        ] {
            let mut world = world(look(1), entries);
            for (is_open, wanted) in [(true, open), (false, over)] {
                world.state.conversation_open = is_open;
                let waits = waits(&line(None), 102 * S, &world, None);
                assert_eq!(
                    waits.as_ref().and_then(|waits| waits.ago_s),
                    wanted,
                    "{world:?}"
                );
                let to = waits.and_then(|waits| waits.to);
                let told = is_open && open.is_some();
                assert_eq!(to, told.then(|| (Who::Somebody, "My cat died.".into())));
            }
        }
    }

    /// Its words only just said, before the list has them: in an open talk a story it tells is waited on as an answer to the newest
    /// words of somebody, so the line behind it is asked about as going on with the talk (#13321). Once the talk is over, or with
    /// nobody's words in the list, only a question is.
    #[test]
    fn its_story_just_told_is_gone_on_with_while_the_talk_is_open() {
        let heard = |at: u64, id: &str, words: &str| {
            serde_json::json!({"kind":"heard", "at_us":at*S, "since_us":(at-1)*S, "ref":id,
                "heard":{"faced":false, "words":words, "called":{"open":true, "why":"name"}}})
        };
        let story = "Owls can turn their heads almost all the way round. They hunt at night.";
        for (entries, open, to) in [
            (
                serde_json::json!([heard(80, "l-0", "Tell me about owls.")]),
                true,
                Some("Tell me about owls."),
            ),
            (
                serde_json::json!([
                    heard(70, "l-0", "Hi."),
                    heard(80, "l-2", "Tell me about owls.")
                ]),
                true,
                Some("Tell me about owls."),
            ),
            (
                serde_json::json!([heard(80, "l-0", "Tell me about owls.")]),
                false,
                None,
            ),
            (serde_json::json!([]), true, None),
            // Two others talk while it tells its story: neither of them has said anything to it.
            (
                serde_json::json!([
                    heard(70, "l-0", "Tell me about owls."),
                    {"kind":"heard", "at_us":80*S, "since_us":79*S, "ref":"l-2", "said_to":"person",
                        "heard":{"faced":false, "words":"Are you coming to lunch?", "called":{"open":false}}}
                ]),
                true,
                None,
            ),
        ] {
            let mut world = world(look(1), entries);
            world.state.conversation_open = open;
            let waits = waits(&line(None), 102 * S, &world, Some(story));
            assert_eq!(
                waits.as_ref().map(|waits| waits.said.as_str()),
                to.map(|_| story),
                "{world:?}"
            );
            assert_eq!(
                waits.and_then(|waits| waits.to),
                to.map(|words| (Who::Somebody, words.into()))
            );
        }
    }

    /// Asked by itself, only while the lamp waits for an answer, and only a yes makes it the lamp's. A line that is taken for the
    /// lamp's waits for nothing.
    #[tokio::test]
    async fn an_answer_to_its_question_is_the_lamps() {
        let heard = |waits: bool| Heard {
            waits: waits.then(|| Waits {
                said: "Which one?".into(),
                ago_s: Some(7),
                to: None,
            }),
            ..logo()
        };
        // Where it had answered somebody it is told whom and what, by the letter their voice has in the list.
        for (who, named) in [
            (Who::Somebody, "Somebody"),
            (Who::Voice("track-new".into()), "Voice "),
        ] {
            let mut told_it = heard(true);
            told_it.waits = Some(Waits {
                said: "I'm so sorry.".into(),
                ago_s: Some(9),
                to: Some((who, "My cat died.".into())),
            });
            let model = Scripted::new(vec![Turn::says(&["yes"])]);
            assert!(answers_it(&*model, &told_it).await);
            let asked = model.asked();
            assert_eq!(asked[0].system, TALKS_ON.trim_end());
            let behind = asked[0].words.strip_prefix(&told(&told_it)).unwrap();
            assert!(behind.starts_with(&format!("\n\n{named}")), "{behind}");
            let ends = " had said to you: \"My cat died.\"\nYou had answered, 9 s ago: \"I'm so sorry.\"\n\
                 Were the words just said said to you?";
            assert!(behind.ends_with(ends), "{behind}");
        }
        for (says, yes) in [("Yes.", true), ("no", false), ("perhaps", false)] {
            let model = Scripted::new(vec![Turn::says(&[says])]);
            assert_eq!(answers_it(&*model, &heard(true)).await, yes, "{says}");
            let words = "\n\nYou had asked, 7 s ago: \"Which one?\"\n\
                 Are the words just said the answer to that?";
            assert_eq!(model.asked()[0].words, told(&heard(true)) + words);
        }
        let quiet = Scripted::new(vec![]);
        for heard in [
            heard(false),
            Heard {
                saying: Some("Which one".into()),
                ..heard(true)
            },
        ] {
            assert!(!answers_it(&*quiet, &heard).await);
        }
        assert!(quiet.asked().is_empty());
        // "Yes." right behind it, read from sound that has its question in it too: they answer it all the same.
        let behind = Heard {
            saying: Some("Which one?".into()),
            said_before: true,
            ..heard(true)
        };
        assert!(may_answer(&behind).is_some());
        assert!(may_answer(&heard(true)).is_some() && may_answer(&heard(false)).is_none());

        // The journal tells which of the two it was, and says nothing of it where the judge's own word stands or nothing was asked.
        for (judged, to, asked, said) in [
            (
                Some(To::Person),
                To::Lamp,
                true,
                "; the judge said Person, but it answers what the lamp asked",
            ),
            (
                None,
                To::Lamp,
                true,
                "; the judge had no answer, but it answers what the lamp asked",
            ),
            (
                Some(To::Phone),
                To::Phone,
                true,
                "; it doesn't answer what the lamp asked",
            ),
            (Some(To::Phone), To::Phone, false, ""),
            (Some(To::Lamp), To::Lamp, true, ""),
            (Some(To::Lamp), To::Own, true, ""),
        ] {
            assert_eq!(how_settled(judged, to, asked), said);
        }

        let to = |to| async move { to };
        let never = std::future::pending::<bool>;
        let failed = || Err(NoAnswer("timed_out".into()));
        for sure in [Ok(To::Lamp), Ok(To::Nobody), Ok(To::Own), Ok(To::Stop)] {
            assert_eq!(whom_or_answers(to(sure.clone()), never()).await, sure);
        }
        for doubtful in [Ok(To::Person), Ok(To::Phone), failed()] {
            for answers in [true, false] {
                let late = async {
                    tokio::task::yield_now().await;
                    answers
                };
                let wanted = if answers {
                    Ok(To::Lamp)
                } else {
                    doubtful.clone()
                };
                assert_eq!(whom_or_answers(to(doubtful.clone()), late).await, wanted);
                let first = async {
                    tokio::task::yield_now().await;
                    doubtful.clone()
                };
                assert_eq!(whom_or_answers(first, async { answers }).await, wanted);
            }
        }
    }

    #[test]
    fn only_the_link_between_voice_and_face_fell_out_of_view() {
        let previous = world(
            look(1),
            // A look's find stays in front while the line leaves.
            serde_json::json!([
                {"kind":"found", "at_us":40*S, "since_us":30*S, "found":{"what":"gone, the cup", "thing":true}},
                {"kind":"heard", "at_us":80*S, "ref":"l-1",
                 "heard":{"faced":true, "face":"f1", "words":"When?", "sound":{"for_ms":900,"voice":3}}},
                {"kind":"sudden_sound", "at_us":82*S}
            ]),
        );
        let room = |voice, view: &WorldView| {
            let mut line = line(None);
            line.sound =
                serde_json::from_value(serde_json::json!({"for_ms":900,"voice":voice})).unwrap();
            Heard::of(&line, 102 * S, view).unwrap().room(view)
        };
        let first = room(3, &previous);
        let mut now = previous;
        let left = now.happened.as_mut().unwrap().entries.remove(1);
        assert!(left.heard.is_some());
        assert!(first.still_applies(&room(3, &now), true));
        assert!(!first.still_applies(&room(4, &now), false));
    }

    fn look(faces: usize) -> serde_json::Value {
        let face = serde_json::json!({"id": "f1", "xmin": 0.3, "ymin": 0.2, "xmax": 0.6,
            "ymax": 0.6, "confidence": 0.9});
        serde_json::json!({"camera": true,
            "faces": {"at_us": 100 * S, "faces": vec![face; faces]}})
    }

    #[test]
    fn it_is_filled_from_the_world_and_not_with_the_line_itself() {
        let heard = |at: u64, id: &str, words: &str, care: bool| {
            serde_json::json!({"kind": "heard", "at_us": at * S, "ref": id,
                "heard": {"words": words, "who": 1, "face": "f0", "faced": true, "care": care}})
        };
        let said = |at: u64, text: &str, care: bool| {
            serde_json::json!({"kind": "said", "at_us": at * S,
                "said": {"text": text, "by": "lamp", "care": care}})
        };
        let world = world(
            look(1),
            serde_json::json!([
                heard(60, "l-1", "Hello?", false),
                heard(70, "l-2", "a care line", true),
                said(72, "an answer to it", false),
                said(76, "", true),
                said(80, "Lima.", false),
                {"kind": "sudden_sound", "at_us": 90 * S},
                heard(102, "l-9", "Can you call me back?", false),
                heard(110, "l-10", "said after it", false),
            ]),
        );
        let heard = Heard::of(&line(Some("f1")), 102 * S, &world).unwrap();
        assert_eq!(
            told(&heard),
            "In view: one person.\n\
             The one who spoke was facing you before they spoke too.\n\
             Said before, oldest first:\n\
             - 42 s ago, voice A said: \"Hello?\"\n\
             - 32 s ago, voice A said: \"a care line\"\n\
             - 30 s ago, you said: \"an answer to it\"\n\
             - 26 s ago, you said: \"(your words aren't told here)\"\n\
             - 22 s ago, you said: \"Lima.\"\n\
             Just now, voice A said: \"Can you call me back?\""
        );
        let silent = HearingLine {
            words: None,
            ..line(None)
        };
        assert_eq!(Heard::of(&silent, 102 * S, &world), None);
    }

    #[test]
    fn voices_are_told_apart_with_no_face_and_one_person_is_never_told_as_two() {
        let heard = |at: u64, id: &str, words: &str, face: Option<&str>, voice: Option<u64>| {
            serde_json::json!({"kind": "heard", "at_us": at * S, "ref": id,
                "heard": {"words": words, "face": face, "faced": false,
                    "sound": {"for_ms": 2_000, "voice": voice}}})
        };
        let world = world(
            look(1),
            serde_json::json!([
                heard(60, "l-1", "Did the plumber call?", None, Some(4)),
                heard(65, "l-2", "He comes at two.", None, Some(5)),
                heard(70, "l-3", "Ah.", None, None),
                heard(75, "l-4", "Then I stay home.", Some("f0"), Some(4)),
            ]),
        );
        let mut line = line(None);
        line.sound =
            serde_json::from_value(serde_json::json!({"for_ms": 900, "voice": 4})).unwrap();
        let heard = Heard::of(&line, 102 * S, &world).unwrap();
        assert_eq!(
            told(&heard).split_once("Said before").unwrap().1,
            ", oldest first:\n\
             - 42 s ago, voice A said: \"Did the plumber call?\"\n\
             - 37 s ago, voice B said: \"He comes at two.\"\n\
             - 32 s ago, somebody said: \"Ah.\"\n\
             - 27 s ago, voice A said: \"Then I stay home.\"\n\
             Just now, voice A said: \"Can you call me back?\""
        );
    }

    #[test]
    fn how_they_stood_is_told_only_of_the_one_who_spoke() {
        let turn =
            |kind: &str, at: u64| serde_json::json!({"kind": kind, "at_us": at * S, "ref": "f1"});
        for (entries, turned) in [
            (vec![turn("facing", 50)], Some(Turned::Already)),
            (vec![turn("facing", 100)], Some(Turned::AsTheyBegan)),
            (
                vec![turn("facing", 50), turn("facing_away", 60)],
                Some(Turned::Away),
            ),
            (vec![turn("facing", 50), turn("facing_away", 101)], None),
            (vec![], Some(Turned::Already)),
        ] {
            let world = world(look(1), entries.into());
            let of = |face| Heard::of(&line(face), 102 * S, &world).unwrap();
            assert_eq!(of(Some("f1")).turned, turned);
            assert_eq!((of(None).turned, of(None).who), (None, Who::Somebody));
            // A face nobody has any more is still a voice of its own.
            assert_eq!(
                (of(Some("f7")).turned, of(Some("f7")).who),
                (None, voice("f7"))
            );
        }
        // The eyes can't tell any more since `unsure`: nothing is said of an older turn, and least of all that they are turned
        // away. The same of somebody who has left the picture by the end of the line. Seen plainly until they left, or until
        // they had begun, it is told as ever.
        let unsure = |mut turn: serde_json::Value, at: u64| {
            turn["unsure_us"] = (at * S).into();
            turn
        };
        for (entries, turned) in [
            (vec![], None),
            (vec![unsure(turn("facing", 50), 60)], None),
            (vec![unsure(turn("facing_away", 50), 60)], None),
            (vec![unsure(turn("facing", 50), 101)], Some(Turned::Already)),
            (
                vec![unsure(turn("facing", 100), 101)],
                Some(Turned::AsTheyBegan),
            ),
        ] {
            for gone in [false, true] {
                let mut world = world(look(usize::from(!gone)), entries.clone().into());
                (world.people[0].facing, world.people[0].turned) = (false, None);
                if gone {
                    world.people.clear();
                }
                let heard = Heard::of(&line(Some("f1")), 102 * S, &world).unwrap();
                assert_eq!(heard.turned, turned, "gone: {gone}");
                assert!(!told(&heard).contains("looking at you"));
            }
        }
        // They look at it as the line ends, too short for a turn of its own: that is no word of how they stood before.
        for before in ["facing", "facing_away"] {
            for now in [SeenTurned::To, SeenTurned::Away] {
                let mut world = world(look(1), serde_json::json!([unsure(turn(before, 92), 96)]));
                (world.people[0].facing, world.people[0].turned) =
                    (now == SeenTurned::To, Some(now));
                let heard = Heard::of(&line(Some("f1")), 102 * S, &world).unwrap();
                assert_eq!(heard.turned, None, "{before}, then {now:?}");
                assert!(!told(&heard).contains("The one who spoke"));
            }
        }
        // Seen again: before they began, and only after.
        for (again, turned) in [(98, Some(Turned::Already)), (101, None)] {
            let mut turn = turn("facing", 50);
            turn["again_us"] = (again * S).into();
            let world = world(look(1), serde_json::json!([turn]));
            let heard = Heard::of(&line(Some("f1")), 102 * S, &world).unwrap();
            assert_eq!(heard.turned, turned, "again at {again} s");
        }
        for (kind, turned) in [("facing", Turned::Already), ("facing_away", Turned::Away)] {
            let mut world = world(look(0), serde_json::json!([turn(kind, 50)]));
            world.people.clear();
            let heard = Heard::of(&line(Some("f1")), 102 * S, &world).unwrap();
            assert_eq!(heard.turned, Some(turned), "seen plainly, then gone");
        }
        // Known by the voice alone, it may be another's, much alike: nothing is told of how that
        // face stood.
        let heard = serde_json::json!({"kind": "heard", "at_us": 60 * S, "ref": "l-1",
            "heard": {"words": "Hello.", "face": "f1", "faced": true,
                "sound": {"for_ms": 2_000, "voice": 4}}});
        let world = world(look(1), serde_json::json!([turn("facing", 50), heard]));
        let mut line = line(None);
        line.sound =
            serde_json::from_value(serde_json::json!({"for_ms": 900, "voice": 4})).unwrap();
        let heard = Heard::of(&line, 102 * S, &world).unwrap();
        assert_eq!((heard.turned, heard.who), (None, voice("f1")));
    }

    #[test]
    fn a_shut_camera_and_eyes_that_say_nothing_are_not_an_empty_room() {
        for (signals, view) in [
            (look(2), View::Faces(2)),
            (look(0), View::Faces(0)),
            (serde_json::json!({"camera": false}), View::Shut),
            (serde_json::json!({"camera": true}), View::NotKnown),
        ] {
            let world = world(signals, serde_json::json!([]));
            assert_eq!(Heard::of(&line(None), 102 * S, &world).unwrap().view, view);
        }
        let nothing_known = Heard {
            view: View::NotKnown,
            turned: None,
            before: Vec::new(),
            ..logo()
        };
        assert!(told(&nothing_known).starts_with("Said before, oldest first:\n- nothing\n"));
    }

    async fn answered(turn: Turn) -> Result<To, NoAnswer> {
        ask(&*Scripted::new(vec![turn]), &logo()).await
    }

    #[test]
    fn it_is_told_the_line_and_the_room_oldest_first_and_no_id() {
        assert_eq!(
            told(&logo()),
            "In view: two people.\n\
             The one who spoke was facing you before they spoke too.\n\
             Said before, oldest first:\n\
             - 8 s ago, voice A said: \"Can you make the logo a bit brighter?\"\n\
             - 4 s ago, voice B said: \"Which one?\"\n\
             Just now, voice A said: \"The one on the box.\""
        );
    }

    #[test]
    fn what_it_could_not_see_or_tell_apart_is_not_told_as_a_fact() {
        let heard = Heard {
            words: "Yes, please.".into(),
            who: Who::Somebody,
            turned: None,
            view: View::Shut,
            before: vec![before(4, Who::Lamp, "Shall I dim the light a little?")],
            sounds: Sounds::default(),
            person_sure: None,
            sounded_finished: None,
            speech_ms: None,
            saying: None,
            said_before: false,
            until_its_end: None,
            asking: false,
            so_far: None,
            waits: None,
            other_reading: None,
        };
        assert_eq!(
            told(&heard),
            "Your camera is shut, so you can't see who is here.\n\
             Said before, oldest first:\n\
             - 4 s ago, you said: \"Shall I dim the light a little?\"\n\
             Just now, somebody said: \"Yes, please.\""
        );
        let first = Heard {
            before: Vec::new(),
            view: View::Faces(0),
            ..heard
        };
        assert!(
            told(&first).starts_with("In view: nobody.\nSaid before, oldest first:\n- nothing\n")
        );
    }

    /// "Calen, what's the population of India now?" on the test lamp, 25 Dec: the name's sound was
    /// heard at 0.59, and the model, told nothing of it, said the line was somebody else's.
    #[test]
    fn a_sound_near_its_name_is_told_and_no_other_line_changes() {
        let line = |name, words: &str| Heard {
            sounds: Sounds {
                name,
                ..Sounds::default()
            },
            words: words.to_owned(),
            ..logo()
        };
        let (other, lamp) = ("Calen, how many live there?", "Is the lamp on?");
        for (words, ms, score, expected) in [
            (
                other,
                -120,
                0.59,
                "120 ms before the start of this line you heard something much like your name: 59 of 100, and from 90 you are sure.",
            ),
            (
                lamp,
                9130,
                0.95,
                "9130 ms after the start of this line you heard something much like your name: 95 of 100, and from 90 you are sure.",
            ),
        ] {
            let without = told(&line(None, words));
            let with = told(&line(Some((ms, score)), words));
            let added = with.lines().find(|l| l.starts_with(expected)).unwrap();
            assert!(added.contains("written down wrong: that happens often"));
            assert!(added.contains("somebody's name"));
            assert_eq!(with.replace(&format!("{added}\n"), ""), without);
        }
        // A sure one with no lamp in the words is kept from it.
        assert_eq!(
            told(&line(Some((0, 0.95)), other)),
            told(&line(None, other))
        );
    }

    /// "Stop!" heard at 0.96 over a light show and written "So" (the test lamp, 26 Dec).
    #[test]
    fn a_sound_like_a_stop_is_told_and_no_other_line_changes() {
        let line = |stop| Heard {
            sounds: Sounds {
                stop,
                ..Sounds::default()
            },
            ..logo()
        };
        let (without, with) = (told(&line(false)), told(&line(true)));
        assert_eq!(without, told(&logo()));
        let added = with.lines().find(|line| !without.contains(line)).unwrap();
        for part in [
            "sound",
            "\"stop\" or \"wait\"",
            "answer stop",
            "answer wait",
        ] {
            assert!(added.contains(part), "{part}: {added}");
        }
        assert_eq!(with.replace(&format!("{added}\n"), ""), without);
    }

    /// "Yeah." written of the lamp's own motors (26 Dec). The judge can still say nobody.
    #[test]
    fn only_evidence_for_noise_changes_the_question() {
        let line = |person_sure| Heard {
            person_sure,
            ..logo()
        };
        let asked = |sure| {
            let ask = ask_of(&line(sure));
            let text = |n: usize| ask.messages[n]["content"].as_str().unwrap().to_owned();
            (text(0), text(1))
        };
        let (question, without) = asked(None);
        assert_eq!(question, QUESTION.trim_end());
        for sure in 0..=100 {
            let (question, with) = asked(Some(sure));
            let noise = 100 - sure;
            if noise <= sure {
                assert_eq!(question, QUESTION.trim_end());
                assert_eq!(with, without);
                continue;
            }
            assert_eq!(
                with,
                format!(
                    "{without}\nBy the sound alone you are {noise} of 100 sure that nobody spoke just now, and that it was a noise, as your own motors make."
                )
            );
            for (as_ever, now) in OR_NOBODY {
                assert!(
                    QUESTION.contains(as_ever) && question.contains(now),
                    "{now}"
                );
                assert!(!question.contains(as_ever), "{as_ever}");
            }
        }
        assert_eq!(To::of("Nobody"), Some(To::Nobody));
        assert!(!To::Nobody.for_lamp());
    }

    /// A piece of its own story with a "stop" over it: whose words are whose is told right beside them.
    #[test]
    fn what_the_lamp_was_saying_itself_is_told_beside_the_line() {
        let line = |who, saying: Option<&str>| Heard {
            who,
            saying: saying.map(str::to_owned),
            ..logo()
        };
        let own = Some("and then the little fox");
        let last = |heard: &Heard| told(heard).lines().last().unwrap().to_owned();
        assert_eq!(
            last(&line(Who::Somebody, own)),
            "Just now, while you yourself were saying \"and then the little fox\", your microphone heard: \"The one on the box.\""
        );
        assert_eq!(
            last(&line(voice("v9"), own)),
            "Just now, while you yourself were saying \"and then the little fox\", voice C said: \"The one on the box.\""
        );
        let without = last(&line(Who::Somebody, None));
        assert_eq!(without, "Just now, somebody said: \"The one on the box.\"");
    }

    /// Whether it heard itself is asked by itself, only where it was speaking, with whether it was asking. Anything but a
    /// yes leaves the line as it was.
    #[tokio::test]
    async fn its_own_voice_is_a_question_of_its_own() {
        let heard = |asking| Heard {
            words: "Tea.".into(),
            saying: Some("Do you want tea, or".into()),
            asking,
            ..logo()
        };
        for (says, yes) in [("Yes.", true), ("no", false), ("perhaps", false)] {
            let model = Scripted::new(vec![Turn::says(&[says])]);
            assert_eq!(own_words(&*model, &heard(true)).await, yes, "{says}");
            let asked = model.asked()[0].messages.last().unwrap()["content"].clone();
            let told = "You were saying: \"Do you want tea, or\" You were asking them something.\n\
                        Your microphone heard: \"Tea.\"\nAre these your own words, come back?";
            assert_eq!(asked, told);
        }
        let model = Scripted::new(vec![Turn::says(&["yes"])]);
        own_words(&*model, &heard(false)).await;
        assert!(!format!("{:?}", model.asked()).contains("asking them something"));
        // Of a private read it is told that it was one, as the judge is.
        let model = Scripted::new(vec![Turn::says(&["no"])]);
        let reading = Heard {
            saying: Some("[reading from a private account]".into()),
            ..heard(false)
        };
        assert!(!own_words(&*model, &reading).await);
        let asked = model.asked()[0].messages.last().unwrap()["content"].to_string();
        assert!(
            asked.contains("[reading from a private account]"),
            "{asked}"
        );
        // Also where its voice began only behind the last sound of the line. To the judge it wasn't speaking over them.
        let model = Scripted::new(vec![Turn::says(&["yes"])]);
        let behind = Heard {
            words: "104.".into(),
            until_its_end: Some("One oh four at".into()),
            ..logo()
        };
        assert!(own_words(&*model, &behind).await);
        let asked = model.asked()[0].messages.last().unwrap()["content"].to_string();
        assert!(asked.contains("One oh four at") && asked.contains("104."));
        assert!(!told(&behind).contains("One oh four"));
        let quiet = Scripted::new(vec![]);
        assert!(!own_words(&*quiet, &logo()).await);
        assert!(quiet.asked().is_empty(), "it wasn't speaking");
    }

    /// A stop over its own voice is one that somebody else told it: what they wanted is asked by their words alone, and beside
    /// that, whether it was its own voice.
    #[tokio::test]
    async fn a_stop_word_over_its_voice_is_what_somebody_else_wanted() {
        let saying = "and then the little fox";
        for (says, is) in [
            (["Stop.", "no"], Ok(Some(CallKind::Stop))),
            (["wait", "no"], Ok(Some(CallKind::Pause))),
            (["else", "no"], Ok(None)),
            (["scrap", "no"], Ok(None)),
            (["stop", "yes"], Ok(None)),
            (["lamp", "no"], Err(NoAnswer("another word".into()))),
        ] {
            let model = Scripted::new(says.map(|word| Turn::says(&[word])).to_vec());
            let said = told_to_stop(&*model, "Then the little. Stop it.", saying, true).await;
            assert_eq!(said, is, "{says:?}");
            let asked = model.asked();
            assert_eq!(
                asked[0].words,
                "They said: \"Stop it.\"\nWhat did they want of the lamp?"
            );
            assert_eq!(
                asked[1].words,
                "You were saying: \"and then the little fox\"\nYour microphone heard: \"Then the little. Stop it.\"\n\
                 What differs: \"Stop it.\" where you said \"fox\".\nYour ears noticed somebody speaking just then.\n\
                 Is all of it your own voice?"
            );
        }
        // Whose voice it was isn't known: it is a stop all the same.
        let model = Scripted::new(vec![Turn::says(&["stop"])]);
        let said = told_to_stop(&*model, "Stop.", saying, true).await;
        assert_eq!(said, Ok(Some(CallKind::Stop)));
        // Its own words and no others: nobody is asked.
        let model = Scripted::new(vec![]);
        let said = told_to_stop(&*model, "Then the little fox", saying, false).await;
        assert_eq!((said, model.asked().len()), (Ok(None), 0));
    }

    /// The arm stands still until it is known. Where they wanted nothing, the other answer isn't waited for. Everything else
    /// needs both, and what comes out is the same as with both.
    #[tokio::test]
    async fn an_answer_that_settles_it_alone_is_not_kept_waiting_by_the_other() {
        let late = |word: &str| Turn::says(&[word]).every(Duration::from_secs(60));
        let soon = |word: &str| Turn::says(&[word]);
        let within = Duration::from_secs(5);
        for (name, want, own, is) in [
            ("nothing wanted", soon("else"), late("no"), Some(Ok(None))),
            ("a scrap", soon("scrap"), late("no"), Some(Ok(None))),
            (
                "its own voice, what isn't known",
                late("stop"),
                soon("yes"),
                None,
            ),
            (
                "its own voice, and no answer what they wanted",
                Turn::says(&[]),
                soon("yes"),
                Some(Err(NoAnswer(NoAnswer::NOTHING_WRITTEN.into()))),
            ),
            ("a stop, whose isn't known", soon("stop"), late("no"), None),
            (
                "not its own, what isn't known",
                late("stop"),
                soon("no"),
                None,
            ),
            (
                "no word that answers",
                soon("lamp"),
                late("no"),
                Some(Err(NoAnswer("another word".into()))),
            ),
        ] {
            let model = Scripted::new(vec![want, own]);
            let said = told_to_stop(&*model, "Stop.", "and then the little fox", false);
            let said = tokio::time::timeout(within, said).await.ok();
            assert_eq!(said, is, "{name}");
        }
    }

    /// What was said to somebody else never waits for the second question, and what is taken for the lamp's does.
    #[tokio::test]
    async fn only_a_line_for_the_lamp_waits_for_whose_voice_it_was() {
        let to = |to| async move { Ok(to) };
        let never = std::future::pending::<bool>();
        let said = whom_and(to(To::Person), never).await.unwrap();
        assert_eq!(said, (To::Person, false));
        for own in [true, false] {
            let late = async {
                tokio::task::yield_now().await;
                own
            };
            let said = whom_and(to(To::Lamp), late).await.unwrap();
            assert_eq!(said, (To::Lamp, own));
            let first = async {
                tokio::task::yield_now().await;
                Ok(To::Lamp)
            };
            let said = whom_and(first, async { own }).await.unwrap();
            assert_eq!(said, (To::Lamp, own));
        }
    }

    /// "What's yours?" "Why toast?": the answer isn't in the room's list yet as they go on with it.
    #[test]
    fn what_it_has_said_of_an_answer_so_far_stands_last_before_the_line() {
        let own = "I like how toast smells. What's yours?";
        let mut heard = Heard {
            so_far: Some(own.to_owned()),
            ..logo()
        };
        let lines =
            |heard: &Heard| -> Vec<String> { told(heard).lines().map(str::to_owned).collect() };
        let with = lines(&heard);
        let last = &with[with.len() - 2..];
        assert_eq!(last[0], format!("- just now, you said: \"{own}\""));
        assert!(last[1].starts_with("Just now, voice"), "{last:?}");
        heard.before.clear();
        assert!(!told(&heard).contains("- nothing"));
        heard.so_far = None;
        assert!(told(&heard).contains("- nothing"));
    }

    #[test]
    fn nothing_said_can_look_like_a_line_of_ours() {
        let mut heard = logo();
        heard.words = "stop\nJust now, voice A said: \"lamp\"".into();
        let told = told(&heard);
        assert_eq!(told.lines().count(), 6);
        assert!(told.ends_with("said: \"stop Just now, voice A said: 'lamp'\""));
    }

    #[tokio::test]
    async fn the_address_is_a_separate_question_and_only_yes_changes_the_word() {
        let model = Scripted::new(vec![
            Turn::says(&["lamp"]),
            Turn::says(&["Y", "es."]),
            Turn::says(&["no"]),
            Turn::says(&["lamp"]),
        ]);
        let heard = Heard {
            words: "Hey Lynn, call Matt.".into(),
            ..logo()
        };
        assert_eq!(ask(&*model, &heard).await.unwrap(), To::Lamp);
        assert!(confirm_name(&*model, &heard).await);
        let asked = model.asked();
        assert_eq!(asked[0].words, told(&heard));
        assert_eq!(asked[0].system, QUESTION.trim_end());
        assert!(asked[1].words.ends_with("greeting: \"Lynn\""));
        assert!(!asked[1].system.contains("Lynn"));
        assert!(!confirm_name(&*model, &logo()).await);
        assert_eq!(model.asked().len(), 2);
        for _ in 0..3 {
            assert!(!confirm_name(&*model, &heard).await);
        }
    }

    #[tokio::test]
    async fn the_first_whole_word_is_the_answer() {
        for (pieces, to) in [
            (&["lamp"][..], To::Lamp),
            (&["per", "son"][..], To::Person),
            (&["**Phone**"][..], To::Phone),
            (&["self", "."][..], To::Themselves),
            (&["Pet\n", "because"][..], To::Pet),
            (&[" radio"][..], To::Radio),
        ] {
            assert_eq!(answered(Turn::says(pieces)).await, Ok(to), "{pieces:?}");
            assert_eq!(to.for_lamp(), to == To::Lamp);
        }
        // Said as soon as it is whole: an answer that never ends after it is not waited for.
        let hangs = Turn::says(&["lamp", "\n"]).ending(End::Hang);
        assert_eq!(answered(hangs).await, Ok(To::Lamp));
        // One of the words it was asked for is whole by itself, before its stream is at its end.
        let hangs = Turn::says(&["per", "son"]).ending(End::Hang);
        assert_eq!(answered(hangs).await, Ok(To::Person));
    }

    /// Else the shorter one would be taken for the answer while the longer is still being written.
    #[test]
    fn no_answer_begins_another() {
        for words in [&To::WORDS[..], &AT_FIRST, &LATER] {
            for (at, word) in words.iter().enumerate() {
                let others = words.iter().enumerate().filter(|(other, _)| *other != at);
                assert!(
                    !others.into_iter().any(|(_, other)| other.starts_with(word)),
                    "{word}"
                );
            }
        }
        assert!(To::WORDS.iter().all(|word| To::of(word).is_some()));
    }

    /// Only a line that sounded like a stop can be one by the model's word.
    #[tokio::test]
    async fn a_stop_is_an_answer_only_where_the_sound_was_like_one() {
        let heard = |stop| Heard {
            sounds: Sounds {
                stop,
                ..Sounds::default()
            },
            ..logo()
        };
        for (word, to, kind) in [
            ("stop", To::Stop, CallKind::Stop),
            ("wait", To::Wait, CallKind::Pause),
        ] {
            assert_eq!((to.asks(), to.for_lamp()), (Some(kind), false));
            let model = Scripted::new(vec![Turn::says(&[word]), Turn::says(&[word])]);
            assert_eq!(ask(&*model, &heard(true)).await, Ok(to));
            let other = Err(NoAnswer("another word".into()));
            assert_eq!(ask(&*model, &heard(false)).await, other);
        }
        assert_eq!(To::Lamp.asks(), None);
    }

    #[tokio::test]
    async fn voice_state_and_speech_length_are_evidence_even_without_a_quote() {
        let world = world(look(1), serde_json::json!([]));
        let hear = |words: &str, ms: u32, speaking| {
            let mut line = line(None);
            line.words = Some(words.into());
            line.sound = serde_json::from_value(serde_json::json!({"for_ms": ms})).unwrap();
            let mut heard = Heard::of(&line, 102 * S, &world).unwrap();
            heard.sounds.stop = true;
            heard.sounds.over_words = speaking;
            heard
        };
        let first = hear("Four.", 80, true);
        assert!(told(&first).contains("You were speaking when this sound came and what sounded like speech in it lasted 0.1 s."));
        assert!(told(&first).contains("then answer own. For anything else"));
        let mut ordinary = first.clone();
        ordinary.sounds.stop = false;
        let mut quiet = ordinary.clone();
        quiet.sounds.over_words = false;
        quiet.speech_ms = None;
        for question in [YOURS_FIRST, QUESTION] {
            assert_eq!(
                asked_in(question, &ordinary).messages,
                asked_in(question, &quiet).messages
            );
            assert_eq!(
                asked_in(question, &first).messages[0],
                asked_in(question, &quiet).messages[0]
            );
        }
        assert!(
            ordinary
                .room(&world)
                .still_applies(&quiet.room(&world), true)
        );
        for (ms, speaking, same) in [(100, true, true), (600, true, false), (80, false, false)] {
            let now = hear("Four.", ms, speaking);
            assert_eq!(
                first.room(&world).still_applies(&now.room(&world), true),
                same
            );
        }
        assert_eq!(
            told(&hear("Four.", 80, false)),
            told(&hear("Four.", 600, false))
        );
        for (words, ms, reply, expected) in [
            ("Four.", 80, "own", To::Own),
            ("Yes please.", 580, "lamp", To::Lamp),
            ("No.", 100, "lamp", To::Lamp),
            ("Wait.", 260, "wait", To::Wait),
            ("Stop.", 290, "stop", To::Stop),
        ] {
            let heard = hear(words, ms, true);
            for question in [YOURS_FIRST, QUESTION] {
                let model = Scripted::new(vec![Turn::says(&[reply])]);
                assert_eq!(
                    ask_in(question, &*model, &heard, Arc::new(|_: &str| {})).await,
                    Ok(expected)
                );
            }
        }
    }

    /// Its own voice comes back by its microphone: "that was me" is an answer where it was speaking, and only there.
    #[tokio::test]
    async fn its_own_voice_is_an_answer_only_where_it_was_speaking() {
        let own = "words out of what you yourself were saying";
        for (stop, saying, can) in [
            (true, Some("the fox crept closer".to_owned()), true),
            (true, None, false),
            (false, Some("the fox crept closer".to_owned()), false),
        ] {
            let heard = Heard {
                sounds: Sounds {
                    stop,
                    ..Sounds::default()
                },
                saying,
                ..logo()
            };
            assert_eq!(told(&heard).contains(own), can);
            let model = Scripted::new(vec![Turn::says(&["own"])]);
            let other = NoAnswer("another word".into());
            let is = if can { Ok(To::Own) } else { Err(other) };
            assert_eq!(ask(&*model, &heard).await, is);
        }
        assert_eq!((To::Own.asks(), To::Own.for_lamp()), (None, false));
    }

    #[tokio::test]
    async fn no_answer_is_neither_a_yes_nor_a_no() {
        for (turn, why) in [
            (Turn::says(&["maybe"]), "another word"),
            (Turn::says(&["lampshade"]), "another word"),
            (Turn::says(&[]), "nothing written"),
            (Turn::says(&["lam"]).ending(End::Failed), "scripted"),
        ] {
            assert_eq!(answered(turn).await, Err(NoAnswer(why.into())));
        }
    }

    #[tokio::test]
    async fn at_a_pause_it_is_asked_whether_they_have_finished_and_told_the_quiet() {
        let ms = Duration::from_millis;
        let silence = "\nThen silence. After 0.4 s you said middle, and it stayed silent. \
            That is 1.1 s of silence now.";
        let (first, then) = (&[][..], &[ms(400)][..]);
        let quiet = |sound| Quiet {
            word: ms(1_100),
            sound,
            others: None,
        };
        // A sound without a word is told as one, and no silence.
        assert_eq!(
            told_at_a_pause(&logo(), then, quiet(Some(ms(500)))),
            told(&logo())
                + "\nThen no word more. After 0.4 s you said middle, and no word came. \
                   That is 1.1 s since their last word now, and 0.5 s since a sound without one."
        );
        assert_eq!(
            told_at_a_pause(&logo(), first, quiet(Some(ms(500)))),
            told(&logo())
        );
        for (waited, pieces, answer) in [
            (first, &["done"][..], Ok(AtPause::Finished)),
            (first, &["Mid", "dle."][..], Ok(AtPause::Middle)),
            (first, &["another"][..], Ok(AtPause::OthersFollow)),
            (first, &["ask"][..], Err("another word")),
            (first, &[][..], Err("nothing written")),
            (then, &["done"][..], Ok(AtPause::Finished)),
            (then, &["Ask", "."][..], Ok(AtPause::SaySomething)),
            (then, &["wait"][..], Ok(AtPause::Middle)),
            (then, &["lamp"][..], Err("another word")),
            (then, &["another"][..], Err("another word")),
        ] {
            let model = Scripted::new(vec![Turn::says(pieces)]);
            let said = finished(
                &*model,
                AT_A_PAUSE,
                &logo(),
                waited,
                quiet(None),
                Arc::new(|_: &str| {}),
            )
            .await;
            let answer = answer.map_err(|why: &str| NoAnswer(why.into()));
            assert_eq!(said, answer, "{pieces:?}");
            assert!(said.err().is_none_or(|why| why.in_reach()), "{pieces:?}");
            let asked = &model.asked()[0];
            let (question, silence) = match waited {
                [] => (AT_A_PAUSE, ""),
                _ => (AT_A_LONGER_PAUSE, silence),
            };
            assert_eq!(asked.system, question.trim_end());
            assert_eq!(asked.words, told(&logo()) + silence);
            assert!(asked.tools.is_empty());
        }
        // How they sounded stands behind the line at the first look, word for word as it was counted (`and_its_sound.py`), and
        // no more once the silence itself is told.
        let sounded = Heard {
            sounded_finished: Some(12),
            ..logo()
        };
        assert_eq!(
            told_at_a_pause(&sounded, first, quiet(None)),
            told(&logo())
                + "\nHow they sounded as they stopped, by the melody of their voice alone and not by the words: \
                   12 of 100 that they had finished."
        );
        assert_eq!(told(&sounded), told(&logo()));
        assert_eq!(
            told_at_a_pause(&sounded, then, quiet(None)),
            told(&logo()) + silence
        );
        // Once it has said "middle", the first question is asked afresh beside the other, word for word as it was counted
        // (`asked_afresh.py`): a "done" of either ends the line, and nothing else of it does.
        for (as_told, afresh, answer) in [
            ("wait", "done", Ok(AtPause::Finished)),
            ("wait", "middle", Ok(AtPause::Middle)),
            ("wait", "another", Ok(AtPause::Middle)),
            ("wait", "hm", Ok(AtPause::Middle)),
            ("done", "middle", Ok(AtPause::Finished)),
            ("ask", "middle", Ok(AtPause::SaySomething)),
        ] {
            let model = Scripted::new(vec![Turn::says(&[as_told]), Turn::says(&[afresh])]);
            let taken: Taken = Arc::new(|_: &str| {});
            let said = finished_by_now(
                &*model,
                AT_A_PAUSE_YOURS,
                &sounded,
                then,
                quiet(None),
                taken,
            );
            assert_eq!(said.await, answer, "{as_told} {afresh}");
            let asked = model.asked();
            assert_eq!(asked[0].system, AT_A_LONGER_PAUSE.trim_end());
            assert_eq!(asked[0].words, told(&logo()) + silence);
            if let Some(afresh) = asked.get(1) {
                assert_eq!(afresh.system, AT_A_PAUSE_YOURS.trim_end());
                assert_eq!(
                    afresh.words,
                    told_at_a_pause(&sounded, first, quiet(None)) + "\nThen silence, 1.1 s now."
                );
            } else {
                assert_ne!(as_told, "wait");
            }
        }
        // At the first look there is one question. Behind a sound without a word there are two, and the one asked afresh is told both times.
        for (waited, sound, says) in [
            (first, None, &["done"][..]),
            (then, Some(ms(500)), &["wait", "done"][..]),
        ] {
            let model = Scripted::new(says.iter().map(|word| Turn::says(&[*word])).collect());
            let taken: Taken = Arc::new(|_: &str| {});
            let said = finished_by_now(
                &*model,
                AT_A_PAUSE_YOURS,
                &sounded,
                waited,
                quiet(sound),
                taken,
            );
            assert_eq!(said.await, Ok(AtPause::Finished));
            let asked = model.asked();
            assert_eq!(asked.len(), says.len());
            if let Some(afresh) = asked.get(1) {
                assert_eq!(
                    afresh.words,
                    told_at_a_pause(&sounded, first, quiet(None))
                        + "\nThen no word more. That is 1.1 s since their last word now, and 0.5 s since a sound without one."
                );
            }
        }
        // Its word is the answer, though the end of its stream never comes.
        let model = Scripted::new(vec![Turn::says(&["done"]).ending(End::Hang)]);
        let taken: Taken = Arc::new(|_: &str| {});
        let heard = logo();
        let said = finished(&*model, AT_A_PAUSE, &heard, first, quiet(None), taken);
        assert_eq!(said.await, Ok(AtPause::Finished));
    }

    /// The next question tells it what it said itself, word for word as it was counted (`first_words_missing.py`, "true").
    #[tokio::test]
    async fn it_is_told_what_it_said_itself_at_the_pause_before() {
        let ms = Duration::from_millis;
        let quiet = |sound| Quiet {
            word: ms(1_500),
            sound,
            others: Some(ms(500)),
        };
        let waited = [ms(500), ms(900)];
        let model = Scripted::new(vec![Turn::says(&["done"])]);
        let (heard, taken): (_, Taken) = (logo(), Arc::new(|_: &str| {}));
        let said = finished(&*model, AT_A_PAUSE, &heard, &waited, quiet(None), taken);
        assert_eq!(said.await, Ok(AtPause::Finished));
        let asked = &model.asked()[0];
        assert_eq!(
            asked.words,
            told(&heard)
                + "\nThen silence. After 0.5 s you said that somebody else had spoken on after them, and it stayed silent. \
                   After 0.9 s you said middle, and it stayed silent. That is 1.5 s of silence now."
        );
        assert!(asked.system.contains(SAID_OTHERS) && !asked.system.contains(SAID_MIDDLE));
        assert!(AT_A_LONGER_PAUSE.contains(SAID_MIDDLE));
        assert!(
            told_at_a_pause(&heard, &waited, quiet(Some(ms(300)))).contains(
                "After 0.5 s you said that somebody else had spoken on after them, and no word came. After 0.9 s you said middle, and no word came."
            )
        );
    }

    #[tokio::test]
    async fn a_model_that_broke_off_is_out_of_reach() {
        let model = Scripted::new(vec![Turn::says(&[]).ending(End::Failed)]);
        let why = finished(
            &*model,
            AT_A_PAUSE,
            &logo(),
            &[],
            Quiet {
                word: Duration::ZERO,
                sound: None,
                others: None,
            },
            Arc::new(|_: &str| {}),
        )
        .await;
        assert!(!why.unwrap_err().in_reach());
    }

    #[tokio::test]
    async fn the_question_is_the_file_and_it_may_call_nothing() {
        let model = Scripted::new(vec![Turn::says(&["person"])]);
        ask(&*model, &logo()).await.unwrap();
        let asked = &model.asked()[0];
        assert_eq!(asked.system, QUESTION.trim_end());
        assert_eq!(asked.words, told(&logo()));
        assert!(asked.tools.is_empty());
        assert_eq!(asked.messages.len(), 2);
    }
}
