//! The lamp's own written notes for a look and an ask again, and whether
//! someone is at the lamp.
//!
//! The lamp's hello to someone who comes back to the desk is the Welcome
//! back skill's alone (`skills/welcome-back`, said through the say
//! service): the voice's own hello, built here once, is gone (#2825), so
//! one arrival can never get two. What stays here is [`Presence`]: the eyes
//! say the near face's size on `eyes/near` after each look that finds one
//! (#10152: once a file the eyes kept), and from it the voice knows someone is at the lamp, for a reminder
//! or news that waits for a person, and how familiar the eyes say that person
//! is (#1670), told with a skill's note ([`crate::person::at_the_lamp`]).
use pai_bus::{Bus, Message};
use pai_msgs::{FamiliarLevel, HumanFamiliar};

/// The written turn that asks again when what was heard in a conversation
/// made no sense in it (#926): another script, or a number alone. On
/// lamp-4ace (09:42) the model took a softer note as its cue to go on with
/// the story it had been cut off in, so this one says that is over.
pub const ASK_AGAIN_NOTE: &str = "(The person just cut in and you could not make out what they said: it was misheard. What you were saying before is over: do not go on with it, do not finish it, do not sum it up, and do not answer what was misheard. Say only one word, in the language of the conversation, as a question: \"Sorry?\" Then stop and listen.)";

const THERE_FOR_US: u64 = 3_000_000;
/// How long a face must stay gone before it counts as having left
/// ([`Presence::left_since`]): a lost frame or two is no leaving.
const LEFT_FOR_US: u64 = 1_000_000;
/// `eyes/near` is read this often.
const READ_EVERY_US: u64 = 250_000;
/// A face smaller than this share of the picture's height is across the
/// room. People at the lamp were 0.12 to 0.27 on lamp-4ace.
const NEAR: f32 = 0.14;

/// Whether someone is at the lamp, from `eyes/near`.
pub struct Presence {
    /// The bus `eyes/near` is read on: none, and nobody is ever known to be
    /// at the lamp from the eyes.
    eyes: Option<Bus>,
    read_us: u64,
    /// Whether the eyes have a near face, or `None` while `eyes/near` is
    /// unsaid or run out (the eyes not running, the camera shut): not known.
    near: Option<bool>,
    /// Since when someone has been there without a break.
    there_since: Option<u64>,
    /// The face that was there and left, seen leaving by fresh eyes: since
    /// when it had been there, and since when it has been gone without a
    /// break.
    gone: Option<(u64, u64)>,
    /// The bus the eyes' `humans/familiar` is read from, and how familiar the
    /// remembered person at the lamp is by it (#1670): none without a fresh level.
    familiar_from: Option<Bus>,
    familiar: Option<FamiliarLevel>,
}

/// How familiar the eyes say the remembered person at the lamp is (#1670,
/// `humans/familiar`): only from source `eyes` and unexpired (5 s); else `None`.
pub fn familiar_in(message: Option<Message>) -> Option<FamiliarLevel> {
    message
        .filter(|message| !message.expired && message.header.source == "eyes")?
        .parse::<HumanFamiliar>()
        .ok()?
        .level
}

impl Presence {
    /// On the bus the environment names: none without one.
    pub fn from_environment() -> Option<Self> {
        let eyes = Bus::from_environment().ok()?;
        Some(Self {
            // How familiar the person at the lamp is, as the eyes say it
            // (#1670), from the same bus.
            familiar_from: Bus::from_environment().ok(),
            ..Self::new(Some(eyes))
        })
    }

    fn new(eyes: Option<Bus>) -> Self {
        Self {
            eyes,
            read_us: 0,
            near: None,
            there_since: None,
            gone: None,
            familiar_from: None,
            familiar: None,
        }
    }

    /// How familiar the remembered person at the lamp is, as the eyes last said
    /// (#1670), for a skill's note while someone is here.
    pub fn familiar(&self) -> Option<FamiliarLevel> {
        self.familiar
    }

    /// Whether the eyes have a near face now, from `eyes/near`; `None` while
    /// it is unsaid or run out.
    fn near_now(&mut self, now_us: u64) -> Option<bool> {
        if now_us.saturating_sub(self.read_us) < READ_EVERY_US {
            return self.near;
        }
        self.read_us = now_us;
        if let Some(bus) = self.familiar_from.as_ref() {
            self.familiar = familiar_in(bus.latest(HumanFamiliar::TOPIC).ok().flatten());
        }
        self.near = self.eyes.as_ref().and_then(|bus| {
            let said = bus.latest(pai_msgs::EyesNear::TOPIC).ok().flatten();
            pai_msgs::EyesNear::size_in(said.as_ref()).map(|size| size >= NEAR)
        });
        self.near
    }

    /// Call every tick: takes in whether someone is there.
    pub fn watch(&mut self, now_us: u64) {
        let near = self.near_now(now_us);
        self.note(near, now_us);
    }

    /// Takes in whether a near face is there, `None` when not known: no one
    /// counts as there then, and no face as having left, since the eyes
    /// didn't see it go (a stale file is the eyes stopped, not a person
    /// turning away).
    fn note(&mut self, near: Option<bool>, now_us: u64) {
        match near {
            Some(true) => {
                self.there_since.get_or_insert(now_us);
                self.gone = None;
            }
            Some(false) => {
                if let Some(there) = self.there_since.take() {
                    self.gone = Some((there, now_us));
                }
            }
            None => {
                self.there_since = None;
                self.gone = None;
            }
        }
    }

    /// Whether the face at the lamp at `since_us` left its view after, as
    /// the eyes saw, and has stayed gone [`LEFT_FOR_US`] by `now_us`: a note
    /// that may end unsaid is let go then (#6543,
    /// [`crate::say::moment_passed`]). Nobody there when it was asked, a
    /// face that came only after, or eyes gone stale is no leaving.
    pub fn left_since(&self, since_us: u64, now_us: u64) -> bool {
        self.gone.is_some_and(|(there, gone)| {
            there <= since_us && gone >= since_us && now_us.saturating_sub(gone) >= LEFT_FOR_US
        })
    }

    /// Whether someone has been at the lamp for a moment now.
    pub fn present(&self, now_us: u64) -> bool {
        self.there_since
            .is_some_and(|since| now_us.saturating_sub(since) >= THERE_FOR_US)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::PathBuf, time::Duration};

    const S: u64 = 1_000_000;

    /// #2825: the hello on an arrival is Welcome back's alone. Fails if the
    /// voice grows a hello of its own again, which could speak to the same
    /// arrival as the skill, or if the skill stops greeting.
    #[test]
    fn only_welcome_back_says_hello_on_an_arrival() {
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // Built from pieces, so this test's own text is not what it finds.
        let own_hello = [
            ["lamp_speaks", "_first"].concat(),
            ["has just come ", "and sat down"].concat(),
            ["PAI_SPEAK", "_FIRST"].concat(),
            ["PAI_HELLO", "_ASKS_POLICY"].concat(),
        ];
        let mut folders = vec![crate_dir.join("src")];
        let mut read = 0;
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    read += 1;
                    for needle in &own_hello {
                        assert!(
                            !text.contains(needle.as_str()),
                            "{} has a hello of the voice's own ({needle})",
                            path.display()
                        );
                    }
                }
            }
        }
        assert!(read > 100, "the voice's sources were read: {read}");
        // And the skill greets: a face appearing after five minutes away,
        // the Policy asked, said through the voice by a note.
        let skill =
            std::fs::read_to_string(crate_dir.join("../../../skills/welcome-back/skill.toml"))
                .unwrap();
        for line in [
            "topic = \"humans/faces/tracked\"",
            "when = \"appears\"",
            "absent_for = \"5m\"",
            "cooldown = \"20m\"",
            "who = true",
            "policy = \"hello\"",
            "say = ",
        ] {
            assert!(skill.contains(line), "welcome-back lacks {line}");
        }
    }

    #[test]
    fn someone_is_present_after_three_seconds_and_gone_at_once() {
        let mut presence = Presence::new(None);
        presence.note(Some(true), S);
        assert!(!presence.present(3 * S));
        assert!(presence.present(4 * S));
        presence.note(Some(true), 4 * S);
        assert!(presence.present(4 * S), "still the same sitting");
        presence.note(Some(false), 5 * S);
        assert!(!presence.present(5 * S));
    }

    /// #6543: a face that was there and left after a note was asked, and
    /// stayed gone a second, has left since then; a lost frame, a face
    /// gone before the ask, a face that came only after it, eyes gone stale,
    /// or nobody there at all has not.
    #[test]
    fn a_face_left_since_an_ask_only_once_gone_a_second() {
        let mut presence = Presence::new(None);
        presence.note(Some(false), S);
        assert!(!presence.left_since(0, 10 * S), "nobody was there");
        presence.note(Some(true), 2 * S);
        presence.note(Some(false), 5 * S);
        assert!(
            !presence.left_since(4 * S, 5 * S + S / 2),
            "gone half a second"
        );
        assert!(presence.left_since(4 * S, 6 * S));
        assert!(!presence.left_since(6 * S, 7 * S), "gone before the ask");
        presence.note(Some(false), 6 * S);
        assert!(presence.left_since(4 * S, 6 * S), "still gone since 5 s");
        presence.note(Some(true), 7 * S);
        assert!(!presence.left_since(4 * S, 9 * S), "back again");
        presence.note(Some(false), 9 * S);
        assert!(
            !presence.left_since(6 * S + S / 2, 11 * S),
            "came only after the ask"
        );
        presence.note(Some(true), 12 * S);
        presence.note(Some(false), 14 * S);
        assert!(presence.left_since(13 * S, 15 * S));
        presence.note(None, 15 * S);
        assert!(
            !presence.left_since(13 * S, 16 * S),
            "the eyes went stale: not seen leaving"
        );
        presence.note(Some(true), 17 * S);
        presence.note(None, 18 * S);
        assert!(!presence.present(21 * S), "nobody known there while stale");
    }

    /// #1670: the familiar level is read from source `eyes` only, while it
    /// holds.
    #[test]
    fn the_familiar_level_is_read_from_the_eyes_only() {
        let (bus, root) = bus("familiar");
        let latest = || bus.latest(HumanFamiliar::TOPIC).unwrap();
        assert_eq!(familiar_in(latest()), None);
        let close = HumanFamiliar {
            level: Some(FamiliarLevel::Close),
        };
        let mut eyes = bus
            .publisher_declared(HumanFamiliar::TOPIC, &HumanFamiliar::declaration(), "eyes")
            .unwrap();
        eyes.publish_json(1, &close).unwrap();
        assert_eq!(familiar_in(latest()), Some(FamiliarLevel::Close));
        let mut old = latest().unwrap();
        old.expired = true;
        assert_eq!(familiar_in(Some(old)), None);
        bus.publisher_declared(
            HumanFamiliar::TOPIC,
            &HumanFamiliar::declaration(),
            "replay",
        )
        .unwrap()
        .publish_json(2, &close)
        .unwrap();
        assert_eq!(familiar_in(latest()), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    fn bus(name: &str) -> (Bus, PathBuf) {
        let root = PathBuf::from(format!("/tmp/lvh-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        (
            Bus::new(&root)
                .unwrap()
                .rescan_every(Duration::from_millis(20)),
            root,
        )
    }

    /// #10152: `eyes/near` (once the eyes' file): a near face counts, read at most
    /// four times a second; a far one doesn't; unsaid is not known.
    #[test]
    fn the_eyes_near_face_counts_only_when_said_and_near() {
        let (bus, root) = bus("near");
        let mut out = bus
            .publisher_declared(
                pai_msgs::EyesNear::TOPIC,
                &pai_msgs::EyesNear::declaration(),
                "eyes",
            )
            .unwrap();
        let mut say = |size: f32| {
            out.publish_json(1, &pai_msgs::EyesNear { size }).unwrap();
        };
        let mut arrival = Presence::new(Some(Bus::new(&root).unwrap()));
        assert_eq!(arrival.near_now(S), None, "nothing said: not known");
        say(0.21);
        assert_eq!(
            arrival.near_now(S + 1),
            None,
            "read at most four times a second"
        );
        assert_eq!(arrival.near_now(2 * S), Some(true));
        say(0.09);
        assert_eq!(
            arrival.near_now(3 * S),
            Some(false),
            "a face across the room"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
