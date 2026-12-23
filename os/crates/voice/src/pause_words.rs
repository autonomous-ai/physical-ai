//! "Wait" over the lamp's answer pauses it, and "go on" goes on with it
//! (the brain v3 plan's piece F, #12464): a person who says "wait" has not
//! had enough of the answer, as one who says "stop" has.
//!
//! A pause comes two ways. `pai-call` judges a line one (`call/verdict`'s
//! `kind: "pause"`, contract 0.56) and the coordinator cuts the speech at
//! once ([`PauseIn`]). And, as its backup, the words themselves, once they
//! are read ([`only_a_pause`]). Either way nothing is said back, and the
//! second route keeps the answer's unheard rest ([`KEPT_FOR`]) until
//! [`only_go_on`] says to go on with it, another line is answered, or a mute
//! or the privacy slide lets it go.
use std::{io, path::Path, time::Duration};

use pai_bus::Bus;
use pai_msgs::{CallKind, CallVerdict};

/// The longest a cut answer's rest is kept to be gone on with.
pub const KEPT_FOR: Duration = Duration::from_secs(10 * 60);
/// A verdict older than this when read is not acted on: `call/verdict` is
/// kept, so a voice that starts late reads an old one.
const FRESH_US: u64 = 1_000_000;
/// How often the bus is looked at.
const LOOK_EVERY_US: u64 = 20_000;
/// The reader's name on the bus.
const SUBSCRIBER: &str = "voice_pause";

/// Stop words that end an answer rather than hold it.
const ENDS: &[&str] = &["stop", "enough", "quiet", "hush", "shush"];
/// Words that go on with an answer, each a whole phrase.
const GO_ON: &[&[&str]] = &[
    &["go", "on"],
    &["continue"],
    &["carry", "on"],
    &["keep", "going"],
    &["resume"],
];
/// Words said with one that ask nothing more.
const WITH_GO_ON: &[&str] = &[
    "okay", "ok", "yes", "yeah", "alright", "right", "so", "now", "and", "please", "hey", "hi",
    "lamp", "lamb", "you", "can",
];

/// Whether `text` only tells the lamp to wait: a bare stop by the one list
/// ([`crate::wait_words::only_a_stop`]) with none of the words that end the
/// answer. "Wait.", "Hold on a second.", "Hang on, Lamp." and "Pause."
pub fn only_a_pause(text: &str) -> bool {
    crate::wait_words::only_a_stop(text)
        && !crate::not_speech::plain_words(text)
            .iter()
            .any(|word| ENDS.contains(&word.as_str()))
}

/// Whether `text` only tells the lamp to go on: one of [`GO_ON`], and every
/// other word one of [`WITH_GO_ON`]. "Go on.", "Okay, continue please.";
/// never "Go on holiday where?" or "Don't go on.".
pub fn only_go_on(text: &str) -> bool {
    if text.trim_end().ends_with(['?', '？']) {
        return false;
    }
    let words = crate::not_speech::plain_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    GO_ON.iter().any(|phrase| {
        words
            .windows(phrase.len())
            .position(|said| said == *phrase)
            .is_some_and(|at| {
                words[..at]
                    .iter()
                    .chain(&words[at + phrase.len()..])
                    .all(|word| WITH_GO_ON.contains(word))
            })
    })
}

/// `call/verdict`, read for a pause.
pub struct PauseIn {
    verdicts: pai_bus::Subscriber,
    looked_at_us: Option<u64>,
    /// When the pause last taken was said: each is acted on once.
    taken_at_us: u64,
}

impl PauseIn {
    pub fn on(root: &Path) -> io::Result<Self> {
        let bus = Bus::new(root)?;
        #[cfg(target_os = "linux")]
        let verdicts = bus.subscribe_from(
            CallVerdict::TOPIC,
            SUBSCRIBER,
            CallVerdict::TYPE,
            CallVerdict::WRITERS,
        )?;
        // Off Linux no sender is named, so a writer list would take nothing.
        #[cfg(not(target_os = "linux"))]
        let verdicts = bus.subscribe_typed(CallVerdict::TOPIC, SUBSCRIBER, CallVerdict::TYPE)?;
        Ok(Self {
            verdicts,
            looked_at_us: None,
            taken_at_us: 0,
        })
    }

    /// The reader, if the bus is switched on and can be used; without it the
    /// words alone pause.
    pub fn from_environment() -> Option<Self> {
        if pai_env::var(crate::bus_out::ENVIRONMENT).ok().as_deref() != Some("on") {
            return None;
        }
        let root = pai_env::var_os(pai_bus::ROOT_VARIABLE)
            .filter(|root| !root.is_empty())
            .unwrap_or_else(|| pai_bus::DEFAULT_ROOT.into());
        Self::on(Path::new(&root))
            .inspect_err(|error| {
                eprintln!("pai-voice: a pause is not taken from the bus: {error}");
            })
            .ok()
    }

    /// Whether a new pause came, said within [`FRESH_US`] of `now_us`. Never
    /// waits, and looks at the bus at most every 20 ms.
    pub fn asked(&mut self, now_us: u64) -> bool {
        if self
            .looked_at_us
            .is_some_and(|at| now_us.saturating_sub(at) < LOOK_EVERY_US)
        {
            return false;
        }
        self.looked_at_us = Some(now_us);
        let mut asked = false;
        for _ in 0..8 {
            let Ok(Some(message)) = self.verdicts.recv(Duration::ZERO) else {
                break;
            };
            if let Ok(verdict) = message.parse::<CallVerdict>()
                && verdict.kind == Some(CallKind::Pause)
                && verdict.at_us > self.taken_at_us
                && now_us.saturating_sub(verdict.at_us) < FRESH_US
            {
                self.taken_at_us = verdict.at_us;
                asked = true;
            }
        }
        asked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_pauses_and_a_stop_does_not() {
        for said in [
            "Wait.",
            "Wait a sec.",
            "Hold on.",
            "Hold on a second, Lamp.",
            "Okay, hang on.",
            "Pause.",
        ] {
            assert!(only_a_pause(said), "{said}");
        }
        for said in [
            "Stop.",
            "Wait, stop.",
            "Okay, that is enough.",
            "Hush.",
            "Wait, what about tomorrow?",
            "Hold on, is that it",
            "Go on.",
            "",
        ] {
            assert!(!only_a_pause(said), "{said}");
        }
    }

    #[test]
    fn a_go_on_is_that_and_nothing_more() {
        for said in [
            "Go on.",
            "Okay, go on.",
            "Continue, please.",
            "Hey Lamp, carry on.",
            "You can keep going now.",
        ] {
            assert!(only_go_on(said), "{said}");
        }
        for said in [
            "Go on holiday where",
            "Don't go on.",
            "Go on?",
            "Continue with the second lamp.",
            "Go ahead.",
            "On.",
            "",
        ] {
            assert!(!only_go_on(said), "{said}");
        }
    }

    /// A pause is acted on once, only while it is new, and no other kind is.
    #[test]
    fn a_pause_on_the_bus_is_taken_once_while_fresh() {
        let root = Path::new("/tmp").join(format!("vp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut pauses = PauseIn::on(&root).unwrap();
        let mut call = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
            .unwrap();
        let mut said = |at_us: u64, kind: Option<CallKind>| {
            let verdict = CallVerdict {
                line: "line-1".into(),
                called: pai_msgs::Called {
                    open: true,
                    why: Some(pai_msgs::CalledWhy::Window),
                },
                score: None,
                waited_ms: 0,
                at_us,
                kind,
            };
            call.publish_json(at_us, &verdict).unwrap();
        };
        assert!(!pauses.asked(1_000_000), "none said");
        said(2_000_000, Some(CallKind::Stop));
        said(2_000_001, Some(CallKind::Start));
        said(2_000_002, None);
        assert!(!pauses.asked(2_100_000), "no pause among them");
        said(3_000_000, Some(CallKind::Pause));
        assert!(pauses.asked(3_050_000));
        said(3_000_000, Some(CallKind::Pause));
        assert!(!pauses.asked(3_100_000), "the same one said again");
        said(4_000_000, Some(CallKind::Pause));
        assert!(!pauses.asked(5_000_000), "a second old");
        let _ = std::fs::remove_dir_all(&root);
    }
}
