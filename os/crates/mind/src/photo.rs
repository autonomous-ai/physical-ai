//! "Shall I remember you?", to somebody whose face was added from a photo (contract 0.300).
//!
//! - `world/state` says beside a person that their face came from a photo, and whether they were asked if
//!   the lamp may keep it. While it does, whatever the lamp answers or says by itself is worded knowing that,
//!   with the name it was added under, which only the eyes have. So it can ask in its own words, however the
//!   thinking put it, and take their yes or no later in the talk too (`keep_photo_face`).
//! - They were asked once they have **heard** it: when the lamp's words end, the model judges by one question
//!   of its own whether the words they heard ask it ([`ASKED`]). Then the eyes are told. Words cut before the
//!   question leave them unasked: the eyes let a face go whose person was asked and left without an answer.
use crate::model::{Ask, Model};
use crate::{Mind, Own, acts};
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

/// Whether somebody in view came from a photo and hasn't said whether they may be kept: whether they were
/// asked, and how long they have been here.
fn in_view(world: Option<&Value>) -> Option<(PhotoAsk, Duration)> {
    let people = world?["people"].as_array()?;
    people.iter().find_map(|one| {
        let asked = serde_json::from_value(one["photo"].clone()).ok()?;
        Some((
            asked,
            Duration::from_secs(one["here_s"].as_u64().unwrap_or(0) + 1),
        ))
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

/// What the lamp said to somebody who came `here` ago, since anybody said anything to it, as far as it was
/// heard: the asks it was said for, and its words. Of a line cut short with nobody to tell how much was
/// heard, none was.
fn heard_last(own: &[Own], here: Duration) -> (Vec<String>, String) {
    let mut last: Vec<&Own> = (own.iter().rev())
        .take_while(|line| !line.theirs && line.ago <= here)
        .filter(|line| line.lamps() && !(line.cut && line.unheard.is_empty()))
        .collect();
    last.reverse();
    let words: Vec<&str> = last.iter().map(|line| line.text.trim()).collect();
    let of = last.iter().flat_map(|line| line.of.clone()).collect();
    (of, words.join(" ").trim().replace('"', "'"))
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

    /// The lamp's words `ask` are over: if they ask somebody whose face came from a photo whether it may
    /// remember them, and that was heard, the eyes are told that they were asked. `judged` is what was
    /// looked at last, and isn't again.
    pub(crate) async fn photo_heard(&self, ask: &str, judged: &mut (Vec<String>, String)) {
        let senses = Arc::clone(&self.senses);
        let read = tokio::task::spawn_blocking(move || (senses.world(), senses.own_lines()));
        let Ok((world, own)) = read.await else {
            return;
        };
        let Some((PhotoAsk::ToAsk, here)) = in_view(world.as_ref()) else {
            return;
        };
        let heard = heard_last(&own, here);
        if heard.1.is_empty() || heard == *judged {
            return;
        }
        *judged = heard;
        if !asks_it(&*self.model, &judged.1).await {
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

/// Reads `robot/outcome` until `stop`, and has `mind` look at each end of the lamp's words.
pub fn serve(
    bus: &pai_bus::Bus,
    mind: &Arc<Mind>,
    runtime: &tokio::runtime::Handle,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    const READ_EVERY: Duration = Duration::from_millis(500);
    let mut ends = crate::outcomes::subscribe(bus)?;
    let mut judged = Default::default();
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
