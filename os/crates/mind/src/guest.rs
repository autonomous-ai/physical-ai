//! Whether the lamp's own words fit the moment they are about to be said in: people who talk to each other,
//! or somebody on the phone, aren't broken into for what can wait. The question whom a line was said to
//! ([`crate::for_me`]) has its answer a second after the thinking chose to say something, and the thinking
//! wasn't told of it: of forty lines between two people it put a remark into ten (the test lamp, 26 Dec;
//! #12964). So it is asked here, separately, and checked against the room once the words are there: a
//! model that words a remark and judges at once whether to say it says it.
use crate::for_me::{To, first_word_of, quoted};
use crate::model::{A_WORD, Ask, Piece};
use crate::moment::quiet;
use crate::{Mind, ago, clock, lately};
use pai_msgs::{WorldEventKind, WorldHappened};
use serde::Deserialize;
use serde_json::Value;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Whether that talk of theirs still goes on, by what was said alone. And whether what the lamp means to
/// say can't wait. As one question the model gave up the one for the other: a talk with 26 s of silence in
/// it was over, and a danger was a remark. It was right in 45 of 59 such moments, and in 38 of 40 with
/// two (tests-9674's, 26 Dec).
const GOES_ON: &str = include_str!("guest.md");
const CANT_WAIT: &str = include_str!("guest-wait.md");

/// Beside somebody in need (contract 0.339): whether its words are of a danger in the room, and whether they
/// tell how somebody is or what they said. "Can't it wait?" alone took a secret for as urgent as a fire, 22 of
/// 24 times; the two together were right in 80 of 80 (Bench M2 (b) on #12992, 26 Dec).
const IN_DANGER: &str = include_str!("need-danger.md");
const ABOUT_SOMEBODY: &str = include_str!("need-somebody.md");

/// Whom a line was said to, as the question is told it. None of what no person said.
fn whom(to: Option<To>) -> Option<&'static str> {
    Some(match to {
        Some(To::Person) => "to another person",
        Some(To::Phone) => "on the phone",
        Some(To::Themselves) => "to themselves",
        Some(To::Pet) => "to a pet",
        Some(To::Radio) => "from a radio or a television",
        Some(To::Nobody | To::Own | To::Lamp | To::Stop | To::Wait) => return None,
        None => "nobody knows to whom",
    })
}

type Answer = tokio::sync::mpsc::Receiver<Piece>;

/// Compare the time of the sound, not its changing age in the question.
#[derive(PartialEq)]
struct Talk {
    said: Vec<(u64, &'static str, String)>,
    /// Who is there still ([`still_there`]).
    there: Option<String>,
}

impl Talk {
    fn question(&self, now_us: u64) -> String {
        let mut told = (self.said.iter())
            .map(|(at, whom, words)| {
                let since = Duration::from_micros(now_us.saturating_sub(*at));
                format!("- {}, {whom}: {}", ago(since), quoted(words))
            })
            .collect::<Vec<_>>();
        told.extend(self.there.clone());
        told.join("\n")
    }
}

/// A question already being answered while the lamp finds its words.
pub(crate) struct Checking(Talk, Answer);

/// What was said near the lamp and not to it, by `world`, oldest first, since anybody last spoke to it;
/// `to` knows whom each was said to. None when there is nothing.
fn told(world: &Value, to: impl Fn(&str) -> Option<To>, forgot_us: u64) -> Option<Talk> {
    let list = WorldHappened::deserialize(world.get("happened")?).ok()?;
    let mut lines = Vec::new();
    for entry in list.entries.iter().rev() {
        let Some(heard) = &entry.heard else { continue };
        let said_to = entry.r#ref.as_deref().and_then(&to);
        // A "stop" or a "wait" is said to it too, though it opens no talk.
        let to_it = matches!(said_to, Some(To::Lamp | To::Stop | To::Wait));
        if entry.at_us <= forgot_us
            || to_it
            || lately::said_to_it(entry, heard, &list) == Some(true)
        {
            break;
        }
        let words = heard.words.as_deref().filter(|_| !heard.care);
        let whom = whom(said_to);
        // Until the judge has spoken, nobody says it wasn't to the lamp. It has once the model took it for somebody else's,
        // though it is seen first whether they answer it.
        let judged = said_to.is_some_and(To::for_others)
            || lately::said_to_it(entry, heard, &list).is_some();
        if let (Some(words), Some(whom), true) = (words, whom, judged) {
            lines.push((entry.at_us, whom, words.to_owned()));
        }
    }
    lines.reverse();
    (!lines.is_empty()).then(|| Talk {
        said: lines,
        there: still_there(world),
    })
}

/// Who is there of those who talked, by `world`: silence alone doesn't end a talk. Somebody on the phone listens for
/// minutes, and two people look at something together without a word. None when the eyes don't look, or `world` doesn't
/// say.
fn still_there(world: &Value) -> Option<String> {
    if !world["signals"]["eyes_shut"].is_null() || world["here"]["unwatched"] == true {
        return None;
    }
    if !world["here"]["someone"].as_bool()? {
        return Some("Now nobody is there any more.".to_owned());
    }
    let there = match world["people"].as_array()?.len() {
        // Their head is down, or turned away: the world has them there still.
        0 => return Some("Now somebody is there, out of view just now.".to_owned()),
        1 => "one person is in view".to_owned(),
        n => format!("{n} people are in view"),
    };
    let list = WorldHappened::deserialize(world.get("happened")?).ok()?;
    let entries = || list.entries.iter().rev();
    // A face that turned away and came back has another track: only one more gone than came is somebody who left.
    let since = |kind| {
        let since = entries().take_while(|one| one.heard.is_none());
        since.filter(|one| one.kind == kind).count()
    };
    let gone = match since(WorldEventKind::FaceGone) > since(WorldEventKind::FaceCame) {
        true => "somebody has gone since",
        false => "nobody has gone since",
    };
    Some(format!("Now {there}, and {gone}."))
}

impl Mind {
    /// `line` was said `to` them, as the judge has it.
    pub(crate) fn was_said_to(&self, line: &str, to: To) {
        if let Ok(mut said) = self.said_to.lock() {
            said.retain(|(id, _)| id != line);
            said.push_back((line.to_owned(), to));
            while said.len() > crate::LINES_KEPT {
                said.pop_front();
            }
        }
    }

    /// The words of `line` so far are for others, or are no longer: as `call/pause` tells it (contract 0.389).
    pub(crate) fn words_are_for_others(&self, line: &str, others: bool) {
        if let Ok(mut now) = self.for_others.lock() {
            if others {
                *now = Some(line.to_owned());
            } else {
                now.take_if(|of| of == line);
            }
        }
    }

    /// Whom `line` was said to, as far as that is known: its settled verdict, or else that its words so far are for others.
    pub(crate) fn said_to_by_now(&self, line: &str) -> Option<crate::held::SaidTo> {
        let others = || {
            let now = self.for_others.lock().ok()?;
            (now.as_deref() == Some(line)).then_some(crate::held::SaidTo::Others)
        };
        self.senses.said_to(line).or_else(others)
    }

    fn their_talk(&self, world: &Value) -> Option<Talk> {
        let to = |line: &str| {
            let said = self.said_to.lock().ok()?;
            said.iter().find(|(id, _)| id == line).map(|(_, to)| *to)
        };
        // A talk that was over stays so: what is said to others after it is another.
        let over_us = self.their_talk_over_us.load(Ordering::SeqCst);
        told(world, to, self.senses.forgot_us().max(over_us))
    }

    /// Even a first remark can break into a conversation.
    pub(crate) fn others_talked(&self, world: Option<&Value>) -> bool {
        world.is_some_and(|world| self.their_talk(world).is_some())
    }

    /// This question needs only their lines. Start it alongside the wording.
    pub(crate) fn check_talk(&self, world: Option<&Value>) -> Option<Checking> {
        let talk = self.their_talk(world?)?;
        let said = talk.question(clock::now_us());
        Some(Checking(
            talk,
            self.guest_ask(GOES_ON, format!("Said:\n{said}")),
        ))
    }

    /// Why the lamp's own words must wait. With no talk to weigh, ask nothing.
    pub(crate) async fn guest_quiet(
        &self,
        words: &str,
        until: Instant,
        checking: Option<Checking>,
    ) -> Option<&'static str> {
        let Some(world) = self.world().await else {
            return checking.map(|_| quiet::MODEL);
        };
        let talk = self.their_talk(&world)?;
        let began = Instant::now();
        let told = talk.question(clock::now_us());
        // Somebody may have spoken, or the judge settled whom a line was for.
        // Never use an answer about the earlier talk in that case.
        let answer = match checking {
            Some(Checking(prior, answer)) if prior == talk => answer,
            _ => self.guest_ask(GOES_ON, format!("Said:\n{told}")),
        };
        let means = format!("Said:\n{told}\nThe lamp means to say: {}", quoted(words));
        let (goes_on, cant_wait) = tokio::join!(
            Self::guest_word(answer, until),
            Self::guest_word(self.guest_ask(CANT_WAIT, means), until)
        );
        if goes_on.as_deref() == Some("no")
            && let Some((at_us, ..)) = talk.said.last()
        {
            self.their_talk_over_us.fetch_max(*at_us, Ordering::SeqCst);
        }
        // Only an end to their talk or a warning that cannot wait lets the
        // lamp break in. A missing verdict tells us neither.
        let why = match (goes_on.as_deref(), cant_wait.as_deref()) {
            (Some("no"), _) | (_, Some("yes")) => None,
            (Some("yes"), Some("no")) => Some(quiet::OTHERS_TALK),
            _ => Some(quiet::MODEL),
        };
        let told = |word: &Option<String>| word.clone().unwrap_or_else(|| "not known".into());
        eprintln!(
            "pai-mind: others talked near it: their talk goes on: {}, its own words can't wait: {}: they are {} (asked, {} ms)",
            told(&goes_on),
            told(&cant_wait),
            if why.is_none() { "said" } else { "left unsaid" },
            began.elapsed().as_millis()
        );
        why
    }

    /// Whether the lamp's own `words`, all of them, may be said beside somebody in need: they are of a danger, and
    /// tell nothing of anybody. Without both answers by `until` they are kept, as all else of its own is then.
    pub(crate) async fn fits_beside_somebody_in_need(&self, words: &str, until: Instant) -> bool {
        let means = format!("The lamp means to say: {}", quoted(words));
        let (danger, somebody) = tokio::join!(
            Self::guest_word(self.guest_ask(IN_DANGER, means.clone()), until),
            Self::guest_word(self.guest_ask(ABOUT_SOMEBODY, means), until)
        );
        let fits = danger.as_deref() == Some("yes") && somebody.as_deref() == Some("no");
        eprintln!(
            "pai-mind: beside somebody in need its own words are {}",
            if fits { "a danger's: said" } else { "kept" }
        );
        fits
    }

    fn guest_ask(&self, question: &str, asked: String) -> Answer {
        let ask =
            Ask::line(question.trim_end(), &asked, Vec::new()).of("whether a guest may", A_WORD);
        self.model.ask(ask)
    }

    /// The model's yes or no to one of a guest's two questions, or none by `until`.
    async fn guest_word(answer: Answer, until: Instant) -> Option<String> {
        let word = tokio::time::timeout_at(until.into(), first_word_of(answer)).await;
        match word {
            Ok(Ok(word)) => ["yes", "no"]
                .into_iter()
                .find(|it| word.eq_ignore_ascii_case(it))
                .map(str::to_owned),
            Ok(Err(why)) => {
                eprintln!(
                    "pai-mind: whether its own words fit now isn't known: {}",
                    why.0
                );
                None
            }
            Err(_) => {
                eprintln!("pai-mind: whether its own words fit now wasn't known in time");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;

    fn heard(at_s: u64, line: &str, words: &str, open: Option<bool>) -> Value {
        let mut heard = json!({"words": words, "faced": false});
        if let Some(open) = open {
            heard["called"] = json!({"open": open});
        }
        json!({"kind": "heard", "at_us": at_s * S, "since_us": at_s * S, "n": at_s, "ref": line,
            "heard": heard})
    }

    fn of(entries: Vec<Value>, forgot_s: u64) -> Option<String> {
        let world = json!({"happened": {"n": 99, "entries": entries}});
        let to = |line: &str| {
            let said = [
                ("l-1", To::Phone),
                ("l-2", To::Person),
                ("l-3", To::Nobody),
                ("l-6", To::Stop),
            ];
            said.iter().find(|(id, _)| *id == line).map(|(_, to)| *to)
        };
        told(&world, to, forgot_s * S).map(|talk| talk.question(100 * S))
    }

    /// Silence ends no talk by itself, so the question is told who is there still.
    #[test]
    fn it_is_told_who_is_there_of_those_who_talked() {
        let event = |kind: &str, at_s: u64| json!({"kind": kind, "at_us": at_s * S, "since_us": at_s * S, "n": at_s, "ref": format!("t-{at_s}")});
        let there = |people: usize, since: Vec<Value>| {
            let mut entries = vec![event("face_gone", 5), heard(10, "l-1", "Go on.", None)];
            entries.extend(since);
            let people = vec![json!({"track": "t-9"}); people];
            json!({"happened": {"n": 99, "entries": entries}, "people": people, "here": {"someone": true}})
        };
        let told = |world: &Value| still_there(world);
        let now = |what: &str| Some(format!("Now {what}."));
        // Who went before the last word isn't gone since.
        assert_eq!(
            told(&there(1, vec![])),
            now("one person is in view, and nobody has gone since")
        );
        // A look away and back, as a new face.
        let back = vec![event("face_gone", 20), event("face_came", 22)];
        assert_eq!(
            told(&there(2, back)),
            now("2 people are in view, and nobody has gone since")
        );
        assert_eq!(
            told(&there(1, vec![event("face_gone", 20)])),
            now("one person is in view, and somebody has gone since")
        );
        let down = there(0, vec![event("face_gone", 20)]);
        assert_eq!(told(&down), now("somebody is there, out of view just now"));
        let mut left = there(0, vec![]);
        left["here"]["someone"] = json!(false);
        assert_eq!(told(&left), now("nobody is there any more"));
        // With its eyes shut it knows nothing of it.
        let mut shut = there(1, vec![]);
        shut["signals"] = json!({"eyes_shut": {"since_us": S}});
        assert_eq!(told(&shut), None);
        assert_eq!(told(&json!({})), None);
    }

    #[test]
    fn it_is_told_what_was_not_said_to_it_since_anybody_last_spoke_to_it() {
        let talk = || {
            vec![
                heard(60, "l-0", "good morning", Some(false)),
                heard(70, "l-9", "Hey Lamp, what time is it?", Some(true)),
                heard(80, "l-1", "Say \"when\".", Some(false)),
                // Not settled: whether they answer it is still to be seen.
                heard(90, "l-2", "Is the window open?", None),
                heard(94, "l-3", "Hm hm.", Some(false)),
                heard(96, "l-4", "I think so.", Some(false)),
                heard(98, "l-5", "Can you close it?", None),
            ]
        };
        let told = of(talk(), 0).expect("others talked");
        assert_eq!(
            told,
            "- 20 s ago, on the phone: \"Say 'when'.\"\n\
             - 10 s ago, to another person: \"Is the window open?\"\n\
             - 4 s ago, nobody knows to whom: \"I think so.\""
        );
        // What was before a forget is told to nobody.
        let left = of(talk(), 90).expect("one is newer");
        assert!(
            !left.contains("window") && left.contains("I think so."),
            "{left}"
        );
        assert_eq!(of(talk(), 97), None);
        assert_eq!(of(talk()[..2].to_vec(), 0), None);
        assert_eq!(of(Vec::new(), 0), None);
        // "Stop" was to the lamp: what was said before it is no talk it comes into.
        let mut stopped = talk();
        stopped.push(heard(99, "l-6", "Stop.", Some(false)));
        assert_eq!(of(stopped, 0), None);
    }
}
