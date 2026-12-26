//! The eyes' stand-in for who is in view (`humans/faces/tracked`). No face
//! model runs in v1: the count is the number in `DIR/people` (a viewer's
//! button, a test, or a person editing it), one if the file is absent, said
//! several times a second as the eyes do, so that the room counts as seen.
//!
//! It also says `room/presence` as pai-eyes does on a lamp (#7301,
//! docs/presence.md, `eyes/src/away.rs`): someone while the file says one or
//! more, and for `RoomPresence::SOMEONE_WITHIN_S` after. Who is only heard,
//! `pai-world` adds.
//!
//! It also says `eyes/near` as pai-eyes does on a lamp (`eyes/src/kept.rs`
//! `Presence`, #10152: once a file): the near face's height as a share of the
//! picture's, said while someone is in view, and nothing while nobody is (the
//! last word runs out in 1.5 s). The real voice reads it to know someone is
//! at the lamp.
use crate::faces::Eyes;
use pai_bus::{Bus, Publisher};
use pai_msgs::{EyesNear, Face, Faces, RoomPresence, SeenBy};
use std::{io, path::Path};

/// The size the stand-in's face is said at: its height in the picture (`Face` `ymin` 0.2 to `ymax` 0.8), near by the voice's
/// rule (`speak_up.rs` `NEAR`, 0.14).
const FACE_SIZE: f32 = 0.6;

pub struct People {
    faces: Publisher,
    file: std::path::PathBuf,
    presence: Publisher,
    /// When the stand-in began looking, and when someone was last in view, by this boot's monotonic clock (us).
    began_us: u64,
    last: Option<u64>,
    said: Option<(u64, bool)>,
    /// `eyes/near`, said while someone is in view.
    near: Publisher,
    /// With `--faces` (faces.rs): the real eyes. Without it the stand-in says what it always did.
    real: Option<Real>,
    virtual_speaker: Option<crate::scene::VirtualSpeaker>,
}

struct Real {
    eyes: Eyes,
    /// Whether there is a camera's picture now: without one the stand-in says who is there.
    live: fn() -> bool,
}

impl People {
    pub fn on(bus: &Bus, dir: &Path) -> io::Result<People> {
        let mut presence =
            bus.publisher_declared(RoomPresence::TOPIC, &RoomPresence::declaration(), "eyes")?;
        presence.expires_after(Some(RoomPresence::LASTS));
        Ok(People {
            faces: bus.publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")?,
            file: dir.join("people"),
            presence,
            began_us: pai_ipc::monotonic_us(),
            last: None,
            said: None,
            near: bus.publisher_declared(EyesNear::TOPIC, &EyesNear::declaration(), "eyes")?,
            real: None,
            virtual_speaker: crate::scene::VirtualSpeaker::on(bus, dir)?,
        })
    }

    /// Faces from the real eyes in place of the fixed stand-in (`--faces`, `--full`) while `live` says there is a picture.
    pub fn seeing(mut self, eyes: Eyes, live: fn() -> bool) -> People {
        self.real = Some(Real { eyes, live });
        self
    }

    /// Says `room/presence` once a second, and at once when someone comes or goes.
    pub fn say_presence(&mut self) -> io::Result<()> {
        let now_us = pai_ipc::monotonic_us();
        if self.count() > 0 {
            self.last = Some(now_us);
        }
        let value = presence_at(now_us, self.began_us, self.last);
        let due = self.said.is_none_or(|(at_us, someone)| {
            someone != value.someone
                || now_us.saturating_sub(at_us) >= RoomPresence::EVERY.as_micros() as u64
        });
        if !due {
            return Ok(());
        }
        self.presence.publish_json(now_us, &value)?;
        self.said = Some((now_us, value.someone));
        Ok(())
    }

    /// The count now, from the file.
    pub fn count(&self) -> usize {
        if let Some(real) = self.real.as_ref().filter(|real| (real.live)()) {
            return real.eyes.latest().map_or(0, |look| look.faces.faces.len());
        }
        std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|text| text.trim().parse().ok())
            .unwrap_or(1)
            .min(8)
    }

    /// Says who is in view, once, and `eyes/near` while someone is (it runs out 1.5 s after the last, as on a lamp).
    pub fn say(&mut self) -> io::Result<()> {
        // Asked once, so that one turn is the eyes' or the stand-in's throughout.
        let eyes_decide = self.real.as_ref().is_some_and(|real| (real.live)());
        let look = self
            .real
            .as_ref()
            .filter(|_| eyes_decide)
            .and_then(|real| real.eyes.latest());
        let count = if eyes_decide {
            look.as_ref().map_or(0, |look| look.faces.faces.len())
        } else {
            self.count()
        };
        if count > 0 {
            let size = look.as_ref().map_or(FACE_SIZE, |look| look.near);
            self.near
                .publish_json(pai_ipc::monotonic_us(), &EyesNear { size })?;
        }
        if let Some(look) = look.as_ref() {
            self.faces
                .publish_json(pai_ipc::monotonic_us(), &look.faces)?;
            return Ok(());
        }
        if eyes_decide {
            // The eyes see nobody: an empty list, as the stand-in's no-one.
            self.faces
                .publish_json(pai_ipc::monotonic_us(), &Faces { faces: Vec::new() })?;
            return Ok(());
        }
        let mut speaking = self
            .virtual_speaker
            .as_mut()
            .map(|speaker| speaker.look(count == 1));
        let faces = (0..count)
            .map(|k| Face {
                pitch: None,
                looking: None,
                id: format!("sim{k}"),
                xmin: 0.3,
                ymin: 0.2,
                xmax: 0.7,
                ymax: 0.8,
                confidence: 0.99,
                yaw: Some(0.0),
                facing: Some(true),
                speaking: speaking.take(),
                follows: None,
            })
            .collect();
        self.faces
            .publish_json(pai_ipc::monotonic_us(), &Faces { faces })?;
        Ok(())
    }
}

/// `room/presence` at `now_us`: someone while last seen or heard within `RoomPresence::SOMEONE_WITHIN_S`, else nobody
/// for as long as since then (or since the stand-in began, with nobody yet); `someone_now` within
/// `RoomPresence::NOW_WITHIN_S`. Times by this boot's monotonic clock, in us.
pub fn presence_at(now_us: u64, began_us: u64, last: Option<u64>) -> RoomPresence {
    let within =
        |at_us: u64, seconds: u32| now_us.saturating_sub(at_us) < u64::from(seconds) * 1_000_000;
    let someone_now = Some(last.is_some_and(|at_us| within(at_us, RoomPresence::NOW_WITHIN_S)));
    match last {
        Some(at_us) if within(at_us, RoomPresence::SOMEONE_WITHIN_S) => RoomPresence {
            someone: true,
            someone_now,
            nobody_s: 0,
            seen_empty: false,
            by: Some(SeenBy::Face),
        },
        _ => {
            let from_us = last.unwrap_or(began_us);
            RoomPresence {
                someone: false,
                someone_now,
                nobody_s: u32::try_from(now_us.saturating_sub(from_us) / 1_000_000)
                    .unwrap_or(u32::MAX),
                seen_empty: false,
                by: None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    #[test]
    fn someone_seen_stays_someone_for_twenty_seconds_then_nobody_counts_from_then() {
        let began = 1_000 * S;
        let at = |s: u64| presence_at(began + s * S, began, Some(began + 5 * S));
        assert_eq!(presence_at(began + 3 * S, began, None).nobody_s, 3);
        assert!(!presence_at(began + 3 * S, began, None).someone);
        assert_eq!(
            at(6),
            RoomPresence {
                someone: true,
                someone_now: Some(true),
                nobody_s: 0,
                seen_empty: false,
                by: Some(SeenBy::Face)
            }
        );
        assert!(at(24).someone);
        assert_eq!(at(24).someone_now, Some(false), "not seen now 5 s after");
        assert_eq!(
            at(26),
            RoomPresence {
                someone: false,
                someone_now: Some(false),
                nobody_s: 21,
                seen_empty: false,
                by: None
            }
        );
    }

    /// `eyes/near`, as the voice reads it (`speak_up.rs`): a size of 0.14 or more while someone is in view, and nothing
    /// new said while nobody is (#10152: once the eyes' file).
    #[test]
    fn eyes_near_says_a_near_face_while_someone_is_in_view_and_nothing_while_nobody_is() {
        let root = crate::test_root().join(format!("lsm-near-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("lamp");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("people"), "0\n").unwrap();
        let bus = Bus::new(root.join("bus")).unwrap();
        let seq = || {
            bus.latest(EyesNear::TOPIC)
                .unwrap()
                .map(|message| message.header.seq)
        };
        let mut people = People::on(&bus, &dir).unwrap();
        people.say().unwrap();
        assert_eq!(seq(), None, "nobody in view: nothing said");
        std::fs::write(dir.join("people"), "1\n").unwrap();
        people.say().unwrap();
        let size = EyesNear::size_in(bus.latest(EyesNear::TOPIC).unwrap().as_ref()).unwrap();
        assert!(size >= 0.14, "a near face by the voice's rule: {size}");
        let after_one = seq();
        std::fs::write(dir.join("people"), "0\n").unwrap();
        people.say().unwrap();
        assert_eq!(seq(), after_one, "nobody again: nothing new said");
        drop(people);
        let _ = std::fs::remove_dir_all(&root);
    }
}
