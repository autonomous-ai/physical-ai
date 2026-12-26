//! "Shall I remember you?", to somebody whose face was added from a photo (contract 0.300).
//!
//! - `world/state` says beside a person that their face came from a photo, and whether they were asked if
//!   the lamp may keep it. While it does, whatever the lamp answers or says by itself is worded knowing that,
//!   with the name it was added under, which only the eyes have. So it can ask in its own words, however the
//!   thinking put it, and take their yes or no later in the talk too (`keep_photo_face`).
//! - They were asked once they have **heard** it: when the lamp's words end, the model judges by one question
//!   of its own whether the words they heard ask it ([`ASKED`]). Then the eyes are told. Words cut before the
//!   question leave them unasked: the eyes let a face go whose person was asked and left without an answer.
//! - **Their yes** is theirs, and to that question: it was the last thing they heard from the lamp, and the
//!   model says by itself that it was asked and that they said yes to it ([`crate::asked_first::is_yes`]).
//!   Else nothing is kept, and the lamp asks. A no needs none of it: letting a face go harms nobody.
use crate::model::{Ask, Model};
use crate::{Answer, Line, Mind, Own, Yes, acts, asked_first};
use pai_msgs::{PhotoAsk, RobotOutcome};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Whether they were asked, by the words they heard.
const ASKED: &str = "Somebody gave a small lamp on a desk a photo of a person, and the lamp may keep their \
face only if they agree. You are given the lamp's words that this person heard: maybe cut short, and maybe \
about other things too. Would someone who heard only those words know that they are asked whether the lamp \
may remember them, or keep their face? Telling them of the photo doesn't ask them yet. Answer with one word: \
yes or no.";

/// What they are asked, as it goes on from "You asked somebody" ([`asked_first::Asked::whether`]).
const WHETHER: &str = "whether you may remember their face, which somebody gave you from a photo";

/// Somebody in view who came from a photo and hasn't said whether they may be kept.
struct FromPhoto {
    asked: PhotoAsk,
    /// How long they have been here.
    here: Duration,
    /// The number of their face.
    face_n: Option<u64>,
    /// Nobody else is in view.
    alone: bool,
}

fn in_view(world: Option<&Value>) -> Option<FromPhoto> {
    let people = world?["people"].as_array()?;
    people.iter().find_map(|one| {
        Some(FromPhoto {
            asked: serde_json::from_value(one["photo"].clone()).ok()?,
            here: Duration::from_secs(one["here_s"].as_u64().unwrap_or(0) + 1),
            face_n: one["face"]["n"].as_u64(),
            alone: people.len() == 1,
        })
    })
}

/// What the talk is told of the person at the lamp, whose face was added as `name`.
fn told(name: &str, asked: PhotoAsk) -> String {
    let name = name.trim().replace('"', "'");
    let whose = format!(
        "Somebody added the face of the person in front of you to you from a photo, as \"{name}\". Whether \
         they are {name}, only the photo says so far, so you don't know them yet."
    );
    let next = match asked {
        PhotoAsk::ToAsk => {
            "They haven't been asked whether you may remember them. When you do ask, tell them of the \
             photo and the name, and ask."
        }
        PhotoAsk::Asked => "You asked them whether you may remember them, and they haven't said.",
    };
    format!(
        "\n\n(For you to know: {whose} {next} When they say yes or no to that, call {} before you say \
         anything.)",
        acts::KEEP_PHOTO_FACE
    )
}

/// The last talk of the lamp's that somebody who came `here` ago heard, as far as they did, but for what
/// it says to the lines `answering`. Empty when nobody can tell how much of it was heard.
fn last_heard(own: &[Own], here: Duration, answering: &[&str]) -> String {
    let none_heard = |one: &Own| one.text.trim().is_empty();
    let of_this = |one: &Own| one.of.iter().any(|of| answering.contains(&of.as_str()));
    let mut talks = (own.iter().rev())
        .filter(|one| one.lamps() && !none_heard(one) && !of_this(one))
        .peekable();
    let Some(last) = talks.peek().copied() else {
        return String::new();
    };
    let mut talk: Vec<&Own> = talks
        .take_while(|one| std::ptr::eq(*one, last) || one.of.iter().any(|of| last.of.contains(of)))
        .collect();
    if (talk.iter()).any(|one| one.ago > here || (one.cut && one.unheard.is_empty())) {
        return String::new();
    }
    talk.reverse();
    let words: Vec<&str> = talk.iter().map(|one| one.text.trim()).collect();
    words.join(" ").replace('"', "'")
}

/// Whether somebody who heard `words` was asked. With no clear yes they weren't.
async fn asks_it(model: &dyn Model, words: &str) -> bool {
    let ask = Ask::line(ASKED, &format!("They heard: \"{words}\""), Vec::new());
    match crate::for_me::one_word(model, ask).await {
        Ok(word) => word.eq_ignore_ascii_case("yes"),
        Err(why) => {
            eprintln!(
                "pai-mind: whether the lamp asked about the face from a photo isn't known: {}",
                why.0
            );
            false
        }
    }
}

impl Mind {
    /// What the talk `id` is told of somebody in view whose face came from a photo; empty with nobody, or
    /// when the eyes don't say who as fast as memory has to.
    pub(crate) async fn photo_note(&self, id: &str, world: Option<&Value>) -> String {
        if in_view(world).is_none() {
            return String::new();
        }
        let (actors, ask) = (Arc::clone(&self.actors), format!("{id}-photo"));
        let here = tokio::task::spawn_blocking(move || {
            actors.ask(acts::EYES_WHO, &ask, &json!({"photo_here": true}))
        });
        let said = match tokio::time::timeout(crate::RECALL_WITHIN, here).await {
            Ok(Ok(Ok(said))) => said,
            _ => {
                eprintln!("pai-mind: {id}: the eyes didn't say whose face came from a photo");
                return String::new();
            }
        };
        let asked = match said["asked"] == true {
            true => PhotoAsk::Asked,
            false => PhotoAsk::ToAsk,
        };
        (said["photo_here"].as_str()).map_or_else(String::new, |name| told(name, asked))
    }

    /// Whether the person from the photo said yes in `line` to being remembered. Else what the model is
    /// told in place of it.
    pub(crate) async fn photo_yes(&self, line: &Line, turn: u64, answer: &Answer) -> (Yes, Value) {
        let senses = Arc::clone(&self.senses);
        let read = tokio::task::spawn_blocking(move || (senses.world(), senses.own_lines()));
        let (world, own) = read.await.unwrap_or_default();
        // With nobody such there, `pai-act` says so.
        let Some(one) = in_view(world.as_ref()) else {
            return (Yes::Said, Value::Null);
        };
        let theirs = |by: &crate::Sayer| match by.face {
            Some(_) => by.face_n.is_some() && by.face_n == one.face_n,
            // Nobody saw who said it: with one person there it was them.
            None => one.alone,
        };
        let words: Vec<String> = crate::by_speaker(line, world.as_ref())
            .into_iter()
            .filter(|(by, _)| theirs(by))
            .map(|(_, words)| words)
            .collect();
        if words.is_empty() {
            return (Yes::AskFirst, not_theirs());
        }
        let answering: Vec<&str> = (line.earlier.iter().map(|one| one.line.as_str()))
            .chain([line.line.as_str()])
            .collect();
        let question = last_heard(&own, one.here, &answering);
        let ask_first = || (Yes::AskFirst, asked_first::ask_first(WHETHER));
        if question.is_empty() {
            return ask_first();
        }
        let asked = asked_first::Asked {
            function: acts::KEEP_PHOTO_FACE.to_owned(),
            whether: WHETHER.to_owned(),
            person: None,
            line: line.line.clone(),
            at_us: 0,
            said: true,
            question,
        };
        let said = words.join("\n");
        let (asks, yes) = tokio::join!(
            asks_it(&*self.model, &asked.question),
            asked_first::is_yes(&*self.model, &asked, &said)
        );
        if !(asks && yes) {
            return ask_first();
        }
        match self.nothing_since(turn, answer) {
            true => (Yes::Said, Value::Null),
            false => (Yes::Cut, acts::not_taken(crate::rules::why::CUT)),
        }
    }

    /// The lamp's words `ask` are over: if they ask somebody whose face came from a photo whether it may
    /// remember them, and that was heard, the eyes are told that they were asked. `judged` is what was
    /// looked at last, and isn't again.
    pub(crate) async fn photo_heard(&self, ask: &str, judged: &mut String) {
        let senses = Arc::clone(&self.senses);
        let read = tokio::task::spawn_blocking(move || (senses.world(), senses.own_lines()));
        let Ok((world, own)) = read.await else {
            return;
        };
        let one = in_view(world.as_ref()).filter(|one| one.asked == PhotoAsk::ToAsk);
        let Some(one) = one else {
            return;
        };
        let heard = last_heard(&own, one.here, &[]);
        if heard.is_empty() || heard == *judged {
            return;
        }
        *judged = heard;
        if !asks_it(&*self.model, judged).await {
            return;
        }
        let (actors, id) = (Arc::clone(&self.actors), format!("{ask}-photo-asked"));
        let told = tokio::task::spawn_blocking(move || {
            let here = actors.ask(
                acts::EYES_WHO,
                &format!("{id}-who"),
                &json!({"photo_here": true}),
            )?;
            let Some(name) = here["photo_here"].as_str() else {
                return Err("nobody".to_owned());
            };
            actors.ask(acts::EYES_WHO, &id, &json!({"photo_asked": name}))
        });
        if !matches!(told.await, Ok(Ok(said)) if said["asked"] == true) {
            eprintln!(
                "pai-mind: {ask}: the eyes didn't take it that they were asked about the photo"
            );
        }
    }
}

/// What the model is told when it wasn't the person from the photo who said it, by all the lamp knows.
fn not_theirs() -> Value {
    json!({"ok": false, "why": "not_theirs",
        "next": "Nothing is kept. Only the person from the photo can say that, and you can't tell that it was \
                 them. Ask them to look at you and tell you themselves."})
}

/// Reads `robot/outcome` until `stop`, and has `mind` look at each end of the lamp's words.
pub fn serve(
    bus: &pai_bus::Bus,
    mind: &Arc<Mind>,
    runtime: &tokio::runtime::Handle,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    const READ_EVERY: Duration = Duration::from_millis(500);
    let mut ends = crate::outcomes::subscribe(bus)?;
    let mut judged = String::new();
    // The newest end, looked at once more when all is read: its words may be told after it.
    let mut newest = None;
    while !stop.load(Ordering::SeqCst) {
        match ends.recv(READ_EVERY) {
            Ok(Some(message)) => {
                let end = message.parse::<RobotOutcome>().ok();
                if let Some(end) =
                    end.filter(|end| end.check().is_ok() && end.who == pai_msgs::Actor::Voice)
                {
                    runtime.block_on(mind.photo_heard(&end.ask, &mut judged));
                    newest = Some(end.ask);
                }
            }
            Ok(None) => {
                if let Some(ask) = newest.take() {
                    runtime.block_on(mind.photo_heard(&ask, &mut judged));
                }
            }
            Err(error) => {
                eprintln!("pai-mind: robot/outcome: {error}");
                std::thread::sleep(READ_EVERY);
            }
        }
    }
    Ok(())
}
