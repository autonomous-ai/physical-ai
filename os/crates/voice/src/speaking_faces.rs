//! Seeing someone speak, used (`PAI_SECOND_SPEAKING_FACE=on`, the second
//! route): whose a heard line is takes one more input, the face seen
//! speaking through it. #1917's admitted scope gives the line the person the
//! eyes know at the lamp. When the eyes (`PAI_EYES_SPEAKING=on`) see a face
//! speaking through the line that is not that person's face, the line may be
//! someone else's, and its scope narrows to the room: nobody's memory goes to
//! a stranger, and the answer is not held up. Two faces speaking, one of them
//! theirs, narrow it too (Third on #2008: at worst their own line loses their
//! context once). With no face speaking, nothing changes. It needs each
//! turn told and filed for its lease, as every lamp's is (Second on #2008);
//! without it, it stays off.
//!
//! Nothing new is kept: the looks are passing ids (`f3`) and whether each
//! reads speaking, in memory only and dropped after [`KEPT`], and the
//! reading is used for its line and gone.
use pai_msgs::{Faces, SpeakingState};
use std::{
    collections::VecDeque,
    path::Path,
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};

pub const ENVIRONMENT: &str = "PAI_SECOND_SPEAKING_FACE";
/// How often the eyes' faces are read, off the audio path.
pub const EVERY: Duration = Duration::from_millis(100);
/// How long a look is kept: longer than any line.
pub const KEPT: Duration = Duration::from_secs(30);
const MOST_LOOKS: usize = 600;
/// Fewer looks than this over a line is too little to say who spoke it.
pub const FEWEST_LOOKS: usize = 3;
/// About how often the eyes publish their faces (every 250 to 600 ms): with
/// nothing fresh from them, one empty look is counted this often, as one of
/// theirs would be.
pub const EYES_EVERY: Duration = Duration::from_millis(500);
/// How far before a moment a look still says a face was in view then
/// ([`SpeakingFaces::in_view_at`]): two of the eyes' frames at their slowest.
pub const IN_VIEW_BEFORE: Duration = Duration::from_millis(1200);

/// The eyes' own speaking window (`pai-eyes` `speaking::WINDOW_US`): each
/// look's `yes` already reads the mouth over the 2 s before it.
pub const SHORT_LINE_WINDOW: Duration = Duration::from_secs(2);

/// `on` exactly: who spoke a line ([`SpeakingFaces::speakers`],
/// [`SpeakingFaces::speakers_with_boot`]) is read from the looks in which
/// each face's mouth was read: a look where the eyes tracked the face but
/// left its mouth `unknown` (or did not judge it) says nothing, for or
/// against it. A face
/// out of view in a look still counts against it, and the line still needs
/// [`FEWEST_LOOKS`] looks. Off: every look of the line counts, so a face
/// read `yes` in 3 of 8 looks, `no` in 3, was no face seen speaking it,
/// though the eyes marked it speaking (#7442, #7419: lamp-52e6, request 22).
pub const READ_LOOKS_ENVIRONMENT: &str = "PAI_SPEAKING_READ_LOOKS";

/// Whether [`READ_LOOKS_ENVIRONMENT`] is `on`, and nothing else.
pub fn read_looks_from_environment() -> bool {
    pai_env::var(READ_LOOKS_ENVIRONMENT).ok().as_deref() == Some("on")
}

/// How a line's looks are read for who spoke it: [`SHORT_LINE_ENVIRONMENT`]
/// and [`READ_LOOKS_ENVIRONMENT`], given. The second route's rule holds the
/// ones its start set (`heeding_by_switches`), so the worker's tests read
/// them from the product unit as the lamp does (#9963).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// [`SHORT_LINE_ENVIRONMENT`].
    pub short_line: bool,
    /// [`READ_LOOKS_ENVIRONMENT`].
    pub read_looks: bool,
}

impl Reading {
    /// The two switches as this process's environment sets them.
    pub fn from_environment() -> Self {
        Self {
            short_line: false,
            read_looks: read_looks_from_environment(),
        }
    }
}

/// Where the voice reads that the eyes judge whether a face is speaking at
/// this lamp (`PAI_EYES_SPEAKING=on`, the eyes' own switch, set in the
/// voice's unit too): a held forget's yes then counts only from the held
/// person's face seen speaking it (#2377).
pub const EYES_ENVIRONMENT: &str = "PAI_EYES_SPEAKING";

/// Whether [`EYES_ENVIRONMENT`] is `on`, and nothing else.
pub fn eyes_from_environment() -> bool {
    pai_env::var(EYES_ENVIRONMENT).ok().as_deref() == Some("on")
}

/// Whether the person `person` was seen saying a line: some face read
/// speaking through it ([`SpeakingFaces::speakers`]), and every face that
/// did is theirs, the known person's face beside the eyes' known answer
/// (`known`, [`known_with_face`]) while the eyes know them. No reading, a
/// stale known answer or another face speaking is not seen (#2377).
pub fn seen_saying(speakers: &[String], person: &str, known: Option<(String, String)>) -> bool {
    !speakers.is_empty() && !someone_elses(speakers, person, known)
}

pub fn from_environment() -> bool {
    pai_env::var(ENVIRONMENT).ok().as_deref() == Some("on")
}

/// Who the eyes saw saying one heard line, read at its end
/// (`PAI_EYES_SPEAKING=on`): its request, the faces seen speaking through
/// it, and the known person with their face ([`known_with_face`]), fresh
/// as the known answer was when the line was heard, not when a call ran.
/// The engine keeps each id with the eyes' boot (`boot/f3`,
/// [`SpeakingFaces::speakers_with_boot`], [`SpeakingFaces::known_with_boot`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineSeen {
    pub request: u64,
    pub speakers: Speakers,
    pub known: Option<(String, String)>,
}

/// Far more lines than run at once: an older answer still running keeps
/// its own. Each is a request number, a few passing ids and a name, so 64
/// is cheap; and the store is the process's, so tests running in parallel
/// (each with request numbers of its own) can't push another's line out
/// before its call reads it (El on #3038).
const MOST_LINES_SEEN: usize = 64;

static LINES_SEEN: Mutex<VecDeque<LineSeen>> = Mutex::new(VecDeque::new());

/// Keeps what the eyes saw saying a line, for its calls ([`line_seen`]).
pub fn saw_line(seen: LineSeen) {
    if let Ok(mut lines) = LINES_SEEN.lock() {
        keep_line(&mut lines, seen);
    }
}

fn keep_line(lines: &mut VecDeque<LineSeen>, seen: LineSeen) {
    lines.retain(|line| line.request != seen.request);
    lines.push_back(seen);
    while lines.len() > MOST_LINES_SEEN {
        lines.pop_front();
    }
}

/// What the eyes saw saying request `request`'s line, if it was read.
pub fn line_seen(request: u64) -> Option<LineSeen> {
    LINES_SEEN
        .lock()
        .ok()?
        .iter()
        .find(|line| line.request == request)
        .cloned()
}

/// Who the eyes saw speaking through a line: the passing ids, none when no
/// face read speaking or there were too few looks to say.
pub type Speakers = Vec<String>;

struct Look {
    at: Instant,
    /// The eyes' boot its frame was published under; empty for none.
    boot: String,
    /// The passing ids that read speaking in this look.
    speaking: Vec<String>,
    /// Every passing id in this look, speaking or not
    /// ([`SpeakingFaces::in_view_at`]).
    tracked: Vec<String>,
    /// Of those, the ones counted as people at the lamp
    /// (`PAI_FACES_AT_DESK_ONLY`, [`crate::known_faces::at_desk`]): every
    /// one with the switch off. Whether another person was in view
    /// ([`SpeakingFaces::alone_in_view`], [`SpeakingFaces::one_face_in_view`],
    /// [`SpeakingFaces::no_other_face_in_view`]) is read from these.
    counted: Vec<String>,
    /// The faces whose mouth read still (`no`), turned to the lamp or not
    /// ([`SpeakingFaces::alone_in_view`]).
    still: Vec<String>,
    /// Of those, the ones read still by the mesh (`from: mesh`), not the
    /// corners ([`SpeakingFaces::read_still_by_mesh`]).
    still_meshed: Vec<String>,
    /// The passing ids at least [`NEAR_FACE_HEIGHT`] of the frame tall
    /// ([`SpeakingFaces::one_near_face`]).
    near: Vec<String>,
    /// Of those, the ones turned to the lamp (`facing`), for a line the lamp
    /// began itself (#2287's follow-up, [`SpeakingFaces::turned_speakers`]).
    turned: Vec<String>,
    /// The faces turned to the lamp whose mouth was not read (`unknown`, or
    /// not judged at all) in this look.
    turned_unread: Vec<String>,
    /// Of the faces turned to the lamp, the one read speaking, when the eyes
    /// gave its head pitch or gaze: its `pitch` (radians, down positive) and
    /// `looking`, both from that face (`PAI_EYES_PITCH_GAZE`,
    /// [`SpeakingFaces::turned_pose_between`]); none with two such faces.
    turned_pose: (Option<f32>, Option<bool>),
    /// The speaker's `pitch` and `looking`, turned to the lamp or not: the
    /// one face read speaking, or, with none read speaking, the only face in
    /// view when its mouth was not read still (a head down to a phone may
    /// leave its mouth unread); none with two speaking faces or several in
    /// view (#7721, [`SpeakingFaces::speaker_pose_between`]).
    speaker_pose: (Option<f32>, Option<bool>),
    /// [`Self::speaker_pose`] is the lone face's, none read speaking: its
    /// voice not shown to be that face's, so read only when no other voice
    /// is in the conversation (the Reviewer-lead's HOLD on #7726).
    speaker_lone: bool,
    /// The eyes' word in this look on which lost id each face follows
    /// (`follows`, #4885): (old, new), bare ids.
    follows: Vec<(String, String)>,
}

#[derive(Default)]
struct Looks {
    kept: VecDeque<Look>,
    /// The last frame counted, by its publisher's boot and sequence.
    frame: Option<(String, u64)>,
    /// Each of the eyes' boots, newest last, with the time its first frame
    /// was read: the boot a file the eyes wrote belongs to
    /// ([`SpeakingFaces::known_with_boot`]). Instance names only, so kept
    /// past [`KEPT`] and [`SpeakingFaces::forget`].
    boots: VecDeque<(String, SystemTime)>,
}

impl Looks {}

/// `id` (`boot/f1`) as the face it is under `links` ([`Looks::links_at`]):
/// the id that follows it, and so on, else itself.
fn one_face(id: String, links: &[(String, String)]) -> String {
    let mut id = id;
    for _ in 0..links.len() {
        match links.iter().find(|(old, _)| *old == id) {
            Some((_, new)) => id.clone_from(new),
            None => break,
        }
    }
    id
}

/// Boots of the eyes remembered with their first frame's time.
const MOST_BOOTS: usize = 8;
/// The last [`KEPT`] of looks, fed by one reader and judged at each line's
/// end. Each of the eyes' frames counts once, however often it is read (the
/// reviewer on #2008), so a short line can't pass the bar on one frame.
#[derive(Default)]
pub struct SpeakingFaces {
    looks: Mutex<Looks>,
    /// The newest pair [`Self::known_with_boot`] read, name and `boot/f3`,
    /// with when it was read: [`Self::known_lately`]'s, once the known answer
    /// has gone stale with the face out of view. Memory only; dropped by
    /// [`Self::forget`].
    named: Mutex<Option<(String, String, Instant)>>,
}

/// The near-face bar: a face at least this share of the frame tall is
/// near the lamp ([`SpeakingFaces::one_near_face`]), as the eyes' own
/// (`pai-eyes` who.rs `NEAR_ENOUGH`).
pub const NEAR_FACE_HEIGHT: f32 = 0.10;

impl SpeakingFaces {
    /// One read of the eyes' `humans/faces/tracked`: their frame, by its
    /// publisher's boot and sequence, counted only if it is new; `None` when
    /// they said nothing fresh, counted as no face speaking at most once each
    /// [`EYES_EVERY`]. Each face's `follows` (#4885) is kept with its look
    /// as the eyes said it, never merged into the looks before it.
    pub fn look(&self, at: Instant, frame: Option<((&str, u64), &Faces)>) {
        self.look_at_desk(at, frame, crate::known_faces::at_desk_only());
    }

    /// [`Self::look`] with `PAI_FACES_AT_DESK_ONLY` given: with
    /// `desk_only`, a face too small or too unsure to be someone at the desk
    /// ([`crate::known_faces::at_desk`]) is still tracked and still read
    /// speaking, but is no other person in view.
    pub fn look_at_desk(&self, at: Instant, frame: Option<((&str, u64), &Faces)>, desk_only: bool) {
        let Ok(mut looks) = self.looks.lock() else {
            return;
        };
        match frame {
            Some(((boot, seq), _))
                if looks
                    .frame
                    .as_ref()
                    .is_some_and(|(last, at)| last == boot && *at == seq) =>
            {
                return;
            }
            Some(((boot, seq), _)) => looks.frame = Some((boot.to_owned(), seq)),
            None => {
                if looks.frame.is_none()
                    && looks
                        .kept
                        .back()
                        .is_some_and(|last| at.saturating_duration_since(last.at) < EYES_EVERY)
                {
                    return;
                }
                looks.frame = None;
            }
        }
        let speaking_faces: Vec<_> = frame
            .map(|(_, faces)| {
                faces
                    .faces
                    .iter()
                    .filter(|face| {
                        face.speaking
                            .as_ref()
                            .is_some_and(|speaking| speaking.state == SpeakingState::Yes)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let speaking = speaking_faces.iter().map(|face| face.id.clone()).collect();
        let tracked = frame
            .map(|(_, faces)| faces.faces.iter().map(|face| face.id.clone()).collect())
            .unwrap_or_default();
        let counted = frame
            .map(|(_, faces)| {
                faces
                    .faces
                    .iter()
                    .zip(crate::known_faces::at_desk(&faces.faces, desk_only))
                    .filter(|(_, counted)| *counted)
                    .map(|(face, _)| face.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let near = frame
            .map(|(_, faces)| {
                faces
                    .faces
                    .iter()
                    .filter(|face| face.ymax - face.ymin >= NEAR_FACE_HEIGHT)
                    .map(|face| face.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let still = frame
            .map(|(_, faces)| {
                faces
                    .faces
                    .iter()
                    .filter(|face| {
                        face.speaking
                            .is_some_and(|speaking| speaking.state == SpeakingState::No)
                    })
                    .map(|face| face.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let still_meshed = frame
            .map(|(_, faces)| {
                faces
                    .faces
                    .iter()
                    .filter(|face| {
                        face.speaking.is_some_and(|speaking| {
                            speaking.state == SpeakingState::No
                                && speaking.from == Some(pai_msgs::SpeakingFrom::Mesh)
                        })
                    })
                    .map(|face| face.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let turned = speaking_faces
            .iter()
            .filter(|face| face.facing == Some(true))
            .map(|face| face.id.clone())
            .collect();
        let state = |face: &&pai_msgs::Face| face.speaking.map(|speaking| speaking.state);
        let turned_faces: Vec<_> = frame
            .map(|(_, faces)| {
                faces
                    .faces
                    .iter()
                    .filter(|face| face.facing == Some(true))
                    .collect()
            })
            .unwrap_or_default();
        let turned_unread = turned_faces
            .iter()
            .filter(|face| !matches!(state(face), Some(SpeakingState::Yes | SpeakingState::No)))
            .map(|face| face.id.clone())
            .collect();
        // The pose of the one turned face read speaking, pitch and gaze
        // from that face alone: a bystander turned to the lamp says nothing
        // about the speaker (Seventh's P2 on #7457). None with no such face
        // or two of them. The eyes' `looking` (#10529) is not read: no line
        // is held, or counted fewer facing looks, on where its eyes look
        // until that is its own change, measured per line on a lamp against
        // both of the voice's goals (scholes, 15 Dec 2026); unread, every
        // line is judged as before the eyes said it.
        let speaking_poses: Vec<_> = turned_faces
            .iter()
            .filter(|face| state(face) == Some(SpeakingState::Yes))
            .filter(|face| face.pitch.is_some())
            .collect();
        let turned_pose = match speaking_poses.as_slice() {
            [face] => (face.pitch, None),
            _ => (None, None),
        };
        let speaker = match speaking_faces.as_slice() {
            [face] => Some(*face),
            [] => frame.and_then(|(_, faces)| match faces.faces.as_slice() {
                [face] if state(&face) != Some(SpeakingState::No) => Some(face),
                _ => None,
            }),
            _ => None,
        };
        // As the turned pose: the speaker's pitch, never its `looking`.
        let speaker_pose = speaker.map_or((None, None), |face| (face.pitch, None));
        let speaker_lone = speaking_faces.is_empty();
        let boot = frame
            .map(|((boot, _), _)| boot.to_owned())
            .unwrap_or_default();
        if !boot.is_empty() && !looks.boots.iter().any(|(seen, _)| *seen == boot) {
            // The wall time of `at`, for comparing with a file's time.
            let first = SystemTime::now()
                .checked_sub(Instant::now().saturating_duration_since(at))
                .unwrap_or(SystemTime::UNIX_EPOCH);
            looks.boots.push_back((boot.clone(), first));
            while looks.boots.len() > MOST_BOOTS {
                looks.boots.pop_front();
            }
        }
        let follows = frame
            .map(|(_, faces)| {
                faces
                    .faces
                    .iter()
                    .filter_map(|face| Some((face.follows.clone()?, face.id.clone())))
                    .collect()
            })
            .unwrap_or_default();
        let kept = &mut looks.kept;
        while kept
            .front()
            .is_some_and(|look| at.saturating_duration_since(look.at) > KEPT)
            || kept.len() >= MOST_LOOKS
        {
            kept.pop_front();
        }
        kept.push_back(Look {
            at,
            boot,
            speaking,
            tracked,
            counted,
            still,
            still_meshed,
            near,
            turned,
            turned_unread,
            turned_pose,
            speaker_pose,
            speaker_lone,
            follows,
        });
    }

    /// The faces that read speaking in at least half of the looks from
    /// `from` to `to`; a short line's with [`SHORT_LINE_ENVIRONMENT`] as
    /// [`Self::line_counted`] reads it.
    pub fn speakers(&self, from: Instant, to: Instant) -> Speakers {
        self.speakers_reading(from, to, read_looks_from_environment())
    }

    /// [`Self::speakers`] with [`READ_LOOKS_ENVIRONMENT`] given.
    fn speakers_reading(&self, from: Instant, to: Instant, read_looks: bool) -> Speakers {
        let rules = (false, read_looks);
        self.line_counted(from, to, rules, |_, ids| ids.to_vec())
    }

    /// Forget every look: the camera closed or the microphone was muted,
    /// and no passing id outlives that.
    pub fn forget(&self) {
        if let Ok(mut looks) = self.looks.lock() {
            *looks = Looks {
                boots: std::mem::take(&mut looks.boots),
                ..Looks::default()
            };
        }
        if let Ok(mut named) = self.named.lock() {
            *named = None;
        }
    }

    /// [`known_with_face`], the face's passing id with the eyes' boot it
    /// was written under (`boot/f3`), to compare with
    /// [`Self::speakers_with_boot`]. The eyes' `-face` file holds the bare
    /// id only, so its boot is the newest boot whose first frame was read
    /// strictly before the file was last written (the eyes renew it every
    /// two seconds), with no tolerance: a file left from before the eyes
    /// started again, or written at the new boot's first frame, names none
    /// of the new boot's faces, though it is still fresh (#3037, Fourth's
    /// P2 on #3038). In doubt it is refused: a new boot's file written just
    /// before the voice read its first frame waits for the eyes' next
    /// renewal. `None` with no boot read before it. The eyes' own
    /// `known-speaker` file (Fourth's) is to replace this. A followed id is
    /// never mapped here: only the eyes' file moves the known face to a new
    /// id, once a print of it passes their hold's bar (#4885, the
    /// Reviewer-lead's P1 and P2 on #4917).
    /// When boot `boot`'s first frame was read, for the boundary tests.
    #[cfg(test)]
    fn first_frame_of(&self, boot: &str) -> Option<SystemTime> {
        let looks = self.looks.lock().ok()?;
        looks
            .boots
            .iter()
            .find(|(seen, _)| seen == boot)
            .map(|(_, first)| *first)
    }

    /// The one near face in view at `at` (`boot/f3`): the eyes' newest own
    /// look from [`IN_VIEW_BEFORE`] before `at` to `at`, with exactly one
    /// face at least [`NEAR_FACE_HEIGHT`] tall. `None` for no look then, no
    /// near face, or two.
    pub fn one_near_face(&self, at: Instant) -> Option<String> {
        let from = at.checked_sub(IN_VIEW_BEFORE).unwrap_or(at);
        let looks = self.looks.lock().ok()?;
        let look = looks
            .kept
            .iter()
            .rev()
            .find(|look| look.at >= from && look.at <= at && !look.boot.is_empty())?;
        match look.near.as_slice() {
            [id] => Some(format!("{}/{id}", look.boot)),
            _ => None,
        }
    }

    /// How many looks from `from` to `to` read a face turned to the lamp
    /// speaking while it faced the lamp: the turned face read `yes`, its
    /// pitch inside `said_to_me::PITCH_DEG` and not looking away when the
    /// eyes give them (unknown blocks nothing) (`PAI_SAID_TO_ME`, #7891).
    pub fn turned_speaking_facing_looks(&self, from: Instant, to: Instant) -> usize {
        self.looks.lock().map_or(0, |looks| {
            looks
                .kept
                .iter()
                .filter(|look| look.at >= from && look.at <= to && !look.turned.is_empty())
                .filter(|look| {
                    !crate::said_to_me::outside_pitch(look.turned_pose.0)
                        && look.turned_pose.1 != Some(false)
                })
                .count()
        })
    }

    /// Whether a face was seen speaking from `from` to `to`: read `yes` in
    /// at least one look, a face turned to the lamp with `turned`
    /// (`PAI_SAID_TO_ME`, #7442). One `yes` suffices without [`FEWEST_LOOKS`], so
    /// a short line's one or two looks still tell. A mouth never read, or no
    /// look at all, is no face seen speaking.
    pub fn seen_speaking_between(&self, from: Instant, to: Instant, turned: bool) -> bool {
        self.looks.lock().is_ok_and(|looks| {
            looks.kept.iter().any(|look| {
                look.at >= from
                    && look.at <= to
                    && !if turned { &look.turned } else { &look.speaking }.is_empty()
            })
        })
    }

    /// Whether a face in view was read silent from `from` to `to`: some look
    /// had a face whose mouth read `no`, and no look a face read `yes`. No
    /// look, no face or a mouth never read is not (`PAI_SAID_TO_ME`, the
    /// first builder's HOLD on #7457: unknown blocks nothing).
    pub fn read_silent_between(&self, from: Instant, to: Instant) -> bool {
        self.looks.lock().is_ok_and(|looks| {
            let during = || {
                looks
                    .kept
                    .iter()
                    .filter(|look| look.at >= from && look.at <= to)
            };
            during().any(|look| !look.still.is_empty())
                && !during().any(|look| !look.speaking.is_empty())
        })
    }

    /// The pose of the turned face read speaking over the looks from `from`
    /// to `to` (each look's [`Look::turned_pose`]), read as
    /// [`Self::speaker_pose_between`] reads the speaker's: the median pitch
    /// (radians, down positive), `looking` false when more looks read it
    /// false than true, and the number of looks that gave either; `None`
    /// when none did, which is unknown (`PAI_SAID_TO_ME`, #7442). Over the
    /// line, not its newest look (#7891: three looks head down to a phone
    /// and a last one level were read as facing). The eyes' lost marks stay
    /// a pitch here, outside `said_to_me::PITCH_DEG`, as before.
    pub fn turned_pose_between(
        &self,
        from: Instant,
        to: Instant,
    ) -> (Option<f32>, Option<bool>, usize) {
        self.looks.lock().map_or((None, None, 0), |looks| {
            pose_over(
                looks
                    .kept
                    .iter()
                    .filter(|look| look.at >= from && look.at <= to)
                    .map(|look| look.turned_pose),
                false,
            )
        })
    }

    /// The speaker's pose over the looks from `from` to `to` (each look's
    /// speaker as [`Look::speaker_pose`] has it): the median pitch (radians,
    /// down positive) of the looks that gave one, the eyes' lost marks
    /// ([`crate::said_to_me::LOST_DEG`]) left out, so most looks down is
    /// down, and `looking` false when more looks read it false than true;
    /// `None` when no look gave it, which is unknown (`PAI_SAID_TO_ME` in a
    /// conversation's window, #7721); with the number of looks that gave
    /// either, for the journal. Without `lone`, a look whose pose is only
    /// the lone face's ([`Look::speaker_lone`]) gives none: another voice
    /// may be saying the line off camera.
    pub fn speaker_pose_between(
        &self,
        from: Instant,
        to: Instant,
        lone: bool,
    ) -> (Option<f32>, Option<bool>, usize) {
        self.looks.lock().map_or((None, None, 0), |looks| {
            // The eyes' lost-marks sentinel is no pitch (#7721).
            pose_over(
                looks
                    .kept
                    .iter()
                    .filter(|look| look.at >= from && look.at <= to)
                    .filter(|look| lone || !look.speaker_lone)
                    .map(|look| look.speaker_pose),
                true,
            )
        })
    }

    /// The faces `id` names among each look's speaking ones in at least
    /// half of the looks from `from` to `to` ([`Self::counted`]). With
    /// `padded` ([`SHORT_LINE_ENVIRONMENT`]) and the line shorter than
    /// [`SHORT_LINE_WINDOW`], a face is the line's only if its `yes` began
    /// in it: it read `yes` in at least half of the line's own looks and
    /// `no` in none, at least [`FEWEST_LOOKS`] looks fell in the window from
    /// [`SHORT_LINE_WINDOW`] before `to`, at least one of the eyes' own looks
    /// fell in it before `from`, and no face read `yes` in any look before
    /// `from`. The eyes score `yes` over their own sliding 2 s window, so a
    /// face that stopped talking up to 2 s ago still reads `yes`; a `yes`
    /// before the line may be anyone's carried-over earlier line, the
    /// Reviewer-lead's P2 on #5660 (a listener's 0.4 s "yes" read as the
    /// face that spoke just before), so the line is then the room's.
    ///
    /// With `read_looks` ([`READ_LOOKS_ENVIRONMENT`]) and no padding, the
    /// half is of the looks in which that face's mouth was read
    /// ([`half_of_read`]).
    fn line_counted(
        &self,
        from: Instant,
        to: Instant,
        (padded, read_looks): (bool, bool),
        id: impl Fn(&Look, &[String]) -> Vec<String>,
    ) -> Speakers {
        let wide = to
            .checked_sub(SHORT_LINE_WINDOW)
            .filter(|wide| padded && *wide < from);
        let Some(wide) = wide else {
            if !read_looks {
                return self.counted(from, to, |look| id(look, &look.speaking));
            }
            let Ok(looks) = self.looks.lock() else {
                return Speakers::new();
            };
            let during: Vec<&Look> = looks
                .kept
                .iter()
                .filter(|look| look.at >= from && look.at <= to)
                .collect();
            if during.len() < FEWEST_LOOKS {
                return Speakers::new();
            }
            return half_of_read(&during, &id);
        };
        let Ok(looks) = self.looks.lock() else {
            return Speakers::new();
        };
        let (before, line): (Vec<&Look>, Vec<&Look>) = looks
            .kept
            .iter()
            .filter(|look| look.at >= wide && look.at <= to)
            .partition(|look| look.at < from);
        if before.len() + line.len() < FEWEST_LOOKS
            || line.is_empty()
            || !before.iter().any(|look| !look.boot.is_empty())
            || before.iter().any(|look| !look.speaking.is_empty())
        {
            return Speakers::new();
        }
        let still: Vec<String> = line.iter().flat_map(|look| id(look, &look.still)).collect();
        half_of(&line, |look| id(look, &look.speaking))
            .into_iter()
            .filter(|face| !still.contains(face))
            .collect()
    }

    /// The ids `of` each look gives in at least half of the looks from
    /// `from` to `to`, and none with fewer than [`FEWEST_LOOKS`].
    fn counted(&self, from: Instant, to: Instant, of: impl Fn(&Look) -> Vec<String>) -> Speakers {
        let Ok(looks) = self.looks.lock() else {
            return Speakers::new();
        };
        let during: Vec<&Look> = looks
            .kept
            .iter()
            .filter(|look| look.at >= from && look.at <= to)
            .collect();
        if during.len() < FEWEST_LOOKS {
            return Speakers::new();
        }
        half_of(&during, of)
    }
}

/// The ids `of` each look gives in at least half of `during`.
fn half_of(during: &[&Look], of: impl Fn(&Look) -> Vec<String>) -> Speakers {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for id in during.iter().flat_map(|look| of(look)) {
        match counts.iter_mut().find(|(seen, _)| *seen == id) {
            Some((_, count)) => *count += 1,
            None => counts.push((id, 1)),
        }
    }
    counts
        .into_iter()
        .filter(|(_, count)| count * 2 >= during.len())
        .map(|(id, _)| id)
        .collect()
}

/// The ids `id` names among each look's speaking faces that read `yes` in
/// at least half of the looks of `during` in which their mouth was read: a
/// look where the face was tracked but its mouth was neither `yes` nor `no`
/// is left out of its count (`PAI_SPEAKING_READ_LOOKS`).
fn half_of_read(during: &[&Look], id: impl Fn(&Look, &[String]) -> Vec<String>) -> Speakers {
    half_of_read_by(
        during,
        |look| id(look, &look.speaking),
        |look| {
            let still = id(look, &look.still);
            id(look, &look.tracked)
                .into_iter()
                .filter(|face| !still.contains(face))
                .collect()
        },
    )
}

/// The ids `yes` gives in at least half of the looks of `during` in which
/// `unread` does not give them: a look where `unread` names a face (and
/// `yes` does not) is left out of its count.
fn half_of_read_by(
    during: &[&Look],
    yes_of: impl Fn(&Look) -> Vec<String>,
    unread_of: impl Fn(&Look) -> Vec<String>,
) -> Speakers {
    let mut speakers = Speakers::new();
    for face in during.iter().flat_map(|look| yes_of(look)) {
        if speakers.contains(&face) {
            continue;
        }
        let (mut yes, mut unread) = (0, 0);
        for look in during {
            if yes_of(look).contains(&face) {
                yes += 1;
            } else if unread_of(look).contains(&face) {
                unread += 1;
            }
        }
        if yes * 2 >= during.len() - unread {
            speakers.push(face);
        }
    }
    speakers
}

/// Reads the eyes' faces every [`EVERY`] on its own thread, until dropped.
pub struct Reader {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The reader of `humans/faces/tracked` on the bus at `root`, feeding `eyes`;
/// `None` when the bus cannot be opened.
pub fn read_from(eyes: std::sync::Arc<SpeakingFaces>, root: &Path) -> Option<Reader> {
    let bus = pai_bus::Bus::new(root).ok()?;
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stopped = stop.clone();
    let thread = std::thread::Builder::new()
        .name("second-speaking".into())
        .spawn(move || {
            while !stopped.load(std::sync::atomic::Ordering::Acquire) {
                std::thread::sleep(EVERY);
                let frame = bus
                    .latest(Faces::TOPIC)
                    .ok()
                    .flatten()
                    .filter(|message| !message.expired)
                    .and_then(|message| {
                        let faces = message.parse::<Faces>().ok()?;
                        Some((message.header.boot, message.header.seq, faces))
                    });
                eyes.look(
                    Instant::now(),
                    frame
                        .as_ref()
                        .map(|(boot, seq, faces)| ((boot.as_str(), *seq), faces)),
                );
            }
        })
        .ok()?;
    Some(Reader {
        stop,
        thread: Some(thread),
    })
}

/// The known person's name and their face's passing id, from one answer of
/// the eyes' (`crate::eyes_known`), so a name is never paired with
/// another's face. Each fresh as the name is.
pub fn known_with_face(known: &Path) -> Option<(String, String)> {
    known_with_face_written(known).map(|(name, face, _)| (name, face))
}

/// [`known_with_face`], with when the eyes last wrote the face.
fn known_with_face_written(known: &Path) -> Option<(String, String, SystemTime)> {
    let seen = crate::eyes_known::now(known);
    let named = seen.named.as_ref()?;
    let face = face_in(named)?;
    let name = crate::known_faces::FaceObservation::of_named(Some(named))?
        .name()
        .to_owned();
    Some((name, face, named.written_wall))
}

/// The face beside a named record, while fresh, of the shape the eyes give
/// (`f` and up to ten digits).
fn face_in(named: &crate::eyes_known::Named) -> Option<String> {
    if !named.fresh(Instant::now()) {
        return None;
    }
    let id = named.face.as_deref()?.trim();
    let digits = id.strip_prefix('f')?;
    (!digits.is_empty() && digits.len() <= 10 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| id.to_owned())
}

/// Whether a line admitted for `person` may be someone else's: a face
/// spoke through it that is not the face of the person the eyes know now,
/// or the eyes now know someone other than `person`. No face speaking
/// leaves the line as it was admitted.
pub fn someone_elses(speakers: &[String], person: &str, known: Option<(String, String)>) -> bool {
    let theirs = known
        .filter(|(name, _)| crate::known_faces::memory_person(name) == person)
        .map(|(_, face)| face);
    speakers
        .iter()
        .any(|id| theirs.as_deref() != Some(id.as_str()))
}

/// Whether a line admitted for `person`, or whose late look named them, is
/// not theirs to be told, kept or forgotten for: the one rule every person
/// scope taken from a line goes through (the line's own admission and a
/// late look's keeper, `second_provider`). With `seen_only`
/// (`PAI_PERSON_SCOPE_SEEN=on`), unless their own face alone was seen
/// speaking it ([`seen_saying`]): no face seen speaking is not theirs
/// (reviewer-three's P1 and P2 on #3435). Without it, only when another
/// face was ([`someone_elses`]), as before. A line narrowed so whose face
/// was alone in view is still named for the reply ([`named_alone`]).
pub fn not_theirs(
    speakers: &[String],
    person: &str,
    known: Option<(String, String)>,
    seen_only: bool,
) -> bool {
    if seen_only {
        !seen_saying(speakers, person, known)
    } else {
        someone_elses(speakers, person, known)
    }
}

/// Whether a line admitted for `person` and narrowed to the room by
/// [`not_theirs`] for want of a face seen speaking it is still *named* for
/// its reply: no face was seen speaking it, and the known face, theirs, was
/// `alone` in view through it ([`SpeakingFaces::alone_in_view`]). Only the
/// reply may be named, and by this rule alone only through the owner's
/// typed name (`worker::known_person_for`, the readers' HOLDs on #4158): a
/// known face not the owner's is told its name (`known_faces::note`) only
/// when [`named_one_face`] holds too (lamp-06c1, build 10343, request 42).
/// Their memory, the thread and every keep, recall and forget stay the
/// room's (reviewer-three's P2 on #4090: a partner off camera while the
/// owner nods). On lamp-3e83
/// (stable 8163, 28 Oct 16:30) the owner alone at the lamp had about half
/// their lines kept as the room's, and the lamp lost their name.
pub fn named_alone(
    speakers: &[String],
    person: &str,
    known: Option<&(String, String)>,
    alone: bool,
) -> bool {
    speakers.is_empty()
        && alone
        && known.is_some_and(|(name, _)| crate::known_faces::memory_person(name) == person)
}

/// A pose over looks (each `(pitch, looking)`): the median pitch, `looking`
/// false when more looks read it false than true, and how many looks gave
/// either; with `drop_lost`, the eyes' lost marks
/// ([`crate::said_to_me::LOST_DEG`]) are no pitch.
fn pose_over(
    poses: impl Iterator<Item = (Option<f32>, Option<bool>)>,
    drop_lost: bool,
) -> (Option<f32>, Option<bool>, usize) {
    let (mut pitches, mut gaze, mut used) = (Vec::new(), Vec::new(), 0);
    for (pitch, looking) in poses {
        let pitch = pitch.filter(|pitch| !drop_lost || !crate::said_to_me::lost(*pitch));
        pitches.extend(pitch);
        gaze.extend(looking);
        used += usize::from(pitch.is_some() || looking.is_some());
    }
    pitches.sort_by(f32::total_cmp);
    let half = pitches.len() / 2;
    let pitch = match pitches.len() {
        0 => None,
        n if n % 2 == 1 => Some(pitches[half]),
        _ => Some((pitches[half - 1] + pitches[half]) / 2.0),
    };
    let away = gaze.iter().filter(|looking| !**looking).count();
    let looking = (!gaze.is_empty()).then_some(away * 2 <= gaze.len());
    (pitch, looking, used)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{Face, Speaking};

    #[test]
    fn with_person_scope_seen_a_line_no_face_was_seen_speaking_is_not_theirs() {
        let lan = crate::known_faces::memory_person("A");
        let known = || Some(("A".to_owned(), "f1".to_owned()));
        let ids = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
        // On: only their own face seen speaking keeps it theirs.
        assert!(not_theirs(&ids(&[]), &lan, known(), true));
        assert!(!not_theirs(&ids(&["f1"]), &lan, known(), true));
        assert!(not_theirs(&ids(&["f2"]), &lan, known(), true));
        assert!(not_theirs(&ids(&["f1", "f2"]), &lan, known(), true));
        assert!(not_theirs(&ids(&["f1"]), &lan, None, true));
        // Off: exactly `someone_elses`.
        for speakers in [&[][..], &["f1"], &["f2"], &["f1", "f2"]] {
            for pair in [known(), None] {
                assert_eq!(
                    not_theirs(&ids(speakers), &lan, pair.clone(), false),
                    someone_elses(&ids(speakers), &lan, pair),
                );
            }
        }
    }

    fn faces(speaking: &[(&str, SpeakingState)]) -> Faces {
        Faces {
            faces: speaking
                .iter()
                .map(|(id, state)| Face {
                    pitch: None,
                    looking: None,
                    id: (*id).to_owned(),
                    xmin: 0.2,
                    ymin: 0.2,
                    xmax: 0.4,
                    ymax: 0.5,
                    confidence: 1.0,
                    yaw: None,
                    facing: None,
                    speaking: Some(Speaking {
                        state: *state,
                        score: 0.9,
                        from: None,
                    }),
                    follows: None,
                })
                .collect(),
        }
    }

    fn seen(looks: &[&[(&str, SpeakingState)]]) -> (SpeakingFaces, Instant, Instant) {
        let eyes = SpeakingFaces::default();
        let from = Instant::now();
        for (index, look) in looks.iter().enumerate() {
            eyes.look(
                from + EVERY * index as u32,
                Some((("b", index as u64), &faces(look))),
            );
        }
        (eyes, from, from + EVERY * looks.len() as u32)
    }

    use SpeakingState::{No, Unknown, Yes};

    /// The known face `f1` seen speaking through four looks, the line
    /// ending now, and the eyes naming them on `f1`.
    fn held_seen(
        tag: &str,
    ) -> (
        std::sync::Arc<SpeakingFaces>,
        std::path::PathBuf,
        Instant,
        Instant,
    ) {
        let dir = std::env::temp_dir().join(format!(
            "speaking-faces-unsure-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let known = dir.join("known");
        let eyes = std::sync::Arc::new(SpeakingFaces::default());
        let from = Instant::now() - EVERY * 4;
        for index in 0..4u32 {
            let look = faces(&[("f1", Yes)]);
            eyes.look(from + EVERY * index, Some((("b", u64::from(index)), &look)));
        }
        crate::eyes_known::name(&known, "Lan", None);
        crate::eyes_known::face(&known, Some("f1"));
        (eyes, known, from, from + EVERY * 4)
    }

    /// The eyes' unsure hold as `KnownNow::hold_unsure` leaves it: the name
    /// and its face moved aside.
    fn hold_unsure(known: &Path) {
        crate::eyes_known::unsure(known, Some(("Lan", Some("f1"))));
    }

    /// The eyes' print kept them: the name back, and the hold decided
    /// (`KnownNow::keep`).
    fn print_keeps(known: &Path) {
        crate::eyes_known::name(known, "Lan", None);
        crate::eyes_known::face(known, Some("f1"));
    }

    /// #5738, the Reviewer-lead's P2 on #5743: while the eyes hold A unsure,
    /// a reader of the eyes' name (the first voice's name note, memory's
    /// person) sees nobody known.
    #[test]
    fn an_unsure_hold_names_nobody_to_a_reader_of_the_name() {
        use crate::memory_scope::Naming;
        let (_eyes, known, ..) = held_seen("reader");
        let sure = Naming::read(&known, false);
        hold_unsure(&known);
        assert_eq!(crate::known_faces::known_now(&known), None);
        assert_eq!(known_with_face(&known), None);
        // The second voice's face cache alone reads the held name, so the
        // hold moving aside and back is no change there (V2's point on #5743).
        let held = Naming::read(&known, false);
        assert_eq!(held.naming, Naming::HeldUnsure);
        assert!(held.there);
        assert_eq!(
            held.observation.as_ref().map(|seen| seen.name()),
            Some("Lan")
        );
        assert_eq!(held.mark, sure.mark);
        print_keeps(&known);
        let back = Naming::read(&known, false);
        assert_eq!(back.naming, Naming::Fresh);
        assert_eq!(back.mark, sure.mark);
        std::fs::remove_dir_all(known.parent().unwrap()).unwrap();
    }

    /// #2287's follow-up: of the faces speaking, only those turned to the
    /// lamp in at least half the looks are its own person's; one turned away,
    /// or not said, is the room's. The speakers are as before.
    #[test]
    fn a_face_speaking_turned_to_the_lamp_is_told_apart_from_the_room() {
        let eyes = SpeakingFaces::default();
        let from = Instant::now();
        for index in 0..4u32 {
            let mut seen = faces(&[("f1", Yes), ("f2", Yes), ("f3", Yes)]);
            seen.faces[0].facing = Some(true);
            seen.faces[1].facing = Some(false);
            // f3 is turned to the lamp in one look of four only.
            seen.faces[2].facing = (index == 0).then_some(true);
            eyes.look(from + EVERY * index, Some((("b", u64::from(index)), &seen)));
        }
        let to = from + EVERY * 4;
        assert_eq!(eyes.speakers(from, to), ["f1", "f2", "f3"]);
        // Turned to the lamp but not speaking is no one's line.
        let quiet = SpeakingFaces::default();
        for index in 0..3u32 {
            let mut seen = faces(&[("f1", No)]);
            seen.faces[0].facing = Some(true);
            quiet.look(from + EVERY * index, Some((("b", u64::from(index)), &seen)));
        }
    }

    /// A face in a look: id, its mouth, and whether it is turned to the lamp.
    type TurnedFace<'a> = (&'a str, Option<SpeakingState>, bool);

    fn turned_seen(looks: &[&[TurnedFace]]) -> (SpeakingFaces, Instant, Instant) {
        let eyes = SpeakingFaces::default();
        let from = Instant::now();
        for (index, look) in looks.iter().enumerate() {
            let mut seen = faces(&[]);
            for (id, state, turned) in look.iter() {
                let mut face = faces(&[(id, No)]).faces.remove(0);
                face.speaking = state.map(|state| Speaking {
                    state,
                    score: 0.0,
                    from: None,
                });
                face.facing = turned.then_some(true);
                seen.faces.push(face);
            }
            eyes.look(
                from + EVERY * index as u32,
                Some((("b", index as u64), &seen)),
            );
        }
        (eyes, from, from + EVERY * looks.len() as u32)
    }

    /// #7891, request 65: a turned face unread in all eight looks supplies
    /// no speaking evidence for `PAI_SAID_TO_ME`, even beside a still face.
    #[test]
    fn a_turned_face_never_read_speaking_is_not_seen_speaking() {
        let evidence = |looks: &[&[TurnedFace]]| {
            let (eyes, from, to) = turned_seen(looks);
            (
                eyes.seen_speaking_between(from, to, true),
                eyes.turned_speaking_facing_looks(from, to),
            )
        };
        let missed: &[TurnedFace] = &[("f1", Some(Unknown), true)];
        let beside: &[TurnedFace] = &[("f1", Some(No), true), ("f2", Some(Unknown), true)];
        let unjudged: &[TurnedFace] = &[("f1", None, true)];
        let still: &[TurnedFace] = &[("f1", Some(No), true)];
        let away: &[TurnedFace] = &[("f1", Some(Yes), false)];
        let spoke: &[TurnedFace] = &[("f1", Some(Yes), true)];
        assert_eq!(evidence(&[missed; 8]), (false, 0), "request 65");
        assert_eq!(evidence(&[beside; 4]), (false, 0));
        assert_eq!(evidence(&[still, missed, still, unjudged]), (false, 0));
        assert_eq!(evidence(&[away; 4]), (false, 0));
        assert_eq!(evidence(&[missed, spoke, missed, still]), (true, 1));
    }

    /// A face speaking in at least half of the line's looks spoke through
    /// it; one under half did not; two faces doing so are several.
    #[test]
    fn the_face_that_spoke_through_the_line_is_the_one_seen_speaking() {
        let (eyes, from, to) = seen(&[
            &[("f1", Yes), ("f2", No)],
            &[("f1", Yes), ("f2", Yes)],
            &[("f1", No), ("f2", No)],
            &[("f1", Yes), ("f2", Unknown)],
        ]);
        assert_eq!(eyes.speakers(from, to), ["f1"]);
        let (eyes, from, to) = seen(&[
            &[("f1", Yes), ("f2", Yes)],
            &[("f1", Yes), ("f2", Yes)],
            &[("f1", No), ("f2", No)],
        ]);
        assert_eq!(eyes.speakers(from, to), ["f1", "f2"]);
        let (eyes, from, to) = seen(&[&[("f1", No)], &[("f1", Unknown)], &[]]);
        assert!(eyes.speakers(from, to).is_empty());
        // Two looks are too few to say.
        let (eyes, from, to) = seen(&[&[("f1", Yes)], &[("f1", Yes)]]);
        assert!(eyes.speakers(from, to).is_empty());
    }

    /// #7442 / #7419: the eyes marked the face `yes` in 3 of a line's 8
    /// looks, `no` in 3 and left its mouth unread in 2 (as request 22 on
    /// lamp-52e6: "3 of 8"). Counted over every look, unread ones count
    /// against it, so no face was seen speaking it, though the faces topic
    /// had it speaking. With `PAI_SPEAKING_READ_LOOKS` the unread looks say
    /// nothing: it read `yes` in half the looks its mouth was read, so it
    /// spoke the line. A face read `yes` less often than `no` still did not,
    /// and too few looks are still too few.
    #[test]
    fn a_mouth_unread_in_some_looks_is_seen_speaking_by_its_read_looks() {
        let line: &[&[(&str, SpeakingState)]] = &[
            &[("f1", No)],
            &[("f1", Unknown)],
            &[("f1", No)],
            &[("f1", Yes)],
            &[("f1", Unknown)],
            &[("f1", Yes)],
            &[("f1", No)],
            &[("f1", Yes)],
        ];
        let (eyes, from, to) = seen(line);
        assert!(
            eyes.speakers_reading(from, to, false).is_empty(),
            "as before"
        );
        assert!(eyes.speakers(from, to).is_empty(), "as before");
        assert_eq!(eyes.speakers_reading(from, to, true), ["f1"]);
        // Read `yes` less often than `no`: not its line.
        let (eyes, from, to) = seen(&[
            &[("f1", No)],
            &[("f1", Yes)],
            &[("f1", Unknown)],
            &[("f1", No)],
        ]);
        assert!(eyes.speakers_reading(from, to, true).is_empty());
        // Never read: nothing seen.
        let (eyes, from, to) = seen(&[&[("f1", Unknown)][..]; 4]);
        assert!(eyes.speakers_reading(from, to, true).is_empty());
        // Two looks are still too few.
        let (eyes, from, to) = seen(&[&[("f1", Yes)], &[("f1", Unknown)]]);
        assert!(eyes.speakers_reading(from, to, true).is_empty());
        // Two faces read speaking in half their read looks are several.
        let (eyes, from, to) = seen(&[
            &[("f1", Yes), ("f2", Unknown)],
            &[("f1", Unknown), ("f2", Yes)],
            &[("f1", No), ("f2", No)],
            &[("f1", Yes), ("f2", Unknown)],
        ]);
        assert_eq!(eyes.speakers_reading(from, to, true), ["f1", "f2"]);
    }

    /// #7442, #7891: the speaking turned face's pitch and gaze over the
    /// line, the median pitch and most looks' gaze, not the newest look's:
    /// three looks head down to a phone (40 degrees) and a last one level
    /// (10) is head down; a face not turned to the lamp, or none given, is
    /// unknown.
    #[test]
    fn the_turned_faces_pose_is_read_over_the_line() {
        let eyes = SpeakingFaces::default();
        let from = Instant::now();
        let look = |index: u32, facing: bool, pitch: Option<f32>, looking: Option<bool>| {
            let mut seen = faces(&[("f1", Yes)]);
            seen.faces[0].facing = Some(facing);
            seen.faces[0].pitch = pitch;
            seen.faces[0].looking = looking;
            eyes.look(from + EVERY * index, Some((("b", index.into()), &seen)));
        };
        look(0, true, Some(0.25), Some(true));
        look(1, true, Some(0.75), None);
        look(2, false, Some(-0.9), Some(false));
        let to = from + EVERY * 3;
        // The eyes' `looking` is not read (#10529).
        assert_eq!(eyes.turned_pose_between(from, to), (Some(0.5), None, 2));
        assert_eq!(eyes.turned_pose_between(to, to), (None, None, 0));
        let phone = SpeakingFaces::default();
        let down = |index: u32, degrees: f32| {
            let mut seen = faces(&[("f1", Yes)]);
            seen.faces[0].facing = Some(true);
            seen.faces[0].pitch = Some(degrees.to_radians());
            phone.look(from + EVERY * index, Some((("b", index.into()), &seen)));
        };
        for (index, degrees) in [40.0, 40.0, 40.0, 10.0].into_iter().enumerate() {
            down(index as u32, degrees);
        }
        let (pitch, looking, looks) = phone.turned_pose_between(from, from + EVERY * 4);
        assert_eq!(
            (pitch.map(f32::to_degrees), looking, looks),
            (Some(40.0), None, 4)
        );
    }

    /// #10529: the eyes now fill `looking`, and the voice reads none of it
    /// yet: a speaker read looking away in every look gives
    /// no pose, holds nothing, and counts every turned look as facing, as
    /// when the eyes said nothing of it.
    #[test]
    fn the_eyes_looking_is_not_read_and_changes_no_line() {
        let eyes = SpeakingFaces::default();
        let unsaid = SpeakingFaces::default();
        let from = Instant::now();
        for index in 0..4u32 {
            for (eyes, looking) in [(&eyes, Some(false)), (&unsaid, None)] {
                let mut seen = faces(&[("f1", Yes)]);
                seen.faces[0].facing = Some(true);
                seen.faces[0].looking = looking;
                eyes.look(from + EVERY * index, Some((("b", index.into()), &seen)));
            }
        }
        let to = from + EVERY * 4;
        assert_eq!(eyes.turned_pose_between(from, to), (None, None, 0));
        assert_eq!(eyes.speaker_pose_between(from, to, true), (None, None, 0));
        assert_eq!(eyes.turned_speaking_facing_looks(from, to), 4);
        for (said, not) in [
            (
                eyes.turned_pose_between(from, to),
                unsaid.turned_pose_between(from, to),
            ),
            (
                eyes.speaker_pose_between(from, to, true),
                unsaid.speaker_pose_between(from, to, true),
            ),
        ] {
            assert_eq!(said, not);
        }
        assert_eq!(
            eyes.turned_speaking_facing_looks(from, to),
            unsaid.turned_speaking_facing_looks(from, to)
        );
    }

    /// Seventh's P2 on #7457: a bystander turned to the lamp, still and
    /// looking down, beside the speaker: the pose is the speaker's alone,
    /// pitch and gaze from the same face; two faces read speaking give none.
    #[test]
    fn the_pose_is_the_speaking_turned_faces_not_a_bystanders() {
        let eyes = SpeakingFaces::default();
        let from = Instant::now();
        let mut seen = faces(&[("f2", No), ("f1", Yes)]);
        for face in &mut seen.faces {
            face.facing = Some(true);
        }
        seen.faces[0].pitch = Some(0.8);
        seen.faces[0].looking = Some(false);
        seen.faces[1].pitch = Some(0.1);
        seen.faces[1].looking = Some(true);
        eyes.look(from, Some((("b", 0), &seen)));
        let to = from + EVERY;
        assert_eq!(eyes.turned_pose_between(from, to), (Some(0.1), None, 1));
        let both = SpeakingFaces::default();
        seen.faces[0].speaking.as_mut().unwrap().state = Yes;
        both.look(from, Some((("b", 0), &seen)));
        assert_eq!(both.turned_pose_between(from, to), (None, None, 0));
    }

    /// #7721: the speaker's pose over the line, turned to the lamp or not:
    /// most looks down is down (one level look among them changes nothing),
    /// most looks away is away; the only face in view, its mouth unread,
    /// is the speaker; a lone face read still, or no pose, is unknown.
    #[test]
    fn the_speakers_pose_is_read_over_the_line() {
        let eyes = SpeakingFaces::default();
        let from = Instant::now();
        let look = |eyes: &SpeakingFaces,
                    index: u32,
                    state: SpeakingState,
                    pitch: f32,
                    looking: Option<bool>| {
            let mut seen = faces(&[("f1", state)]);
            seen.faces[0].facing = Some(false);
            seen.faces[0].pitch = Some(pitch);
            seen.faces[0].looking = looking;
            eyes.look(from + EVERY * index, Some((("b", index.into()), &seen)));
        };
        look(&eyes, 0, Yes, 0.7, Some(false));
        look(&eyes, 1, Yes, 0.8, Some(false));
        look(&eyes, 2, Yes, 0.0, Some(true));
        let to = from + EVERY * 3;
        assert_eq!(
            eyes.speaker_pose_between(from, to, true),
            (Some(0.7), None, 3)
        );
        assert_eq!(
            eyes.turned_pose_between(from, to),
            (None, None, 0),
            "not turned"
        );
        let unread = SpeakingFaces::default();
        look(&unread, 0, Unknown, 0.7, None);
        assert_eq!(
            unread.speaker_pose_between(from, to, true),
            (Some(0.7), None, 1)
        );
        // Another voice in the conversation: the lone face's pose is not read.
        assert_eq!(
            unread.speaker_pose_between(from, to, false),
            (None, None, 0)
        );
        assert_eq!(
            eyes.speaker_pose_between(from, to, false),
            (Some(0.7), None, 3)
        );
        let still = SpeakingFaces::default();
        look(&still, 0, No, 0.7, Some(false));
        assert_eq!(still.speaker_pose_between(from, to, true), (None, None, 0));
        // Lost marks (the eyes' 90 degrees) are no pitch: unread.
        let lost = SpeakingFaces::default();
        look(&lost, 0, Yes, std::f32::consts::FRAC_PI_2, None);
        assert_eq!(lost.speaker_pose_between(from, to, true), (None, None, 0));
        assert_eq!(eyes.speaker_pose_between(to, to, true), (None, None, 0));
    }

    /// #7442: one `yes` in one or two looks is a face seen speaking; a mouth
    /// read still, never read, or no look at all is not. Turned only: the
    /// `yes` must be a face turned to the lamp (`seen` turns none).
    #[test]
    fn one_yes_in_a_short_line_is_a_face_seen_speaking() {
        let (eyes, from, to) = seen(&[&[("f1", No)], &[("f1", Yes)]]);
        assert!(eyes.seen_speaking_between(from, to, false));
        assert!(!eyes.seen_speaking_between(from, to, true), "not turned");
        for line in [&[&[("f1", No)][..]][..], &[&[("f1", Unknown)][..]], &[]] {
            let (eyes, from, to) = seen(line);
            assert!(!eyes.seen_speaking_between(from, to, false), "{line:?}");
        }
    }

    /// Only the line's own looks count, the eyes saying nothing counts as
    /// nobody speaking, and a look older than [`KEPT`] is gone.
    #[test]
    fn only_the_lines_own_looks_count_and_old_ones_go() {
        let eyes = SpeakingFaces::default();
        let start = Instant::now();
        let looked = |index: u32| start + EYES_EVERY * index;
        for index in 0..4u32 {
            eyes.look(
                looked(index),
                Some((("b", index.into()), &faces(&[("f1", Yes)]))),
            );
        }
        for index in 10..14u32 {
            eyes.look(looked(index), None);
        }
        assert!(eyes.speakers(looked(10), looked(14)).is_empty());
        assert_eq!(eyes.speakers(start, looked(4)), ["f1"]);
        eyes.look(start + KEPT + EYES_EVERY * 5, None);
        assert!(eyes.speakers(start, looked(4)).is_empty());
    }

    /// #2305's review: an id is kept with the eyes' boot, so the same
    /// passing id after the eyes start again is another; and a privacy
    /// change forgets every look.
    #[test]
    fn ids_keep_their_boot_and_a_privacy_change_forgets_them() {
        let eyes = SpeakingFaces::default();
        let start = Instant::now();
        for index in 0..3u32 {
            eyes.look(
                start + EVERY * index,
                Some((("a", index.into()), &faces(&[("f1", Yes)]))),
            );
        }
        for index in 3..6u32 {
            eyes.look(
                start + EVERY * index,
                Some((("b", index.into()), &faces(&[("f1", Yes)]))),
            );
        }
        let (first, second) = (start + EVERY * 2, start + EVERY * 3);
        assert_eq!(eyes.speakers(start, first), ["f1"]);
        eyes.forget();
        assert!(eyes.speakers(start, start + EVERY * 5).is_empty());
    }

    /// The reviewer on #2008: the eyes' one frame, read six times, is one
    /// look, too few to say who spoke; their silence read every 100 ms is
    /// one look each 500 ms. Three frames of the same face are enough.
    #[test]
    fn each_of_the_eyes_frames_counts_once() {
        let eyes = SpeakingFaces::default();
        let start = Instant::now();
        let speaking = faces(&[("f2", Yes)]);
        for read in 0..6u32 {
            eyes.look(start + EVERY * read, Some((("b", 7), &speaking)));
        }
        assert!(eyes.speakers(start, start + EVERY * 6).is_empty());
        let quiet = start + EVERY * 10;
        for read in 0..10u32 {
            eyes.look(quiet + EVERY * read, None);
        }
        assert!(eyes.speakers(quiet, quiet + EVERY * 4).is_empty());
        assert!(eyes.speakers(quiet, quiet + EVERY * 9).is_empty());
        let later = start + EVERY * 30;
        for frame in 8..11u64 {
            for read in 0..3u32 {
                let at = later + EYES_EVERY * (frame - 8) as u32 + EVERY * read;
                eyes.look(at, Some((("b", frame), &speaking)));
            }
        }
        assert_eq!(eyes.speakers(later, later + EYES_EVERY * 3), ["f2"]);
    }

    /// The rows of the rule: the known face alone speaking keeps the line
    /// theirs; another face, theirs and another together, an unknown known
    /// face, or the eyes now knowing someone else narrows it; nobody leaves
    /// it.
    #[test]
    fn a_line_is_someone_elses_when_any_other_face_spoke_it() {
        let lan = crate::remember::person_id("Lan");
        let known = || Some(("Lan".to_owned(), "f1".to_owned()));
        let ids = |ids: &[&str]| -> Vec<String> { ids.iter().map(|id| (*id).to_owned()).collect() };
        assert!(!someone_elses(&ids(&["f1"]), &lan, known()));
        assert!(someone_elses(&ids(&["f2"]), &lan, known()));
        assert!(someone_elses(&ids(&["f1", "f2"]), &lan, known()));
        assert!(someone_elses(&ids(&["f1"]), &lan, None));
        assert!(someone_elses(
            &ids(&["f1"]),
            &lan,
            Some(("Minh".to_owned(), "f1".to_owned()))
        ));
        assert!(!someone_elses(&ids(&[]), &lan, None));
        assert!(!someone_elses(&ids(&[]), &lan, known()));
    }

    /// The face is read with the name, only while fresh and only as a
    /// passing id; no face leaves no pair.
    #[test]
    fn the_known_face_is_read_with_the_name_and_only_as_an_id() {
        let known =
            std::env::temp_dir().join(format!("speaking-faces-known-{}", std::process::id()));
        crate::eyes_known::name(&known, "Lan", None);
        assert_eq!(known_with_face(&known), None);
        crate::eyes_known::face(&known, Some("f12"));
        assert_eq!(
            known_with_face(&known),
            Some(("Lan".to_owned(), "f12".to_owned()))
        );
        for wrong in ["12", "f", "fx1", "f12345678901", "Lan"] {
            crate::eyes_known::face(&known, Some(wrong));
            assert_eq!(known_with_face(&known), None, "{wrong}");
        }
    }

    /// lamp-06c1, 5 Nov, S4: the eyes' name goes stale once the face has
    /// left; the pair last read still names it for a line within the
    /// window after it left. Not once the face is out of the window, not
    /// for a face still in view the eyes stopped naming, not past
    /// [`NAMED_FOR`], and not after a privacy change ([`SpeakingFaces::forget`]).
    #[test]
    fn the_face_last_named_names_it_only_just_after_it_left() {
        let dir =
            std::env::temp_dir().join(format!("speaking-faces-lately-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let known = dir.join("known");
        let eyes = SpeakingFaces::default();
        let now = Instant::now();
        let at = |seconds: f32| now - Duration::from_secs_f32(seconds);
        eyes.look(at(6.0), Some((("b", 0), &faces(&[("f1", Yes)]))));
        std::thread::sleep(Duration::from_millis(5));
        crate::eyes_known::name(&known, "Lan", None);
        crate::eyes_known::face(&known, Some("f1"));
        let lan = Some(("Lan".to_owned(), "b/f1".to_owned()));
        // In view until 3 s ago, then gone; the eyes stop naming it.
        eyes.look(at(3.0), Some((("b", 1), &faces(&[("f1", No)]))));
        eyes.look(at(2.5), Some((("b", 2), &faces(&[]))));
        crate::eyes_known::nobody(&known);
        let to = Instant::now();
        assert_eq!(eyes.known_lately(&known, at(5.0), to), lan, "left 3 s ago");
        assert_eq!(
            eyes.known_lately(&known, at(2.0), to),
            None,
            "out of the window"
        );
        // Still in view, unnamed: the eyes' call.
        eyes.look(at(0.1), Some((("b", 3), &faces(&[("f1", No)]))));
        assert_eq!(eyes.known_lately(&known, at(5.0), to), None, "in view");
        eyes.look(Instant::now(), Some((("b", 4), &faces(&[]))));
        let later = Instant::now();
        assert_eq!(eyes.known_lately(&known, at(5.0), later), lan, "gone again");
        eyes.forget();
        assert_eq!(eyes.known_lately(&known, at(5.0), later), None, "forgotten");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// #5522: a 0.4 s "yes" spans two of the eyes' looks, under
    /// [`FEWEST_LOOKS`], so it is nobody's. With the short-line switch a face
    /// whose `yes` began in the line is its speaker. A face read `no` in
    /// the line, or any face reading `yes` before it (carried over from
    /// its own earlier talk by the eyes' 2 s window: the Reviewer-lead's P2
    /// on #5660), leaves it the room's; off is as before.
    #[test]
    fn a_short_line_is_judged_over_the_eyes_window_with_the_switch() {
        use SpeakingState::{No, Unknown, Yes};
        let face = |id: &str, state: SpeakingState| Face {
            pitch: None,
            looking: None,
            id: id.to_owned(),
            xmin: 0.1,
            ymin: 0.1,
            xmax: 0.3,
            ymax: 0.4,
            confidence: 1.0,
            yaw: None,
            facing: Some(true),
            speaking: Some(Speaking {
                state,
                score: 0.03,
                from: None,
            }),
            follows: None,
        };
        let start = Instant::now();
        // Looks every 250 ms from 0 to 2 s; the line is its last 0.4 s.
        let seen = |states_at: &dyn Fn(u64) -> Vec<(&'static str, SpeakingState)>| {
            let eyes = SpeakingFaces::default();
            for (seq, ms) in (0..=2000u64).step_by(250).enumerate() {
                let faces = Faces {
                    faces: states_at(ms)
                        .into_iter()
                        .map(|(id, state)| face(id, state))
                        .collect(),
                };
                eyes.look(
                    start + Duration::from_millis(ms),
                    Some((("b", seq as u64 + 1), &faces)),
                );
            }
            eyes
        };
        let (from, to) = (
            start + Duration::from_millis(1600),
            start + Duration::from_millis(2000),
        );
        let ids = |_: &Look, ids: &[String]| ids.to_vec();
        let on = |eyes: &SpeakingFaces| eyes.line_counted(from, to, (true, false), ids);
        let in_line = |ms: u64| ms >= 1600;

        // A listener still before the line says it: its `yes` begins in it.
        let onset = seen(&|ms| vec![("f1", if in_line(ms) { Yes } else { No })]);
        assert_eq!(
            onset.speakers(from, to),
            Speakers::new(),
            "off: two looks, the room's"
        );
        assert_eq!(
            onset.line_counted(from, to, (false, false), ids),
            Speakers::new(),
            "off: as before"
        );
        assert_eq!(on(&onset), vec!["f1".to_owned()], "on: theirs");

        let still = seen(&|_| vec![("f1", No)]);
        assert_eq!(on(&still), Speakers::new(), "a still face: the room's");

        let still_in_line = seen(&|ms| {
            vec![(
                "f1",
                if ms == 1750 {
                    No
                } else if in_line(ms) {
                    Yes
                } else {
                    No
                },
            )]
        });
        assert_eq!(on(&still_in_line), Speakers::new(), "read `no` in the line");

        let before_only = seen(&|ms| vec![("f1", if in_line(ms) { Unknown } else { Yes })]);
        assert_eq!(
            on(&before_only),
            Speakers::new(),
            "never `yes` in the line itself"
        );

        // The Reviewer-lead's P2 on #5660: A talks until 1.5 s and the eyes'
        // window carries its `yes` through the line; listener B, read still,
        // is too new in its own window to read anything but `unknown`.
        let carried = seen(&|ms| vec![("f1", Yes), ("f2", if in_line(ms) { Unknown } else { No })]);
        assert_eq!(
            on(&carried),
            Speakers::new(),
            "A's carried `yes`: the room's"
        );
        // Nobody else in view: an off-camera voice after A's talk is not A's.
        let alone = seen(&|_| vec![("f1", Yes)]);
        assert_eq!(
            on(&alone),
            Speakers::new(),
            "A alone, still `yes`: the room's"
        );
        // The cost: B's own onset with A's `yes` before it is the room's too.
        let both = seen(&|ms| vec![("f1", Yes), ("f2", if in_line(ms) { Yes } else { No })]);
        assert_eq!(on(&both), Speakers::new(), "another face's `yes` before");

        // Exactly the window long: judged on its own looks, as before.
        let edge = start;
        assert_eq!(to.duration_since(edge), SHORT_LINE_WINDOW);
        assert_eq!(
            alone.line_counted(edge, to, (true, false), ids),
            vec!["f1".to_owned()],
            "a 2 s line is not padded"
        );
        assert_eq!(
            alone.line_counted(edge, to, (true, false), ids),
            alone.line_counted(edge, to, (false, false), ids)
        );
    }
}
