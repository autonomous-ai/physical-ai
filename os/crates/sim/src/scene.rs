//! A desk played fast (Brain v3, the rig's part 1, `docs/brain-v3.md` "The test
//! rig"): a clock the test moves, and a scripted person who arrives, sits,
//! says a line, stands and leaves, played as the topics the detectors publish
//! today. No new message: the eyes' `humans/faces/tracked`, `eyes/near`,
//! `room/presence`, `room/activity` and `room/stood_up`, the voice's
//! `voice/heard`, and the name's `name/heard`, in the shapes those programs
//! use, so a reader that runs on a lamp reads the same here.
//!
//! **The clock.** [`Clock`] keeps the scene's time in a small file
//! (`monotonic_us`, `wall_ms`, the scene's boot id): the player moves it, and
//! every process of the virtual lamp that attaches to it ([`Clock::attach`])
//! reads the same time, so its bus ([`Clock::bus`]) stamps and judges messages
//! by it. The boot id is the scene's own, never the kernel's: on Linux (the
//! virtual lamp's container), a reader that has not attached judges a scene's
//! stamps as another boot's, expired, so a fast desk never passes for fresh in
//! a process on real time. Off Linux a reader knows no boot and judges by the
//! wall time instead, so there a scene is kept apart only while its wall time
//! is not the reader's.
//!
//! **The scene file.** One event per line, `TIME WORD [TEXT]`, in order;
//! `#` starts a comment. `TIME` is seconds (`90`, `2.5`) or `M:SS`. The words:
//! - `arrive`: a face comes into view, at the desk (`room/activity` `at_desk`), in the middle of the picture.
//!   `arrive left` and `arrive right`: it comes in at that side and is in the middle a second later, so the head has
//!   somewhere to turn. `arrive left stays` and `arrive right stays`: it stays at that side until they leave, as someone
//!   who sits down there, so a lamp that has to rise first still has somewhere to turn. `arrive left there` and
//!   `arrive right there`: it has a place in the room, so its place in the picture moves as the real `pai-body` turns the
//!   base: turned to them, the lamp has them in the middle, and turned past them, on the other side.
//! - `another arrives`, `another leaves`: a second face, smaller and at the right of the picture, as somebody who comes in
//!   further back. The words above and below are the first one's; with only the second there, somebody is there all the same.
//! - `another looks away`, `another looks back`: the second one's face turns from the lamp, or back to it.
//! - `another talks UNTIL`: the second one's lips move until then, as `talk` has the first one's. What is said is a `say` at
//!   its end, which names nobody: whose words they are is the lamp's to tell.
//! - `known ID`, `known nobody`: the eyes know their face as the person's with that id in memory from now on, or as nobody's
//!   (`eyes/known`). `another known ID`, `another known nobody`: the second face's.
//! - `photo NAME`: somebody has added the first face's from a photo, as `NAME`. The eyes answer for it as on a lamp
//!   (`eyes/known`, and `photo_*` on `eyes/who`): to be asked about, then known on a yes, gone on a no; and they
//!   tell `pai-memory` the name.
//!   With `--kit`, whose own stand-in answers on `eyes/who`, only beside `--eyes-by-scene`.
//! - `print KEY`: the first face's print is `KEY`'s from now on, whoever it is (it stays through `face new`, and the next
//!   `print` changes it). The scene's eyes then answer `remember` on `eyes/who` as a lamp's do: the face in view that said
//!   it is kept under the name, for that print. Each look after, a print kept under a name is known as memory's id for it
//!   (`person_id`, on `eyes/known`) and one kept under none as nobody: what `known` says is the eyes' own word then.
//!   `list` names everybody kept, and a print kept under another name is answered `known_as`. Same `--eyes-by-scene` as
//!   `photo`. Nothing is kept on disk: the scene is one run of the eyes.
//! - `pass UNTIL`: the time from now until then goes by at once, with nothing played in it: an hour or a night with nobody
//!   there, in a scene at real time. The scene's clock jumps, so what was said before it is that old after it.
//! - `part NAME failed`, `part NAME works`: a part of the lamp stops working, or works again (`diagnostics`), as `robot/health` has it from then on.
//! - `sit`: they sit down; the sitting is counted from here (`sitting_s`).
//! - `leans in`, `leans back`: they lean in close to the desk (`room/activity` `leaning_in`), or sit up again.
//! - `say TEXT`: they say `TEXT`, heard whole on `voice/heard`. One beginning
//!   with "Hey Lamp" or "Lamp" also sets off `name/heard`, as the name does.
//! - `stop sound`: a stop or a wait heard in the sound, before or without any words (`stop/heard`, as the stop model will
//!   say it), the model not telling which; `stop sound stop` and `stop sound pause`: it tells. Words, if any come, are a
//!   `say` after it.
//! - `stand`: they get up; `room/stood_up` with the sitting's length.
//! - `leave`: the face is gone; `room/presence` turns to nobody once
//!   `RoomPresence::SOMEONE_WITHIN_S` has passed, as the eyes say it.
//! - `talk UNTIL`: they talk from now until the scene time `UNTIL`, to the
//!   lamp or to someone: their face's `speaking` is yes for the span, as the
//!   eyes say it (`Face::speaking`), and the room's sound scores speech with
//!   each look, as the ears say it (`ears/classes`, what `pai-world` takes
//!   for someone talking, its `someone_talking`).
//! - `speak UNTIL TEXT`: they say `TEXT` over that span: their face speaks from now on, and the line has begun
//!   (`voice/heard`, not `finished` and with no words yet, which the stand-in voice says on `hearing/turn`); its words
//!   come at the scene time `UNTIL`, as a `say` does, but that there is a word in it is told 0.7 s after it began, as on a
//!   lamp (`hearing/turn`'s `words`), and the lamp's name at its beginning is heard as soon as it is said. A `say` is a line whose beginning and words are one moment.
//! - `pause WORDS`: in the middle of a `speak` they are quiet, with `WORDS` of it said so far (`hearing/line`, not `final` yet,
//!   as the ears say it at a pause): an answer can be begun there, before the line is over.
//! - `sound UNTIL`: a voice from now until then of which no word can be made out: their face speaks, and a line
//!   begins, as a `speak`'s does, and is over with no words. Over the lamp's words it cuts them.
//! - `laugh UNTIL`: they laugh from now until the scene time `UNTIL`: the
//!   room's sound scores laughter with each look, as the ears say it
//!   (`ears/classes`, clear of the lamp's own voice), what `pai-world` takes
//!   for a laugh in the room (`world/events` `laughed`, `world/state`
//!   `heard`; the Dec 22 build, piece 16).
//! - `music UNTIL`: music plays until then. The ears keep reporting through the quiet after it (`ears/classes`).
//! - `knock`: a short sound out of the room's quiet, as the ears say it (`ears/sudden`): a knock, a clap, something
//!   dropped.
//! - `air KEY=VALUE…`: what the air sensor reads from now on, said every 5 s as `pai-air` says it (`air/state`): `pm2_5`,
//!   `co2_ppm` and the others, each one not named unknown.
//! - `touch`: a hand laid on the lamp's head and, a look later, let go, as the controls say a tap (`controls/touch`, its
//!   `touch` and then its `tap`). The hand held there (`controls/touch_state`) is not played.
//! - `pat UNTIL`: a hand laid there strokes to and fro until then (`controls/pet`, with the pads' `controls/touch_state` all scene long).
//! - `does drink`, `does eat`, `does yawn`, `does stretch`, `does celebrate`: the eyes see them do it at the desk, once
//!   (`humans/doing`, `humans/doing_more`). Said again every 30 s while they sit, as `pai-seen` does.
//! - `phone UNTIL`: they are on the phone from now until then, as the eyes read it (`humans/doing_now`): every 5 s while they
//!   are in view, and `working` once it is over. To the lamp the words said meanwhile are like any others: `say` them too.
//! - `camera open`, `camera shut`: the privacy slide opened or closed, which the gate goes by (`gate/senses`), and with it
//!   the camera's newest frame, the kit's test picture, given to the stream on `camera/glimpse` by the eyes' own code.
//!   Before the first, no camera: the stream sees nothing. A scene with either plays at real time, since a permission's
//!   life is the host's.
//! - `camera thing`: from then on something new lies in that picture, low on its right.
//! - `camera film FOLDER`: from then on the camera shows a film: the folder's pictures, each a JPEG named by its
//!   millisecond in it (`0.jpg`, `200.jpg`), at the film's own pace. The last one stands. Each says a head that
//!   stands still, as whatever filmed it did, but for `lamp turns`. With `faces.jsonl` beside them
//!   (`pai-sim film-faces FOLDER`: the eyes' own code over each picture) the people in the film are the ones who are there,
//!   however many, and not the scene's; they stay where the picture has them, also when the head turns.
//! - `camera bare`: from then on that picture is as it was at the start.
//! - `far`, `near`: they stand across the room, their face a tenth of the picture tall, or at the desk again. Said after
//!   they arrive; whoever arrives is at the desk.
//! - `look away`, `look back`: their face turns from the lamp, or back to it
//!   (`Face::facing` and its `yaw`, as the eyes say it). A face looks at the
//!   lamp until it is told to look away.
//! - `lamp stands`, `lamp folds`: the lamp's own body, as `pai-body` says it
//!   (`body/joint_states`, `body/limits`), at the virtual body's measured
//!   counts (`servo::FC4B`), for a scene played without the real body: from
//!   then on, its pose with each look. No pose is said before the first.
//! - `lamp turns DEGREES`: its base stands so far from there, from then on and at once. The camera's picture is what the scene
//!   shows: a film whose picture turns along has to be made so, and its pictures say this pose from then on.
//!   A scene with none of these words passes on the real `pai-body`'s pose and
//!   limits, stamped with the scene's clock.
//! - `mute`, `unmute`: a person's mute, and its lift, asked of `pai-gate` as
//!   the button's (`gate/mute`). A `say` while muted is heard by nobody
//! - `update now`, `update auto`, `update over`: the updater's word on `update/status`, which no
//!   other program of the virtual lamp says. Somebody pressed Update now, or the lamp updates by
//!   itself, and the updater gives the lamp its moment; and the round is over. For Update now it asks
//!   `pai-act` to have it said, as the updater does (`from: "part"`), and takes that back at the end.
//!   Words that have begun by then are said to their end first, and the round is over with them.
//!   Nothing is updated, and nothing starts again
//! - `slide open`, `slide closed`: the lamp's privacy slide, moved. The
//!   player only leaves the word beside the clock ([`Clock::slide`]); the
//!   virtual lamp's stand-in voice (`voice/privacy`) and `controls/state`
//!   say it, so each topic keeps one writer. Before the first, a lamp with no
//!   slide, which reads open. Only the slide moves: the scene's eyes and ears
//!   go on, so what the lamp does with them shut is the lamp's to show.
//! - `remind AT TEXT`: a reminder of `TEXT`, set in the real `pai-schedule`
//!   at this event's time (`schedule/call`, `{"op":"set"}`, due in `AT` less
//!   now), so it falls due at the scene time `AT`. The schedule keeps the
//!   host's time, and it refuses a request stamped on another clock, so it is
//!   asked on a bus on real time, and a scene with a `remind` plays at real
//!   time (`--speed 1`, never faster).
//! - `end`: the scene ends here (else at its last event).
//!
//! In a fast scene the real voice can't hear a line: its microphone and its
//! capture go at real time. The lines reach the mind on a `--brain` lamp with
//! the stand-in voice (`brain.rs`).
//!
//! **The cadence**, as the programs publish on a lamp: a look every
//! [`LOOK_EVERY`] (faces and, while someone is in view, `eyes/near`),
//! `room/presence` and `room/activity` once a second and at once when they
//! change. Played as fast as it can go, ten minutes take a few seconds.
use crate::stimuli;
use pai_bus::service::{Client, Request, Server};
use pai_bus::{Bus, Publisher, Subscriber, Writer};
use pai_eyes::known_now::{KnownNow, Of, Waiters};
use pai_ipc::speak;
use pai_msgs::known::KnownAnswer;
use pai_msgs::{
    ActAskReply, ActProgress, ActRequest, ActStatus, Activity, AirState, BodyLimits, CallKind,
    DeskWork, Diagnostic, Doing, DoingNow, DoingsSeen, EyesNear, Face, Faces, FacesAged,
    GateMuteBy, GateMuteRequest, HeadPet, HumanDoing, HumanDoingMore, HumanDoingNow, JointLimits,
    JointState, Level, LipsRead, MusicStyle, MutedBy, NameHeard, OwnVoiceEvidence, RoomActivity,
    RoomPresence, SoundClasses, SoundScores, SoundWindow, Speaking, SpeakingFrom, SpeakingState,
    Speech, StoodUp, StopHeard, SuddenSound, TouchEvent, TouchState, UpdateRound, UpdateStatus,
    Voice, VoiceState,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Who says what a scene has of a part of the lamp ([`Act::Part`]), so that no program's own word is taken for it.
pub const PARTS_BY: &str = "sim_part";

/// How often the eyes look, as the stand-in in `people.rs` says it.
pub const LOOK_EVERY: Duration = Duration::from_millis(200);
/// `pai-air` reads its sensor so often.
const AIR_EVERY: Duration = Duration::from_secs(5);
/// How finely the scene's clock goes between two looks at real speed.
const CLOCK_STEP: Duration = Duration::from_millis(20);
/// The face's height as a share of the picture's, at the desk (`people.rs`'s
/// fixed face).
const FACE_SIZE: f32 = 0.6;
/// The same for somebody across the room (`far`).
const FAR_SIZE: f32 = 0.1;
/// How far to the side a face comes in (`arrive left`, `arrive right`), as a share of the picture's width: wholly in it.
const SIDE: f32 = 0.25;
/// How far to the side one with a place in the room comes in (`arrive left there`): about 137 counts of the base, 12 degrees,
/// so inside the 250 the gaze may take it, with room to go past them.
const THERE: f32 = 0.09;
/// The second face, `another arrives`: its left edge, its top and its size, as shares of the picture. Beside the first one's
/// place in the middle, and half its size.
const ANOTHER: [f32; 3] = [0.75, 0.25, 0.2];
/// What `blur` puts in the picture: its left edge, its top and its size. Its [`BLUR_SURE`] and its size are under what shows
/// someone (`pai_msgs`), as the faces found on an empty desk are.
const BLUR: [f32; 3] = [0.05, 0.3, 0.05];
const BLUR_SURE: f32 = 0.62;
/// How long a face that came in at the side stays there. The picture moves with the head, which has turned to it by then,
/// so it is in the middle after.
const COMES_IN_US: u64 = 1_000_000;
/// The scene's boot id: never a kernel's, so only an attached reader takes
/// its stamps.
pub const BOOT_ID: &str = "pai-sim-scene";

/// The virtual lamp's privacy slide, as a scene's `slide` word left it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slide {
    /// No `slide` word yet: a lamp with no slide, which reads open.
    NotWired,
    Open,
    Closed,
}

/// The scene's clock, kept in `path` so that other processes can read it.
#[derive(Clone, Debug)]
pub struct Clock {
    path: PathBuf,
}

/// What the clock file says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub monotonic_us: u64,
    pub wall_ms: u64,
}

impl Clock {
    /// A new clock at `path`, at monotonic `start_us` and wall `wall_ms`.
    pub fn create(path: &Path, start_us: u64, wall_ms: u64) -> io::Result<Self> {
        let clock = Self {
            path: path.to_owned(),
        };
        // No slide and no press of an earlier run's.
        clock.leave_slide(Slide::NotWired)?;
        clock.leave_press(None)?;
        clock.write(Reading {
            monotonic_us: start_us,
            wall_ms,
        })?;
        Ok(clock)
    }

    /// The clock another process made at `path`.
    pub fn attach(path: &Path) -> io::Result<Self> {
        let clock = Self {
            path: path.to_owned(),
        };
        clock.read()?;
        Ok(clock)
    }

    /// The time now, as the file says it.
    pub fn read(&self) -> io::Result<Reading> {
        let text = fs::read_to_string(&self.path)?;
        let mut words = text.split_whitespace();
        let mut number = || -> io::Result<u64> {
            words
                .next()
                .and_then(|word| word.parse().ok())
                .ok_or_else(|| io::Error::other("the scene clock's file is not two numbers"))
        };
        Ok(Reading {
            monotonic_us: number()?,
            wall_ms: number()?,
        })
    }

    /// Moves the clock on by `by`; a clock only goes forward.
    pub fn advance(&self, by: Duration) -> io::Result<Reading> {
        let now = self.read()?;
        let next = Reading {
            monotonic_us: now.monotonic_us + by.as_micros() as u64,
            wall_ms: now.wall_ms + by.as_millis() as u64,
        };
        self.write(next)?;
        Ok(next)
    }

    /// The clock at `since` after `from`, which is one of its own readings.
    fn stand_at(&self, from: Reading, since: Duration) -> io::Result<()> {
        self.write(Reading {
            monotonic_us: from.monotonic_us + since.as_micros() as u64,
            wall_ms: from.wall_ms + since.as_millis() as u64,
        })
    }

    fn write(&self, reading: Reading) -> io::Result<()> {
        // Whole or not at all: a reader never sees half a time.
        let temporary = self.path.with_extension("new");
        fs::write(
            &temporary,
            format!("{} {}\n", reading.monotonic_us, reading.wall_ms),
        )?;
        fs::rename(&temporary, &self.path)
    }

    /// The slide, as the scene last left it beside the clock. The virtual
    /// lamp's two writers of it read this at each step: the stand-in voice
    /// (`voice/privacy`) and `controls/state` (`controls.rs`).
    pub fn slide(&self) -> Slide {
        match fs::read_to_string(self.slide_path()).as_deref() {
            Ok("open") => Slide::Open,
            Ok("closed") => Slide::Closed,
            _ => Slide::NotWired,
        }
    }

    /// Leaves the slide's word beside the clock, for [`Self::slide`].
    pub(crate) fn leave_slide(&self, slide: Slide) -> io::Result<()> {
        let path = self.slide_path();
        let word = match slide {
            Slide::NotWired => {
                return match fs::remove_file(&path) {
                    Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                    _ => Ok(()),
                };
            }
            Slide::Open => "open",
            Slide::Closed => "closed",
        };
        let temporary = path.with_extension("new");
        fs::write(&temporary, word)?;
        fs::rename(&temporary, &path)
    }

    /// When the scene last pressed the button, by its own clock, for `controls/state` (`controls.rs`).
    pub fn pressed_us(&self) -> Option<u64> {
        fs::read_to_string(self.press_path()).ok()?.parse().ok()
    }

    /// Leaves the press beside the clock, for [`Self::pressed_us`].
    pub(crate) fn leave_press(&self, at_us: Option<u64>) -> io::Result<()> {
        let path = self.press_path();
        let Some(at_us) = at_us else {
            return match fs::remove_file(&path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            };
        };
        let temporary = path.with_extension("new");
        fs::write(&temporary, at_us.to_string())?;
        fs::rename(&temporary, &path)
    }

    fn press_path(&self) -> PathBuf {
        self.path.with_file_name("scene-press")
    }

    fn slide_path(&self) -> PathBuf {
        self.path.with_file_name("scene-slide")
    }

    /// The bus at `root`, on this clock: its stamps and its judging of
    /// others' stamps are the scene's time, with the scene's boot id.
    pub fn bus(&self, root: &Path) -> io::Result<Bus> {
        let (wall, monotonic) = (Arc::new(self.clone()), Arc::new(self.clone()));
        Ok(Bus::new(root)?
            .clocks(
                move || wall.read().map_or(0, |now| now.wall_ms),
                move || monotonic.read().map_or(0, |now| now.monotonic_us),
            )
            .boot_id(Some(BOOT_ID)))
    }
}

/// Where in the picture a face comes into view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ComesIn {
    #[default]
    Middle,
    Left,
    Right,
    /// In at the left, and there until they leave.
    StaysLeft,
    /// In at the right, and there until they leave.
    StaysRight,
    /// In at the left, at a place in the room: the picture moves with the head.
    ThereLeft,
    /// In at the right, at a place in the room: the picture moves with the head.
    ThereRight,
}

impl ComesIn {
    /// How far from the middle, as a share of the picture's width.
    fn side(self) -> f32 {
        match self {
            Self::Middle => 0.0,
            Self::Left | Self::StaysLeft => -SIDE,
            Self::Right | Self::StaysRight => SIDE,
            Self::ThereLeft => -THERE,
            Self::ThereRight => THERE,
        }
    }

    /// Whether the face stays where it came in.
    fn stays(self) -> bool {
        matches!(self, Self::StaysLeft | Self::StaysRight) || self.there()
    }

    /// Whether they have a place in the room, which the picture shows by where the head points.
    fn there(self) -> bool {
        matches!(self, Self::ThereLeft | Self::ThereRight)
    }
}

/// What the person does, or the lamp's own pose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Arrive(ComesIn),
    /// A second face in the picture (true), or gone from it.
    Another(bool),
    /// The second face turned away from the lamp (true), or back to it.
    AnotherLooksAway(bool),
    /// The second one talks until this scene time.
    AnotherTalks(Duration),
    Sit,
    LeansIn(bool),
    Say(String),
    /// The stop model hears a stop or a pause in the sound, and which, when it can tell.
    StopSound(Option<CallKind>),
    /// Talking until this scene time.
    Talk(Duration),
    /// Saying a line from now until this scene time, when its words are heard.
    Speak(Duration, String),
    /// Quiet in the middle of a line, with these of its words said.
    Pause(String),
    /// The lamp's name is heard in a line that is still being said ([`spoken_out`]): the line's words.
    Name(String),
    /// The first running word is heard in a line that is still being said ([`spoken_out`]).
    Word,
    /// A voice until this scene time of which no word can be made out.
    Sound(Duration),
    /// That voice is over ([`spoken_out`]).
    SoundOver,
    /// Laughing until this scene time.
    Laugh(Duration),
    /// On the phone until this scene time.
    Phone(Duration),
    /// Music in the room until this scene time.
    Music(Duration),
    /// A hand that strokes the lamp's head to and fro until this scene time.
    Pat(Duration),
    /// The eyes see them do this at the desk, once.
    Does(Seen),
    /// A short sudden sound in the room.
    Knock,
    /// What the air sensor reads from now on, in the words of the scene ([`stimuli::air_of`]).
    Air(String),
    /// A part of the lamp, by its name, and whether it works.
    Part(String, bool),
    /// A hand laid on the lamp's head for a moment.
    Touch,
    /// The camera's permission: open (true) or shut.
    Camera(bool),
    /// Something new lies in the camera's picture from now on.
    CameraThing,
    /// A film before the camera, from now on: the folder of its pictures.
    CameraFilm(PathBuf),
    CameraBare,
    Stand,
    Leave,
    /// Their face turned away from the lamp (true), or back to it.
    LookAway(bool),
    /// They stand across the room (true), or at the desk.
    Far(bool),
    /// The same face under a new id, as the eyes give one they lost and found again.
    NewFace,
    /// Somebody else's face, under the next id: the eyes read it as nobody's who was here before.
    OtherFace,
    /// The same for the second one's face: found again, under its next number.
    AnotherNew,
    /// Something small the detector takes for a face, and isn't sure of: there, under a number of its own, or gone.
    Blur(bool),
    /// From here on the eyes know the one in view: memory's id for them, or nobody they know.
    Known(Option<String>),
    /// The same of the second face.
    AnotherKnown(Option<String>),
    /// Their face was added from a photo, under this name.
    Photo(String),
    /// The first face's print is this one's from now on (`print KEY`).
    Print(String),
    /// The time until this scene time goes by at once.
    Pass(Duration),
    /// The lamp's body: standing (true) or folded.
    LampStands(bool),
    /// Its base turned so far from where it stands, in degrees.
    LampTurns(i16),
    /// The lamp's privacy slide, moved.
    Slide(Slide),
    /// Muted (true) by a person's hand, or open again.
    Mute(bool),
    /// The updater gives the lamp its moment, asked for so (`UpdateRound::asked`), or is over.
    Update(Option<&'static str>),
    /// The base's button pressed for a moment, which is a stop.
    Press,
    /// A hand takes the base and turns it, as `pai-sim push` does.
    Push,
    /// One of the lamp's programs killed and started again, as after a fault of its own.
    /// A program killed, and started again after so many seconds.
    Restart(String, u8),
    /// The program stands still for so many seconds and is there all the while, as one that hangs.
    Hang(String, u8),
    /// A reminder due at that scene time, of that text.
    Remind(Duration, String),
    End,
}

/// What the eyes can see somebody do at the desk, as `humans/doing` and `humans/doing_more` tell it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Drink,
    Eat,
    Yawn,
    Stretch,
    Celebrate,
}

/// One line of a scene: when, from the scene's start, and what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub at: Duration,
    pub act: Act,
}

/// How long after the name is said its sound is told, as `name/heard` says it (`ago_ms`).
const NAME_TOLD_AFTER_MS: u32 = 400;

/// How far into a line its first running word is told on a lamp (`hearing/turn`'s `words`): 0.69 s in the middle of 22 lines
/// begun into the lamp's voice, nine in ten within 1.02 s (#13392, 2 Jan).
const FIRST_WORD_AFTER: Duration = Duration::from_millis(700);

/// What `voice/heard` has of a line in which a word is heard and none is settled: no text, and not the empty one it begins with.
pub(crate) const A_WORD_SO_FAR: &str = " ";

/// When the name is told in a line said from `at` until `until`: as soon as it is said, which is as far into the line as it stands in
/// its letters, and not with the words at the line's end.
fn name_told(at: Duration, until: Duration, text: &str) -> Duration {
    let said = text.to_lowercase();
    let through = said.find("lamp").map_or(said.len(), |begins| begins + 4);
    let name_over = at + (until - at).mul_f64(through as f64 / said.len().max(1) as f64);
    (name_over + Duration::from_millis(NAME_TOLD_AFTER_MS.into())).min(until)
}

/// Each `speak`'s words, as the `say` they are at its end, its first running word and the lamp's name in it as they are heard, and each `sound`'s end, put among the
/// events there.
fn spoken_out(mut events: Vec<Event>) -> Result<Vec<Event>, String> {
    let mut spoken = Vec::new();
    for event in &events {
        match &event.act {
            Act::Speak(until, text) => {
                if calls_the_lamp(text) {
                    spoken.push(Event {
                        at: name_told(event.at, *until, text),
                        act: Act::Name(text.clone()),
                    });
                }
                if event.at + FIRST_WORD_AFTER < *until {
                    spoken.push(Event {
                        at: event.at + FIRST_WORD_AFTER,
                        act: Act::Word,
                    });
                }
                spoken.push(Event {
                    at: *until,
                    act: Act::Say(text.clone()),
                });
            }
            Act::Sound(until) => spoken.push(Event {
                at: *until,
                act: Act::SoundOver,
            }),
            Act::Pause(words) => {
                let within = |line: &Event| match &line.act {
                    Act::Speak(until, text) => {
                        line.at < event.at && event.at < *until && text.starts_with(words.as_str())
                    }
                    _ => false,
                };
                if !events.iter().any(within) {
                    return Err(
                        "a pause is in the middle of a speak, with its first words".to_owned()
                    );
                }
            }
            _ => {}
        }
    }
    for words in spoken {
        let place = events.partition_point(|event| event.at <= words.at);
        if events[..place].iter().any(|event| event.act == Act::End) {
            return Err("a speak or a sound ends after the scene does".to_owned());
        }
        events.insert(place, words);
    }
    Ok(events)
}

/// A scene's events from its text, in order; `Err` names the line.
pub fn parse(text: &str) -> Result<Vec<Event>, String> {
    let mut events: Vec<Event> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let bad = |why: &str| format!("line {}: {why}", number + 1);
        let (time, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let at = time_of(time).ok_or_else(|| bad("a time is seconds or M:SS"))?;
        let rest = rest.trim();
        let (word, text) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let act = match (word, text.trim()) {
            ("arrive", "") => Act::Arrive(ComesIn::Middle),
            ("arrive", "left") => Act::Arrive(ComesIn::Left),
            ("arrive", "right") => Act::Arrive(ComesIn::Right),
            ("arrive", "left stays") => Act::Arrive(ComesIn::StaysLeft),
            ("arrive", "right stays") => Act::Arrive(ComesIn::StaysRight),
            ("arrive", "left there") => Act::Arrive(ComesIn::ThereLeft),
            ("arrive", "right there") => Act::Arrive(ComesIn::ThereRight),
            ("another", "arrives") => Act::Another(true),
            ("another", "leaves") => Act::Another(false),
            ("another", "looks away") => Act::AnotherLooksAway(true),
            ("another", "looks back") => Act::AnotherLooksAway(false),
            ("another", talks) if talks.starts_with("talks") => {
                match talks.strip_prefix("talks ").and_then(time_of) {
                    Some(until) if until > at => Act::AnotherTalks(until),
                    _ => {
                        return Err(bad(
                            "another talks takes the time the talk ends, after its own",
                        ));
                    }
                }
            }
            ("another", "new") => Act::AnotherNew,
            ("blur", "") => Act::Blur(true),
            ("blur", "over") => Act::Blur(false),
            ("sit", "") => Act::Sit,
            ("leans", "in") => Act::LeansIn(true),
            ("leans", "back") => Act::LeansIn(false),
            ("say", text) if !text.is_empty() => Act::Say(text.to_owned()),
            ("stop", "sound") => Act::StopSound(None),
            ("stop", "sound stop") => Act::StopSound(Some(CallKind::Stop)),
            ("stop", "sound pause") => Act::StopSound(Some(CallKind::Pause)),
            ("talk", until) => match time_of(until) {
                Some(until) if until > at => Act::Talk(until),
                _ => return Err(bad("talk takes the time the talk ends, after its own")),
            },
            ("speak", rest) => {
                let (until, text) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                match (time_of(until), text.trim()) {
                    (Some(until), text) if until > at && !text.is_empty() => {
                        Act::Speak(until, text.to_owned())
                    }
                    _ => {
                        return Err(bad(
                            "speak takes the time the line ends, after its own, and its words",
                        ));
                    }
                }
            }
            ("pause", words) if !words.trim().is_empty() => Act::Pause(words.trim().to_owned()),
            ("sound", until) => match time_of(until) {
                Some(until) if until > at => Act::Sound(until),
                _ => return Err(bad("sound takes the time the sound ends, after its own")),
            },
            ("knock", "") => Act::Knock,
            ("air", reading) => match stimuli::air_of(reading) {
                Some(_) => Act::Air(reading.to_owned()),
                None => return Err(bad("air takes key=value words, as pm2_5=8 co2_ppm=700")),
            },
            ("part", rest) => match rest.split_once(' ') {
                Some((name, "failed")) if !name.is_empty() => Act::Part(name.to_owned(), false),
                Some((name, "works")) if !name.is_empty() => Act::Part(name.to_owned(), true),
                _ => {
                    return Err(bad(
                        "part takes a part's name and failed or works, as camera failed",
                    ));
                }
            },
            ("touch", "") => Act::Touch,
            ("camera", "open") => Act::Camera(true),
            ("camera", "shut") => Act::Camera(false),
            ("camera", "thing") => Act::CameraThing,
            ("camera", film)
                if film
                    .strip_prefix("film ")
                    .is_some_and(|at| !at.trim().is_empty()) =>
            {
                Act::CameraFilm(film["film ".len()..].trim().into())
            }
            ("camera", "bare") => Act::CameraBare,
            ("laugh", until) => match time_of(until) {
                Some(until) if until > at => Act::Laugh(until),
                _ => return Err(bad("laugh takes the time the laugh ends, after its own")),
            },
            ("phone", until) => match time_of(until) {
                Some(until) if until > at => Act::Phone(until),
                _ => return Err(bad("phone takes the time the call ends, after its own")),
            },
            ("music", until) => match time_of(until) {
                Some(until) if until > at => Act::Music(until),
                _ => return Err(bad("music takes the time the music ends, after its own")),
            },
            ("pat", until) => match time_of(until) {
                Some(until) if until > at => Act::Pat(until),
                _ => return Err(bad("pat takes the time the hand is gone, after its own")),
            },
            ("does", "drink") => Act::Does(Seen::Drink),
            ("does", "eat") => Act::Does(Seen::Eat),
            ("does", "yawn") => Act::Does(Seen::Yawn),
            ("does", "stretch") => Act::Does(Seen::Stretch),
            ("does", "celebrate") => Act::Does(Seen::Celebrate),
            ("remind", rest) => {
                let (due, text) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                match (time_of(due), text.trim()) {
                    (Some(due), text) if due > at && !text.is_empty() => {
                        Act::Remind(due, text.to_owned())
                    }
                    _ => {
                        return Err(bad(
                            "remind takes the time it falls due, after its own, and its text",
                        ));
                    }
                }
            }
            ("far", "") => Act::Far(true),
            ("near", "") => Act::Far(false),
            ("look", "away") => Act::LookAway(true),
            ("look", "back") => Act::LookAway(false),
            ("face", "new") => Act::NewFace,
            ("face", "other") => Act::OtherFace,
            ("known", "nobody") => Act::Known(None),
            ("known", id) if pai_msgs::known::is_person_id(id) => Act::Known(Some(id.to_owned())),
            ("another", "known nobody") => Act::AnotherKnown(None),
            ("another", known)
                if (known.strip_prefix("known ")).is_some_and(pai_msgs::known::is_person_id) =>
            {
                Act::AnotherKnown(known.strip_prefix("known ").map(str::to_owned))
            }
            ("photo", name) if !name.is_empty() => Act::Photo(name.to_owned()),
            ("print", key) if !key.is_empty() => Act::Print(key.to_owned()),
            ("pass", until) => match time_of(until) {
                Some(until) if until > at => Act::Pass(until),
                _ => return Err(bad("pass takes the time it goes on until, after its own")),
            },
            ("known", _) => {
                return Err(bad(
                    "known takes memory's id for a person, p- and 16 hex digits, or nobody",
                ));
            }
            ("slide", "open") => Act::Slide(Slide::Open),
            ("slide", "closed") => Act::Slide(Slide::Closed),
            ("update", "now") => Act::Update(Some(UpdateRound::ASKED_NOW)),
            ("update", "auto") => Act::Update(Some(UpdateRound::ASKED_AUTO)),
            ("update", "over") => Act::Update(None),
            ("mute", "") => Act::Mute(true),
            ("unmute", "") => Act::Mute(false),
            ("press", "") => Act::Press,
            ("push", "") => Act::Push,
            ("restart", rest) => {
                let (program, gone) = rest.split_once(' ').unwrap_or((rest, "0"));
                match gone.parse::<u8>() {
                    Ok(gone) if a_program(program) => Act::Restart(program.to_owned(), gone),
                    _ => {
                        return Err(bad(
                            "restart takes one of the lamp's programs, and the seconds it is gone, as pai-mind 5",
                        ));
                    }
                }
            }
            ("hang", rest) => match rest
                .split_once(' ')
                .map(|(name, stands)| (name, stands.parse()))
            {
                Some((program, Ok(stands @ 1..))) if a_program(program) => {
                    Act::Hang(program.to_owned(), stands)
                }
                _ => {
                    return Err(bad(
                        "hang takes one of the lamp's programs and the seconds it stands still, as pai-world 5",
                    ));
                }
            },
            ("lamp", "stands") => Act::LampStands(true),
            ("lamp", "folds") => Act::LampStands(false),
            ("lamp", turns) if turns.starts_with("turns ") => {
                let degrees = turns["turns ".len()..].trim().parse::<i16>().ok();
                Act::LampTurns(
                    degrees
                        .filter(|degrees| (-150..=150).contains(degrees))
                        .ok_or_else(|| {
                            bad("lamp turns takes whole degrees, at most 150 to a side")
                        })?,
                )
            }
            ("stand", "") => Act::Stand,
            ("leave", "") => Act::Leave,
            ("end", "") => Act::End,
            _ => {
                return Err(bad(
                    "the words are arrive, arrive left, arrive right, arrive left stays, arrive right stays, arrive left there, arrive right there, another arrives, another leaves, another looks away, another looks back, another talks UNTIL, another new, blur, blur over, sit, leans in, leans back, say TEXT, stop sound, stop sound stop, stop sound pause, talk UNTIL, speak UNTIL TEXT, pause WORDS, sound UNTIL, laugh UNTIL, phone UNTIL, music UNTIL, knock, touch, pat UNTIL, does drink, does eat, does yawn, does stretch, does celebrate, camera open, camera shut, camera thing, look away, look back, face new, face other, known ID, known nobody, another known ID, another known nobody, photo NAME, print KEY, pass UNTIL, stand, leave, lamp stands, lamp folds, slide open, slide closed, mute, unmute, press, restart PROGRAM, restart PROGRAM SECONDS, push, hang PROGRAM SECONDS, remind AT TEXT and end",
                ));
            }
        };
        if events.last().is_some_and(|last| last.at > at) {
            return Err(bad("the events go in order of time"));
        }
        events.push(Event { at, act });
    }
    if events.is_empty() {
        return Err("a scene has at least one event".to_owned());
    }
    spoken_out(events)
}

/// Whether `word` is a program's name, as `pai-mind`: it names a file beside the clock ([`again_path`]).
fn a_program(word: &str) -> bool {
    word.strip_prefix("pai-").is_some_and(|name| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
    })
}

/// The file in the lamp's folder `dir` that has `program` killed and started again by the shell it
/// runs under (`main.rs` `watched`), which takes the file away. In it: how many seconds it is gone, or `hang` and how many it stands still.
pub fn again_path(dir: &Path, program: &str) -> PathBuf {
    dir.join(format!("again-{program}"))
}

/// `90`, `2.5` or `1:30`, as a time from the scene's start.
fn time_of(word: &str) -> Option<Duration> {
    let seconds = match word.split_once(':') {
        Some((minutes, seconds)) => {
            minutes.parse::<u64>().ok()? as f64 * 60.0 + seconds.parse::<f64>().ok()?
        }
        None => word.parse::<f64>().ok()?,
    };
    (seconds.is_finite() && seconds >= 0.0).then(|| Duration::from_secs_f64(seconds))
}

/// The sound of the lamp's name, as the name's own model tells it.
fn name_heard() -> NameHeard {
    NameHeard {
        hearing: 0,
        score: 0.95,
        ago_ms: NAME_TOLD_AFTER_MS,
        rising: false,
        greeted: None,
    }
}

/// Whether a line calls the lamp by its name at its start, as `pai-name`
/// would hear it.
pub(crate) fn calls_the_lamp(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    matches!(words.as_slice(), [first, ..] if first == "lamp")
        || matches!(words.as_slice(), [first, second, ..] if first == "hey" && second == "lamp")
}

/// The lips of somebody in view against the sound, as the eyes read them: once a second, over that second.
#[derive(Clone, Debug, Default)]
struct Lips {
    /// When the second being read began, how much of it they have talked, and the last look in it.
    began_us: u64,
    talked_us: u64,
    looked_us: u64,
    read: Option<LipsRead>,
}

impl Lips {
    /// What a second scores in which they talk all through, and one in which they are still.
    const TALKS: f32 = 1.5;
    const STILL: f32 = -2.5;

    /// A look at `now_us`, since the last of which they have been talking or not: the newest second read.
    fn look(&mut self, talking: bool, now_us: u64) -> Option<LipsRead> {
        const SECOND_US: u64 = 1_000_000;
        if now_us.saturating_sub(self.looked_us) >= SECOND_US {
            // Out of view until now.
            *self = Self {
                began_us: now_us,
                looked_us: now_us,
                ..Self::default()
            };
        }
        let end_us = self.began_us + SECOND_US;
        if talking {
            self.talked_us += now_us.min(end_us) - self.looked_us;
        }
        self.looked_us = now_us;
        if now_us >= end_us {
            let share = self.talked_us as f32 / SECOND_US as f32;
            let fit = Self::STILL + (Self::TALKS - Self::STILL) * share;
            self.read = Some(LipsRead { fit, end_us });
            self.began_us = end_us;
            self.talked_us = if talking { now_us - end_us } else { 0 };
        }
        self.read
    }
}

/// The person as the detectors see them now.
#[derive(Clone, Debug, Default)]
struct Person {
    in_view: bool,
    /// When they came into view, and when they sat, by the scene's monotonic clock (us).
    arrived_us: Option<u64>,
    /// Where across the picture the face came in, for the first [`COMES_IN_US`], or for good ([`ComesIn::stays`]).
    came_in_at: ComesIn,
    sat_us: Option<u64>,
    leans_in: bool,
    /// When a face was last seen or a line last heard: what `room/presence` counts from.
    last_us: Option<u64>,
    /// Talking until then, by the scene's monotonic clock (us).
    talking_until_us: Option<u64>,
    /// How their lips fit the sound, a second at a time.
    lips: Lips,
    /// Laughing until then, by the scene's monotonic clock (us).
    laughing_until_us: Option<u64>,
    /// On the phone until then, by the scene's monotonic clock (us).
    phoning_until_us: Option<u64>,
    /// What they were seen doing since they sat down.
    done: Done,
    /// Turned away from the lamp (`look away`), until `look back`.
    looking_away: bool,
    /// Across the room (`far`), until `near` or until they arrive anew.
    far: bool,
    /// When they were seen turned to the lamp, for a line's `faced`.
    faced: pai_msgs::FacedLooks,
    /// Where the base pointed as they came in, for one with a place in the room.
    yaw_at_arrival: Option<f64>,
    /// Which id the eyes have for the face: one more at each `face new`.
    face: u32,
    /// It is somebody else's than every one before it (`face other`), and when it was in view first.
    other: Option<Option<u64>>,
    /// A second face is in the picture too (`another arrives`).
    another: bool,
    /// Since when, by the scene's monotonic clock (us).
    another_since_us: Option<u64>,
    /// It is turned away from the lamp (`another looks away`).
    another_away: bool,
    /// It talks until then, by the scene's monotonic clock (us).
    another_talks_until_us: Option<u64>,
    /// The second one's lips.
    another_lips: Lips,
    /// Which id the eyes have for the second face: one more at each `another new`.
    another_face: u32,
    /// Something that is no face is in the picture (`blur`), and how many there have been.
    blur: bool,
    blurs: u32,
    /// Whose the first face is, by memory's id (`known ID`).
    known: Option<String>,
    /// Whose the second one is.
    another_known: Option<String>,
    /// The name the first face was added under from a photo, not agreed to yet, and whether its person
    /// was asked.
    photo: Option<(String, bool)>,
    /// The name it was kept under, once they said yes.
    named: Option<String>,
    /// Whose the first face's print is (`print KEY`).
    print: Option<String>,
}

/// What somebody was seen doing in this sitting, as `pai-seen` counts it: when last, and how often.
#[derive(Clone, Copy, Debug, Default)]
struct Done {
    drank: (u64, u32),
    ate: (u64, u32),
    yawned: (u64, u32),
    stretched: (u64, u32),
    celebrated: (u64, u32),
}

impl Done {
    fn does(&mut self, what: Seen, now_us: u64) {
        let one = match what {
            Seen::Drink => &mut self.drank,
            Seen::Eat => &mut self.ate,
            Seen::Yawn => &mut self.yawned,
            Seen::Stretch => &mut self.stretched,
            Seen::Celebrate => &mut self.celebrated,
        };
        *one = (now_us, one.1 + 1);
    }

    /// The two messages of it, `now_us`, for somebody who sat down at `sat_us`.
    fn told(&self, sat_us: u64, now_us: u64) -> (HumanDoing, HumanDoingMore) {
        let ago = |at: u64| (now_us.saturating_sub(at) / 1_000_000) as u32;
        // What wasn't seen counts from the sitting's beginning.
        let since = |one: (u64, u32)| ago(if one.1 > 0 { one.0 } else { sat_us });
        let kinds = [
            (self.drank, Doing::Drinking),
            (self.ate, Doing::Eating),
            (self.stretched, Doing::Break),
        ];
        let last = (kinds.iter().filter(|((_, times), _)| *times > 0))
            .max_by_key(|((at, _), _)| *at)
            .map_or(Doing::Nothing, |(_, kind)| *kind);
        let tired = self.yawned.max(self.stretched);
        let doing = HumanDoing {
            drank_s_ago: since(self.drank),
            ate_s_ago: since(self.ate),
            break_s_ago: since(self.stretched),
            last,
            confidence: if last == Doing::Nothing { 0.0 } else { 0.9 },
            seen: Some(DoingsSeen {
                looked_s: ago(sat_us),
                // As the lamp's: some eight seconds of each minute.
                watched_s: Some(ago(sat_us) / 7),
                drank: self.drank.1 > 0,
                ate: self.ate.1 > 0,
                broke: self.stretched.1 > 0,
            }),
        };
        let more = HumanDoingMore {
            tired_s_ago: since(tired),
            tired_seen: self.yawned.1 + self.stretched.1,
            drank_seen: self.drank.1,
            ate_seen: self.ate.1,
            desk_work_s_ago: ago(sat_us),
            desk_work: DeskWork::Nothing,
            desk_s: 0,
            celebrate_seen: self.celebrated.1,
            yawn_seen: self.yawned.1,
            yawn_s_ago: since(self.yawned),
            stretch_seen: self.stretched.1,
            stretch_s_ago: since(self.stretched),
        };
        (doing, more)
    }
}

/// Whose face it is, asked and answered on `eyes/known` as the eyes do it, by their own code: only for a scene with a `known` word.
struct Known {
    waits: Server,
    /// `eyes/who`, for a scene with a `photo` or `print` word alone: the kit's own stand-in has it otherwise.
    asks: Option<Server>,
    /// The names kept by `remember`, by print: the eyes' people file.
    kept: std::collections::BTreeMap<String, String>,
    now: KnownNow,
    waiters: Waiters<Request>,
    /// Who was in view and known at the last look, and when that was last matched.
    said: Option<(String, String, Instant)>,
}

impl Known {
    fn on(bus: &Bus, photo: bool) -> io::Result<Self> {
        let (service, kind) = (pai_msgs::known::KNOWN_SERVICE, pai_msgs::known::KNOWN_TYPE);
        let who = (pai_msgs::known::WHO_SERVICE, pai_msgs::known::WHO_TYPE);
        Ok(Self {
            waits: Server::bind_private(bus, service, kind, "eyes", &[Writer::same_user()])?,
            asks: photo
                .then(|| Server::bind_private(bus, who.0, who.1, "eyes", &[Writer::same_user()]))
                .transpose()?,
            now: KnownNow::default(),
            waiters: Waiters::default(),
            said: None,
            kept: Default::default(),
        })
    }

    /// One look: whose the face in view is, matched again as often as the eyes do, and the waits that came in or are due.
    fn look(&mut self, here: Option<(String, String)>, another: Option<(String, String)>) {
        self.now
            .keep_others(another.into_iter().collect(), Instant::now());
        let same = match (&self.said, &here) {
            (Some((face, id, at)), Some(here)) => {
                (face, id) == (&here.0, &here.1) && at.elapsed() < pai_msgs::known::RECOGNISE_EVERY
            }
            (None, None) => true,
            _ => false,
        };
        if !same {
            let (face, id) = here.clone().unzip();
            // The eyes keep a name with an id. This one is nobody's, and `pai-world` is told none.
            self.now
                .keep(id.as_ref().map(|_| "scene"), id.as_deref(), face.as_deref());
            self.said = here.map(|(face, id)| (face, id, Instant::now()));
        }
        let waits = &mut self.waits;
        let mut answer = |call: Request, said: KnownAnswer| {
            let said = serde_json::to_value(&said).map_err(|error| error.to_string());
            let _ = waits.reply(call, said);
        };
        self.waiters.turn(&self.now, Instant::now(), &mut answer);
        while let Ok(Some(call)) = self.waits.recv(Duration::ZERO) {
            let after = match call.body.get(pai_msgs::known::KNOWN_WAIT) {
                Some(after) => after.as_u64(),
                None => {
                    let _ = self
                        .waits
                        .reply(call, Ok(json!({"error": "not_understood"})));
                    continue;
                }
            };
            let waits = &mut self.waits;
            let added = self.waiters.add(
                call,
                Of::Voice,
                after,
                &self.now,
                Instant::now(),
                &mut |call, said| {
                    let said = serde_json::to_value(&said).map_err(|error| error.to_string());
                    let _ = waits.reply(call, said);
                },
            );
            if let Err(call) = added {
                let _ = self.waits.reply(call, Ok(json!({"error": "busy"})));
            }
        }
        // No answer is given again: who is known may have changed since.
        self.waits.forget_kept();
    }

    /// The asks about a face from a photo, for the first face, `face` while it is in view: answered as
    /// the eyes answer them (`pai-eyes`' `photo_*`). A yes makes it known.
    fn photo(&mut self, person: &mut Person) {
        let Self {
            asks, kept: prints, ..
        } = self;
        let Some(asks) = asks.as_mut() else {
            return;
        };
        let here = person.in_view;
        let face = format!("scene{}", person.face);
        while let Ok(Some(call)) = asks.recv(Duration::ZERO) {
            let name = |ask: &str| call.body[ask].as_str().map(str::to_owned);
            let kept = person.photo.clone().filter(|_| here);
            let is = |said: Option<String>| {
                said.is_some() && said == kept.as_ref().map(|one| one.0.clone())
            };
            let answer = if call.body["list"] == true {
                // Everybody the eyes have a name for, as they tell it to `pai-memory`.
                let photo = person.named.clone().zip(person.known.clone());
                let remembered = prints
                    .values()
                    .map(|name| (name.clone(), pai_msgs::known::person_id(name)));
                let (names, ids): (Vec<_>, Vec<_>) = photo.into_iter().chain(remembered).unzip();
                json!({"people": names, "ids": ids})
            } else if let Some(called) = name("remember") {
                // Of the face in view that said it, and its print alone, as `remember_face` asks it (contract 0.351).
                let print = person
                    .print
                    .clone()
                    .filter(|_| here && call.body["of"]["face"] == face.as_str());
                let had = print.as_ref().and_then(|print| prints.get(print));
                match (print, had) {
                    (None, _) => json!({"error": "not_in_the_scene"}),
                    (Some(_), Some(had)) if had.eq_ignore_ascii_case(&called) => {
                        json!({"remembered": had, "already": true})
                    }
                    (Some(_), Some(had)) if call.body["replace"] != true => {
                        json!({"known_as": had})
                    }
                    (Some(print), _) => {
                        prints.insert(print, called.clone());
                        json!({"remembered": called})
                    }
                }
            } else if call.body["photo_here"] == true {
                let (name, asked) = kept.unzip();
                json!({"photo_here": name, "asked": asked})
            } else if is(name("photo_asked")) {
                person.photo = kept.map(|(name, _)| (name, true));
                json!({"asked": true})
            } else if is(name("photo_yes")) {
                person.photo = None;
                person.named = name("photo_yes");
                person.known = name("photo_yes").map(|name| pai_msgs::known::person_id(&name));
                json!({"remembered": name("photo_yes")})
            } else if is(name("photo_no")) {
                person.photo = None;
                json!({"let_go": true})
            } else {
                json!({"error": "not_in_the_scene"})
            };
            let _ = asks.reply(call, Ok(answer));
        }
        asks.forget_kept();
        // A print says whose the face is: the eyes know it by the name kept for it, or as nobody.
        if let Some(print) = &person.print {
            person.known = prints
                .get(print)
                .map(|name| pai_msgs::known::person_id(name));
        }
        let photo = person.photo.as_ref().filter(|_| here);
        let photo = photo.map(|(_, asked)| (face.as_str(), *asked));
        self.now.keep_photo(photo, Instant::now());
    }
}

/// A publisher whose headers say the scene's clock (`clock`: the scene's boot
/// id), so a reader judges its stamps by the scene's time, and a reader on
/// real time takes them as another boot's.
fn stamped(publisher: io::Result<Publisher>) -> io::Result<Publisher> {
    let mut publisher = publisher?;
    publisher.stamp_monotonic_clock();
    Ok(publisher)
}

/// The detectors' publishers, on the scene's bus.
struct Out {
    faces: Publisher,
    near: Publisher,
    presence: Publisher,
    activity: Publisher,
    stood: Publisher,
    heard: Publisher,
    name: Publisher,
    /// The body's, made at the first `lamp` word: `body/joint_states`, `body/limits`.
    body: Option<(Publisher, Publisher)>,
    /// The ears' room sound, said while someone talks.
    ears: Publisher,
    /// `stop/heard`, only for a scene with a `stop sound`.
    stop: Option<Publisher>,
    /// `ears/sudden`, only for a scene with a `knock`.
    sudden: Option<Publisher>,
    /// `air/state`, only for a scene with an `air`.
    air: Option<Publisher>,
    /// `controls/touch`, only for a scene with a `touch`.
    touch: Option<Publisher>,
    /// `controls/pet`, only for a scene with a `pat`.
    pet: Option<Publisher>,
    /// `controls/touch_state`, for the same scene: the head's pads, free or under that hand.
    pads: Option<Publisher>,
    /// `humans/doing` and `humans/doing_more`, only for a scene with a `does`.
    doing: Option<(Publisher, Publisher)>,
    /// `humans/doing_now`, only for a scene with a `phone`, and what it last said and when.
    doing_now: Option<(Publisher, Option<(DoingNow, u64)>)>,
    /// The camera, only for a scene with a `camera` word.
    camera: Option<Camera>,
    /// Who asks the gate for a mute, made at the first `mute` or `unmute`.
    mute: Option<pai_controls::mute_ask::Asker>,
    /// `update/status`, made at the first `update`.
    update: Option<Publisher>,
    /// The updater's line asked for and not taken back yet.
    telling: Option<Telling>,
}

/// The updater's moment for the lamp to say that it goes (`pai_update::update_now::GIVE_WAY_MOST`).
const UPDATE_MOMENT_US: u64 = 10_000_000;
/// How long the voice rests before the updater takes it for quiet (`pai_update::update_now::GIVE_WAY_QUIET`).
const UPDATE_QUIET_US: u64 = 3_000_000;

/// What the updater keeps of the line it asked for (`pai_update::round::Run::give_way`).
struct Telling {
    id: String,
    /// Whether `pai-act` refused it.
    refused: std::sync::mpsc::Receiver<bool>,
    /// `act/progress`, listened to since before it was asked.
    goes: Subscriber,
    /// When the voice last did anything but rest (`voice/state`), and whether it does so now.
    voice: Subscriber,
    busy_us: Option<u64>,
    busy: bool,
    /// How it goes, as last told.
    status: Option<ActStatus>,
    /// The scene's `update over` came while its words were being said, or before the voice was quiet: when the
    /// updater goes at the latest, though they haven't begun.
    over_us: Option<u64>,
}

impl Telling {
    fn listen(&mut self, now_us: u64) {
        while let Ok(Some(message)) = self.goes.recv(Duration::ZERO) {
            if let Ok(act) = message.parse::<ActProgress>()
                && act.id == self.id
                && act.status != ActStatus::Waits
            {
                self.status = Some(match act.status {
                    ActStatus::Stopped => ActStatus::Failed,
                    status => status,
                });
                if act.status == ActStatus::Started {
                    // The silence before its words isn't the one after them.
                    self.busy_us = Some(now_us);
                }
            }
        }
        if self.refused.try_recv() == Ok(true) {
            self.status = Some(ActStatus::Failed);
        }
        while let Ok(Some(message)) = self.voice.recv(Duration::ZERO) {
            if let Ok(said) = message.parse::<VoiceState>() {
                self.busy = said.state != Voice::Resting;
                self.busy_us = self.busy.then_some(now_us).or(self.busy_us);
            }
        }
        if self.busy {
            self.busy_us = Some(now_us);
        }
    }

    /// Whether the voice has rested long enough to be quiet.
    fn quiet(&self, now_us: u64) -> bool {
        self.busy_us
            .is_none_or(|busy_us| now_us.saturating_sub(busy_us) >= UPDATE_QUIET_US)
    }

    /// Whether its words are being said now. Silent though nobody told their end, as when `pai-act` started again
    /// meanwhile, there is no sentence left to cut.
    fn saying(&self, now_us: u64) -> bool {
        self.status == Some(ActStatus::Started) && !self.quiet(now_us)
    }

    /// Whether the updater goes now, `update over` being past.
    fn goes_now(&self, now_us: u64) -> bool {
        let ended = matches!(self.status, Some(ActStatus::Done | ActStatus::Failed));
        !self.saying(now_us)
            && self
                .over_us
                .is_some_and(|over_us| ended || now_us >= over_us)
    }
}

impl Out {
    fn on(bus: &Bus) -> io::Result<Self> {
        let mut presence = stamped(bus.publisher_declared(
            RoomPresence::TOPIC,
            &RoomPresence::declaration(),
            "eyes",
        ))?;
        presence.expires_after(Some(RoomPresence::LASTS));
        Ok(Self {
            faces: stamped(bus.publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes"))?,
            near: stamped(bus.publisher_declared(
                EyesNear::TOPIC,
                &EyesNear::declaration(),
                "eyes",
            ))?,
            presence,
            activity: stamped(bus.publisher_declared(
                RoomActivity::TOPIC,
                &RoomActivity::declaration(),
                "eyes",
            ))?,
            stood: stamped(bus.publisher_declared(
                StoodUp::TOPIC,
                &StoodUp::declaration(),
                "eyes",
            ))?,
            heard: stamped(bus.publisher_declared(
                Speech::TOPICS[0],
                &Speech::declaration(),
                "voice",
            ))?,
            stop: None,
            sudden: None,
            air: None,
            touch: None,
            pet: None,
            pads: None,
            doing: None,
            doing_now: None,
            camera: None,
            name: stamped(bus.publisher_declared(
                NameHeard::TOPIC,
                &NameHeard::declaration(),
                "name",
            ))?,
            body: None,
            mute: None,
            update: None,
            telling: None,
            ears: stamped(bus.publisher_declared(
                SoundClasses::TOPIC,
                &SoundClasses::declaration(),
                "ears",
            ))?,
        })
    }
}

/// The body's two publishers: `body/joint_states`, `body/limits`, in a scene played at `speed` ([`play_paced`]).
fn body_publishers(bus: &Bus, speed: Option<f64>) -> io::Result<(Publisher, Publisher)> {
    let mut joints =
        stamped(bus.publisher_declared(JointState::TOPIC, &JointState::declaration(), "body"))?;
    joints.expires_after(joints_last(speed));
    Ok((
        joints,
        stamped(bus.publisher_declared(BodyLimits::TOPIC, &BodyLimits::declaration(), "body"))?,
    ))
}

/// The real `pai-body` beside the scene: its pose and limits passed on, stamped with the scene's clock. It says them on the
/// host's clock, which `pai-posture` leaves on a scene (a scene's own `lamp stands` must not mix with the real servos'), so
/// a scene that says nothing of the body has no posture without this. Never made for a scene with a `lamp` word.
struct RealBody {
    joints: Subscriber,
    limits: Subscriber,
    newest_limits: Option<BodyLimits>,
    limits_said: Option<u64>,
    /// The base's yaw as last said, in radians, and when the body said it, by the wall clock: its other
    /// stamp counts from its own start.
    yaw: Option<(f64, u64)>,
}

impl RealBody {
    /// Reads `host`, the lamp's bus on the host's clock.
    fn on(host: &Bus) -> io::Result<Self> {
        let limits = host.subscribe_typed(BodyLimits::TOPIC, "scene", BodyLimits::TYPE)?;
        Ok(Self {
            joints: host.subscribe_typed(JointState::TOPIC, "scene", JointState::TYPE)?,
            limits,
            // Said every ten seconds: the kept one, so the first look has it.
            newest_limits: host
                .latest(BodyLimits::TOPIC)?
                .filter(Self::its_own)
                .and_then(|message| message.parse().ok()),
            limits_said: None,
            yaw: None,
        })
    }

    /// Whether the real body said it, not a scene.
    fn its_own(message: &pai_bus::Message) -> bool {
        message.header.clock.as_deref() != Some(BOOT_ID)
    }

    /// The newest of what waits on `from`, passing over what a scene said.
    fn newest<T: serde::de::DeserializeOwned>(from: &mut Subscriber) -> Option<(T, u64)> {
        let mut newest = None;
        // The body says 50 a second: far more than wait between two looks.
        for _ in 0..1_000 {
            match from.recv(Duration::ZERO) {
                Ok(Some(message)) if Self::its_own(&message) => {
                    newest = message
                        .parse::<T>()
                        .ok()
                        .map(|said| (said, message.header.at_unix_ms));
                }
                Ok(Some(_)) => {}
                Ok(None) | Err(_) => break,
            }
        }
        newest
    }

    /// Passes on what the body said since the last look. A body that says nothing is passed on as silence.
    fn pass_on(
        &mut self,
        now_us: u64,
        (joints, limits): &mut (Publisher, Publisher),
    ) -> io::Result<()> {
        if let Some((newest, _)) = Self::newest(&mut self.limits) {
            self.newest_limits = Some(newest);
            self.limits_said = None;
        }
        let Some((pose, read_ms)) = Self::newest::<JointState>(&mut self.joints) else {
            return Ok(());
        };
        if let Some(said) = &self.newest_limits
            && self
                .limits_said
                .is_none_or(|at| now_us.saturating_sub(at) >= LIMITS_EVERY.as_micros() as u64)
        {
            limits.publish_json(now_us, said)?;
            self.limits_said = Some(now_us);
        }
        self.yaw = pose
            .name
            .iter()
            .position(|name| name == "base_yaw")
            .and_then(|at| Some((pose.position.get(at).copied()?, read_ms)));
        joints.publish_json(now_us, &pose)?;
        Ok(())
    }
}

/// How long the CLI waits, in real time, between declaring every topic and
/// the first look: what a recorder that finds topics as they come needs.
pub const WARMUP: Duration = Duration::from_secs(2);

/// How long a word of the joints is good, as `pai-body` says it with each (`pai_body::bus_out::LASTS`): a reader that keeps the last one needs it.
const JOINTS_LAST: Duration = Duration::from_secs(1);

/// The same by the clock of a scene played at `speed`: a second of life, or a reader on a slow machine passes over what was said just now (`alone-awake`,
/// ten times as fast as life, 168 times, #13165). For good where the scene goes as fast as it can.
fn joints_last(speed: Option<f64>) -> Option<Duration> {
    speed
        .filter(|speed| *speed > 0.0)
        .map(|speed| JOINTS_LAST.mul_f64(speed))
}

/// How often `body/limits` is said again, as `pai-body` says it.
const LIMITS_EVERY: Duration = Duration::from_secs(10);

/// The virtual body's joints at its measured counts (`servo::FC4B`), in
/// `pai-body`'s order (base yaw, shoulder, elbow, head roll, head pitch), as
/// radians from the middle of each servo's turn, as `pai-body` says them.
pub fn pose(stands: bool) -> JointState {
    let counts = crate::servo::FC4B;
    // FC4B's stand is pitch, roll, yaw, shoulder, elbow; found is base yaw,
    // shoulder, elbow, head roll, head pitch (folded).
    let [pitch, roll, yaw, shoulder, elbow] = counts.stand;
    let at: [u16; 5] = if stands {
        [yaw, shoulder, elbow, roll, pitch]
    } else {
        counts.found
    };
    let radians = |c: u16| (f64::from(c) - 2048.0) * std::f64::consts::TAU / 4096.0;
    JointState {
        name: ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
            .map(str::to_owned)
            .to_vec(),
        position: at.map(radians).to_vec(),
        velocity: vec![0.0; 5],
        effort: vec![0.0; 5],
        commanded: at.map(radians).to_vec(),
    }
}

/// That pose with the base turned by `turned` radians.
fn turned_pose(stands: bool, turned: f64) -> JointState {
    let mut said = pose(stands);
    said.position[0] += turned;
    said.commanded[0] += turned;
    said
}

/// The virtual body's limits, with the arm's folded and standing counts, as
/// `pai-body` says them for a body that stands.
pub fn limits() -> BodyLimits {
    let counts = crate::servo::FC4B;
    let [pitch, roll, yaw] = counts.home;
    let [folded_shoulder, folded_elbow] = counts.folded_arm;
    let [_, _, _, stand_shoulder, stand_elbow] = counts.stand;
    let joint = |name: &str, home: Option<u16>, folded: Option<u16>, stand: Option<u16>| {
        let (least, most) = [home, folded, stand]
            .into_iter()
            .flatten()
            .fold((u16::MAX, 0), |(l, m), c| (l.min(c), m.max(c)));
        JointLimits {
            name: name.to_owned(),
            min: least.saturating_sub(300),
            max: most.saturating_add(300).min(4_095),
            home,
            folded,
            stand,
        }
    };
    BodyLimits {
        joints: vec![
            joint("base_yaw", Some(yaw), None, None),
            joint(
                "shoulder",
                None,
                Some(folded_shoulder),
                Some(stand_shoulder),
            ),
            joint("elbow", None, Some(folded_elbow), Some(stand_elbow)),
            joint("head_roll", Some(roll), None, None),
            joint("head_pitch", Some(pitch), None, None),
        ],
        speed: 0.5,
        acceleration: 0.5,
        force: None,
        heat_stop: 70,
        stands: true,
        app_reach: false,
    }
}

/// What a play did, for its caller and its test.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Played {
    /// The scene's length.
    pub length: Duration,
    /// Messages published, by topic kind: looks (faces), lines heard, names, stood up.
    pub looks: u64,
    pub lines: u64,
    pub names: u64,
    pub stood: u64,
    /// Looks with the lamp's pose said.
    pub poses: u64,
    /// Looks with the ears hearing speech.
    pub talking: u64,
    /// Looks with the ears hearing laughter.
    pub laughing: u64,
    /// Looks with a hand stroking the head.
    pub patting: u64,
    /// Reminders set in the schedule.
    pub reminders: u64,
}

/// Plays `events` on `bus`, moving `clock` a look at a time. `after_tick`
/// is called after each look with the scene's time, so a test can read what
/// the bus says then; it returns false to stop early.
pub fn play(
    events: &[Event],
    clock: &Clock,
    bus: &Bus,
    after_tick: impl FnMut(Duration) -> bool,
) -> io::Result<Played> {
    play_after(events, clock, bus, Duration::ZERO, after_tick)
}

/// [`play`], after a `warmup` of real time between declaring every topic
/// and the first look, so that a recorder finding topics as they come
/// (`pai-bus record-all`) is reading all of them before the scene begins.
/// The body's two topics are declared with the rest, though said only from
/// the first `lamp` word.
pub fn play_after(
    events: &[Event],
    clock: &Clock,
    bus: &Bus,
    warmup: Duration,
    after_tick: impl FnMut(Duration) -> bool,
) -> io::Result<Played> {
    play_with(
        events,
        clock,
        bus,
        &Options {
            warmup,
            ..Options::default()
        },
        after_tick,
    )
}

/// The scene's camera: the eyes' newest frame for `camera/glimpse`, a call, so on the host's clock (its server and the
/// shelf it answers from are the eyes' own, `pai_eyes::glimpse`). When a frame was taken is told on the scene's, as its
/// lines are: on the host's, every picture was newer than what was asked. Whether it may be open is the gate's to say.
struct Camera {
    shelf: pai_eyes::glimpse::Shelf,
    open: std::sync::Arc<std::sync::atomic::AtomicBool>,
    picture: Vec<u8>,
    film: Option<Film>,
    /// How far the lamp's base is turned from where it stands (`lamp turns`), in radians.
    turned: f64,
}

/// A film before the camera, and when it began.
struct Film {
    pictures: BTreeMap<u64, Vec<u8>>,
    /// Who the eyes saw in each, where that was read (`pai-sim film-faces FOLDER`).
    faces: Option<BTreeMap<u64, Faces>>,
    began_us: u64,
}

impl Film {
    fn from(folder: &Path, now_us: u64) -> io::Result<Self> {
        use crate::faces::{FILM_FACES, FilmLook, film_pictures};
        let pictures = (film_pictures(folder)?.into_iter())
            .map(|(ms, path)| Ok((ms, fs::read(path)?)))
            .collect::<io::Result<BTreeMap<_, _>>>()?;
        let faces = match fs::read_to_string(folder.join(FILM_FACES)) {
            Ok(lines) => Some(
                (lines.lines())
                    .map(|line| {
                        let look: FilmLook = serde_json::from_str(line)?;
                        Ok((look.ms, look.faces))
                    })
                    .collect::<io::Result<BTreeMap<_, _>>>()?,
            ),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        // Read from other pictures than these, they would be somebody who isn't there.
        if (faces.as_ref()).is_some_and(|faces| !faces.keys().eq(pictures.keys())) {
            return Err(io::Error::other(format!(
                "the film {}: its {FILM_FACES} is of other pictures; read them anew",
                folder.display()
            )));
        }
        Ok(Self {
            pictures,
            faces,
            began_us: now_us,
        })
    }

    /// Who is in the picture it shows now; none where nobody read it.
    fn who(&self, now_us: u64) -> Option<&Faces> {
        let ms = now_us.saturating_sub(self.began_us) / 1_000;
        let (_, faces) = self.faces.as_ref()?.range(..=ms).next_back()?;
        Some(faces)
    }

    /// The picture it shows now.
    fn shows(&self, now_us: u64) -> Option<&[u8]> {
        let ms = now_us.saturating_sub(self.began_us) / 1_000;
        let (_, picture) = self.pictures.range(..=ms).next_back()?;
        Some(picture)
    }
}

/// The one hold of the permission a scene's frames are read under.
const CAMERA_HOLD: u64 = 1;

impl Camera {
    fn on(host: &Bus, clock: &Clock) -> io::Result<Self> {
        use pai_msgs::camera_glimpse;
        let mut server = pai_bus::service::Server::bind_private(
            host,
            camera_glimpse::SERVICE,
            camera_glimpse::TYPE,
            "eyes",
            camera_glimpse::CALLERS,
        )?;
        let clock = clock.clone();
        // A clock that can't be read is 0, which is no picture.
        let now_us = move || clock.read().map_or(0, |now| now.monotonic_us);
        let camera = Self {
            shelf: pai_eyes::glimpse::Shelf::on(now_us),
            open: std::sync::Arc::default(),
            picture: crate::kit_stand_ins::test_card()?,
            film: None,
            turned: 0.0,
        };
        let (shelf, open) = (camera.shelf.clone(), std::sync::Arc::clone(&camera.open));
        let wish = pai_msgs::ConsentFollow::start(host, "scene_glimpse_consent")?;
        std::thread::Builder::new()
            .name("scene-glimpse".into())
            .spawn(move || {
                let held = || {
                    open.load(std::sync::atomic::Ordering::SeqCst)
                        .then_some(CAMERA_HOLD)
                };
                // Where no part keeps the settings (`--settings`), nobody has said that they don't want it.
                let watches = || wish.state().is_none_or(|said| said.seen_activity.allowed);
                pai_eyes::glimpse::serve(&mut server, &shelf, &held, &watches);
            })?;
        Ok(camera)
    }

    /// Opened, or shut with every frame it had.
    fn set(&self, open: bool) {
        self.open.store(open, std::sync::atomic::Ordering::SeqCst);
        if !open {
            self.shelf.closed();
        }
    }

    /// Who the eyes see in the film before it, in the place of the scene's own people; nobody while it is shut. None without such a film.
    fn sees(&self, now_us: u64) -> Option<Faces> {
        let seen = self.film.as_ref()?.who(now_us)?;
        let open = self.open.load(std::sync::atomic::Ordering::SeqCst);
        Some(match open {
            true => seen.clone(),
            false => Faces { faces: Vec::new() },
        })
    }

    /// Each look: a new frame while it is open.
    fn look(&self, now_us: u64) {
        if self.open.load(std::sync::atomic::Ordering::SeqCst) {
            let film = self.film.as_ref().and_then(|film| film.shows(now_us));
            // What filmed it stands still, whatever the lamp's own head does meanwhile, unless the scene turns it. With no word of how the head stood the stream looks at nothing before its time.
            if film.is_some() {
                self.shelf
                    .joints(&turned_pose(true, self.turned), wall_ms(), false);
            }
            let picture = film.unwrap_or(&self.picture);
            self.shelf.frame(picture, 0, CAMERA_HOLD);
        }
    }
}

/// The picture with a red thing in it, low on its right, an eighth of it wide and high.
fn with_a_thing(jpeg: &[u8]) -> Option<Vec<u8>> {
    use zune_jpeg::{
        JpegDecoder,
        zune_core::{colorspace::ColorSpace, options::DecoderOptions},
    };
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(jpeg, options);
    let mut rgb = decoder.decode().ok()?;
    let (width, height) = decoder.dimensions()?;
    for row in (rgb.chunks_exact_mut(width * 3))
        .skip(height * 3 / 4)
        .take(height / 8)
    {
        for point in (row.chunks_exact_mut(3))
            .skip(width * 3 / 4)
            .take(width / 8)
        {
            point.copy_from_slice(&[200, 20, 20]);
        }
    }
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 90)
        .encode(
            &rgb,
            u16::try_from(width).ok()?,
            u16::try_from(height).ok()?,
            jpeg_encoder::ColorType::Rgb,
        )
        .ok()?;
    Some(out)
}

/// How a scene is played.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Real time between declaring every topic and the first look.
    pub warmup: Duration,
    /// The bus root `pai-schedule` serves on, asked on real time for a
    /// `remind`; none, and a `remind` fails the scene.
    pub schedule_root: Option<PathBuf>,
    /// The lamp's bus on the host's clock, for a scene with no `lamp` word: the real body's pose is passed on in the
    /// scene's time ([`RealBody`]). None, and nothing says the body.
    pub real_body: Option<Bus>,
    /// The lamp's bus on the host's clock, for a `camera` word (`camera/glimpse` is answered there) and a `known` one (`eyes/known`).
    /// None, and one fails the scene.
    pub camera: Option<Bus>,
}

/// How long the schedule has to answer, in real time.
const SCHEDULE_ANSWERS_WITHIN: Duration = Duration::from_secs(3);

/// A reminder of `text` set in the real `pai-schedule` on the bus at `root`,
/// due in `after`: its store's guard read first (`{"op":"status"}`), then
/// `{"op":"set"}` with `when: after`, as `pai-actions` sets one. On a bus on
/// real time, never the scene's, since the schedule refuses another clock's
/// stamps. The reminder's id, as the schedule answers it.
fn set_reminder(root: &Path, text: &str, after: Duration, request: &str) -> io::Result<Value> {
    let bus = Bus::new(root)?;
    let mut client = pai_bus::service::Client::new_private(
        &bus,
        "schedule/call",
        "pai_msgs/ScheduleCall",
        "voice",
    )?;
    let status = client.call(
        &format!("{request}-status"),
        &json!({"op": "status"}),
        SCHEDULE_ANSWERS_WITHIN,
    )?;
    let set = json!({
        "op": "set",
        "guard": {"store_id": status["store_id"], "revision": status["revision"], "request_id": request},
        "text": text,
        "when": {"kind": "after", "seconds": after.as_secs().max(1)},
    });
    let reply = client.call(request, &set, SCHEDULE_ANSWERS_WITHIN)?;
    if reply["ok"] != true {
        return Err(io::Error::other(format!(
            "the schedule refused the reminder: {}",
            reply["error"]
        )));
    }
    Ok(reply)
}

/// [`play`] with `options`.
pub fn play_with(
    events: &[Event],
    clock: &Clock,
    bus: &Bus,
    options: &Options,
    after_tick: impl FnMut(Duration) -> bool,
) -> io::Result<Played> {
    play_paced(events, clock, bus, options, None, after_tick)
}

fn play_paced(
    events: &[Event],
    clock: &Clock,
    bus: &Bus,
    options: &Options,
    speed: Option<f64>,
    mut after_tick: impl FnMut(Duration) -> bool,
) -> io::Result<Played> {
    let warmup = options.warmup;
    // Each scene starts with no slide and no press, whatever the one before left.
    clock.leave_slide(Slide::NotWired)?;
    clock.leave_press(None)?;
    let mut out = Out::on(bus)?;
    // Before the warm-up, as every event topic: its readers have found it by the first one.
    if events
        .iter()
        .any(|event| matches!(event.act, Act::StopSound(_)))
    {
        out.stop = Some(stamped(bus.publisher_declared(
            StopHeard::TOPIC,
            &StopHeard::declaration(),
            "stop",
        ))?);
    }
    if events.iter().any(|event| event.act == Act::Knock) {
        out.sudden = Some(stamped(bus.publisher_declared(
            SuddenSound::TOPIC,
            &SuddenSound::declaration(),
            "ears",
        ))?);
    }
    if (events.iter()).any(|event| matches!(event.act, Act::Air(_))) {
        out.air = Some(stamped(bus.publisher_declared(
            AirState::TOPIC,
            &AirState::declaration(),
            "air",
        ))?);
    }
    let mut parts = None;
    if (events.iter()).any(|event| matches!(event.act, Act::Part(..))) {
        let declared = Diagnostic::declaration();
        parts = Some(stamped(bus.publisher_declared(
            Diagnostic::TOPIC,
            &declared,
            PARTS_BY,
        ))?);
    }
    let pats = |event: &Event| matches!(event.act, Act::Pat(_));
    if events.iter().any(pats) {
        out.pet = Some(stamped(bus.publisher_declared(
            HeadPet::TOPIC,
            &HeadPet::declaration(),
            "controls",
        ))?);
        out.pads = Some(stamped(bus.publisher_declared(
            TouchState::TOPIC,
            &TouchState::declaration(),
            "controls",
        ))?);
    }
    if (events.iter()).any(|event| matches!(event.act, Act::Does(_))) {
        out.doing = Some((
            stamped(bus.publisher_declared(HumanDoing::TOPIC, &HumanDoing::declaration(), "seen"))?,
            stamped(bus.publisher_declared(
                HumanDoingMore::TOPIC,
                &HumanDoingMore::declaration(),
                "seen",
            ))?,
        ));
    }
    if (events.iter()).any(|event| matches!(event.act, Act::Phone(_))) {
        let said = HumanDoingNow::declaration();
        let publisher = stamped(bus.publisher_declared(HumanDoingNow::TOPIC, &said, "eyes"))?;
        out.doing_now = Some((publisher, None));
    }
    if (events.iter()).any(|event| event.act == Act::Touch || pats(event)) {
        out.touch = Some(stamped(bus.publisher_declared(
            TouchEvent::TOPIC,
            &TouchEvent::declaration(),
            "controls",
        ))?);
    }
    if uses_the_camera(events) {
        let host = options.camera.as_ref().ok_or_else(|| {
            io::Error::other("camera needs the lamp's bus: run the scene with `pai-sim scene`")
        })?;
        out.camera = Some(Camera::on(host, clock)?);
    }
    if events
        .iter()
        .any(|event| matches!(event.act, Act::LampStands(_) | Act::LampTurns(_)))
    {
        out.body = Some(body_publishers(bus, speed)?);
    }
    let mut real_body = match &options.real_body {
        Some(host) if out.body.is_none() => {
            out.body = Some(body_publishers(bus, speed)?);
            Some(RealBody::on(host)?)
        }
        _ => None,
    };
    let mut known = if events.iter().any(|event| {
        matches!(
            event.act,
            Act::Known(_) | Act::AnotherKnown(_) | Act::Photo(_) | Act::Print(_)
        )
    }) {
        let host = options.camera.as_ref().ok_or_else(|| {
            io::Error::other("known needs the lamp's bus: run the scene with `pai-sim scene`")
        })?;
        let photo = (events.iter()).any(|one| matches!(one.act, Act::Photo(_) | Act::Print(_)));
        Some(Known::on(host, photo)?)
    } else {
        None
    };
    std::thread::sleep(warmup);
    let start = clock.read()?;
    let start_us = start.monotonic_us;
    let length = events
        .iter()
        .find(|event| event.act == Act::End)
        .or(events.last())
        .map_or(Duration::ZERO, |event| event.at);
    let mut person = Person::default();
    let mut played = Played {
        length,
        ..Played::default()
    };
    let mut next = 0;
    let mut said: Option<(u64, bool)> = None;
    let mut activity_said: Option<(u64, Activity)> = None;
    let mut stands: Option<bool> = None;
    let mut turned = 0.0;
    let mut limits_said: Option<u64> = None;
    // Muted or not once a scene says so, and when it was last said: on change and every second, as the voice says it.
    let mut muted: Option<bool> = None;
    // The hand on the head, let go at the next look, and how many there were.
    let mut hand_on: Option<TouchEvent> = None;
    let mut touches = 0;
    // The hand that strokes the head, its contact and since when, until when.
    let mut patting: Option<(u64, u64, u64)> = None;
    // The words of the line whose name was told while it was said.
    let mut named: Option<String> = None;
    let mut music_until_us = 0;
    // What the air sensor reads, and when it is said next.
    let mut air: Option<(AirState, u64)> = None;
    // When what they were seen doing was last told.
    let mut doing_said: Option<u64> = None;
    let mut elapsed = Duration::ZERO;
    let mut passes_until: Option<Duration> = None;
    let began = Instant::now();
    loop {
        let now_us = start_us + elapsed.as_micros() as u64;
        // This look's events, as they fall due.
        if let (Some(laid), Some(touch)) = (hand_on.take(), &mut out.touch) {
            let gone = stimuli::let_go(&laid, 2 * laid.contact_id, now_us);
            touch.publish_json(now_us, &gone)?;
        }
        while let Some(event) = events.get(next).filter(|event| event.at <= elapsed) {
            next += 1;
            match &event.act {
                Act::Arrive(side) => {
                    person.came_in_at = *side;
                    person.yaw_at_arrival = None;
                    person.far = false;
                    person.in_view = true;
                    person.arrived_us = Some(now_us);
                }
                Act::Another(here) => {
                    person.another = *here;
                    person.another_since_us = here.then_some(now_us);
                    person.another_away = false;
                    person.another_talks_until_us = None;
                }
                Act::AnotherLooksAway(away) => person.another_away = *away,
                Act::AnotherTalks(until) => {
                    person.another_talks_until_us = Some(start_us + until.as_micros() as u64);
                }
                Act::LeansIn(leans) => person.leans_in = *leans,
                Act::Sit => {
                    person.sat_us = Some(now_us);
                    person.done = Done::default();
                    doing_said = None;
                }
                // A muted lamp hears no line.
                Act::Say(_)
                | Act::Name(_)
                | Act::Word
                | Act::StopSound(_)
                | Act::Speak(..)
                | Act::Pause(_)
                | Act::Sound(_)
                | Act::SoundOver
                    if muted == Some(true) => {}
                // The line begins here; its words are a `say` of their own at its end ([`spoken_out`]).
                Act::Speak(until, _) => {
                    person.talking_until_us = Some(start_us + until.as_micros() as u64);
                    let begun = Speech {
                        text: String::new(),
                        finished: false,
                        locale: None,
                        request: None,
                    };
                    out.heard.publish_json(now_us, &begun)?;
                }
                Act::Word => {
                    let word = Speech {
                        text: A_WORD_SO_FAR.to_owned(),
                        finished: false,
                        locale: None,
                        request: None,
                    };
                    out.heard.publish_json(now_us, &word)?;
                }
                Act::Pause(words) => {
                    let so_far = Speech {
                        text: words.clone(),
                        finished: false,
                        locale: None,
                        request: None,
                    };
                    out.heard.publish_json(now_us, &so_far)?;
                }
                // Its beginning and its end, with no words at either.
                Act::Sound(_) | Act::SoundOver => {
                    // Their mouth is seen to move for as long, as a speaker's is.
                    if let Act::Sound(until) = &event.act {
                        person.talking_until_us = Some(start_us + until.as_micros() as u64);
                    }
                    let heard = Speech {
                        text: String::new(),
                        finished: event.act == Act::SoundOver,
                        locale: None,
                        request: None,
                    };
                    out.heard.publish_json(now_us, &heard)?;
                }
                Act::StopSound(kind) => {
                    if let Some(stop) = &mut out.stop {
                        let heard = StopHeard {
                            score: 0.95,
                            ago_ms: 0,
                            word_us: now_us.max(1),
                            word: None,
                            // A scene plays one to stop what the lamp is at.
                            over: pai_msgs::StopOver {
                                words: true,
                                r#move: true,
                            },
                        };
                        let mut heard = serde_json::to_value(heard)?;
                        // Which one, when the model can tell: `pai-mind` reads it beside the score.
                        if let Some(kind) = kind {
                            heard["word"] = serde_json::to_value(kind)?;
                        }
                        stop.publish_json(now_us, &heard)?;
                    }
                }
                // With the slide closed no sound reaches the name's model.
                Act::Name(_) if clock.slide() == Slide::Closed => {}
                Act::Name(text) => {
                    out.name.publish_json(now_us, &name_heard())?;
                    played.names += 1;
                    named = Some(text.clone());
                }
                Act::Say(text) => {
                    // Of a line with a length the name was heard while it was said.
                    let told = named.take().as_ref() == Some(text);
                    if calls_the_lamp(text) && !told && clock.slide() != Slide::Closed {
                        out.name.publish_json(now_us, &name_heard())?;
                        played.names += 1;
                    }
                    let line = Speech {
                        text: text.clone(),
                        finished: true,
                        locale: Some("en_US".to_owned()),
                        request: None,
                    };
                    out.heard.publish_json(now_us, &line)?;
                    played.lines += 1;
                    person.last_us = Some(now_us);
                }
                Act::Stand => {
                    let sitting_s = person
                        .sat_us
                        .map_or(0, |sat| (now_us.saturating_sub(sat) / 1_000_000) as u32);
                    out.stood.publish_json(
                        now_us,
                        &StoodUp {
                            sitting_s,
                            side: None,
                        },
                    )?;
                    played.stood += 1;
                    (person.sat_us, person.leans_in) = (None, false);
                }
                Act::Leave => {
                    person.in_view = false;
                    person.arrived_us = None;
                    (person.sat_us, person.leans_in) = (None, false);
                    person.talking_until_us = None;
                    person.laughing_until_us = None;
                }
                Act::Talk(until) => {
                    person.talking_until_us = Some(start_us + until.as_micros() as u64);
                }
                Act::Knock => {
                    if let Some(sudden) = &mut out.sudden {
                        // A short, clear sound, as in `pai-world`'s own test of one.
                        let knock = SuddenSound {
                            peak_db: -18.0,
                            floor_db: -52.0,
                            loud_ms: 60,
                            short: true,
                            ago_ms: 300,
                        };
                        sudden.publish_json(now_us, &knock)?;
                    }
                }
                Act::Touch => {
                    if let Some(touch) = &mut out.touch {
                        touches += 1;
                        let laid = stimuli::laid_on(touches, 2 * touches - 1, now_us);
                        touch.publish_json(now_us, &laid)?;
                        hand_on = Some(laid);
                    }
                }
                Act::Camera(open) => {
                    if let Some(camera) = &mut out.camera {
                        camera.set(*open);
                    }
                    clock.leave_slide(if *open { Slide::Open } else { Slide::Closed })?;
                }
                Act::CameraBare => {
                    if let Some(camera) = &mut out.camera {
                        camera.picture = crate::kit_stand_ins::test_card()?;
                    }
                }
                Act::CameraThing => {
                    if let Some(camera) = &mut out.camera {
                        camera.picture = with_a_thing(&camera.picture).ok_or_else(|| {
                            io::Error::other("nothing can be laid in the test picture")
                        })?;
                    }
                }
                Act::Part(name, works) => {
                    if let Some(parts) = &mut parts {
                        let said = Diagnostic {
                            level: if *works { Level::Ok } else { Level::Error },
                            name: name.clone(),
                            message: if *works { "" } else { "it has failed" }.to_owned(),
                            values: Vec::new(),
                        };
                        parts.publish_json(now_us, &said)?;
                    }
                }
                Act::CameraFilm(folder) => {
                    if let Some(camera) = &mut out.camera {
                        camera.film = Some(Film::from(folder, now_us)?);
                    }
                }
                Act::Air(reading) => {
                    air = stimuli::air_of(reading).map(|reading| (reading, now_us));
                }
                Act::Music(until) => music_until_us = start_us + until.as_micros() as u64,
                // The controls tell a hand laid on first, and that it strokes after its third swap.
                Act::Pat(until) => {
                    if let Some(touch) = &mut out.touch {
                        touches += 1;
                        let laid = stimuli::laid_on(touches, 2 * touches - 1, now_us);
                        touch.publish_json(now_us, &laid)?;
                        patting = Some((touches, now_us, start_us + until.as_micros() as u64));
                    }
                }
                Act::Does(what) => {
                    person.done.does(*what, now_us);
                    doing_said = None;
                }
                Act::Laugh(until) => {
                    person.laughing_until_us = Some(start_us + until.as_micros() as u64);
                }
                Act::Phone(until) => {
                    person.phoning_until_us = Some(start_us + until.as_micros() as u64);
                }
                Act::Remind(due, text) => {
                    let root = options.schedule_root.as_deref().ok_or_else(|| {
                        io::Error::other(
                            "remind needs the schedule's bus: run the scene with `pai-sim scene`",
                        )
                    })?;
                    let after = due.saturating_sub(elapsed);
                    let request =
                        format!("scene-remind-{}-{}", std::process::id(), played.reminders);
                    set_reminder(root, text, after, &request)?;
                    played.reminders += 1;
                }
                Act::LookAway(away) => person.looking_away = *away,
                Act::Far(far) => person.far = *far,
                Act::NewFace | Act::OtherFace => {
                    person.face += 1;
                    person.other = (event.act == Act::OtherFace).then_some(None);
                }
                Act::AnotherNew => person.another_face += 1,
                Act::Blur(there) => {
                    person.blur = *there;
                    person.blurs += u32::from(*there);
                }
                Act::Known(id) => person.known.clone_from(id),
                Act::AnotherKnown(id) => person.another_known.clone_from(id),
                Act::Photo(name) => person.photo = Some((name.clone(), false)),
                Act::Print(key) => person.print = Some(key.clone()),
                Act::Pass(until) => passes_until = Some(*until),
                Act::Slide(slide) => clock.leave_slide(*slide)?,
                Act::Press => clock.leave_press(Some(now_us))?,
                // The servo bus of `pai-sim run` in the same folder takes the file (`Bus::pushed_by`).
                Act::Push => fs::write(
                    clock.path.parent().unwrap_or(Path::new(".")).join("push"),
                    "a hand",
                )?,
                Act::Restart(program, gone) => {
                    fs::write(
                        again_path(clock.path.parent().unwrap_or(Path::new(".")), program),
                        gone.to_string(),
                    )?;
                }
                Act::Hang(program, stands) => {
                    fs::write(
                        again_path(clock.path.parent().unwrap_or(Path::new(".")), program),
                        format!("hang {stands}"),
                    )?;
                }
                Act::Mute(on) => {
                    if out.mute.is_none() {
                        // Served on the host's clock, as every ask is.
                        let hosts = Bus::new(bus.root())?;
                        out.mute = Some(pai_controls::mute_ask::Asker::start(&hosts)?);
                    }
                    if let Some(gate) = &out.mute {
                        gate.ask(GateMuteRequest {
                            muted: *on,
                            reason: None,
                            muted_by: on.then_some(MutedBy::Button),
                            by: GateMuteBy::Button,
                        });
                    }
                    muted = Some(*on);
                }
                Act::Update(asked) => {
                    if out.update.is_none() {
                        let declared = UpdateStatus::declaration();
                        out.update = Some(stamped(bus.publisher_declared(
                            UpdateStatus::TOPIC,
                            &declared,
                            "update",
                        ))?);
                    }
                    // A sentence once begun is finished before the lamp goes, and one that isn't quiet yet gets the
                    // moment once more.
                    if let Some(telling) = out.telling.as_mut() {
                        telling.listen(now_us);
                    }
                    if asked.is_none()
                        && let Some(telling) = out.telling.as_mut()
                        && (telling.saying(now_us) || !telling.quiet(now_us))
                    {
                        let more_us = if telling.saying(now_us) {
                            0
                        } else {
                            UPDATE_MOMENT_US
                        };
                        telling.over_us = Some(now_us + more_us);
                    } else if let Some(update) = out.update.as_mut() {
                        let round = now_us / 1_000;
                        update.publish_json(now_us, &updater(*asked, round))?;
                        if let Some(Telling { id, .. }) = out.telling.take() {
                            let _ = ask_act(bus, format!("{id}-back"), Some(&id));
                        }
                        if *asked == Some(UpdateRound::ASKED_NOW) {
                            let goes = bus.subscribe_typed(
                                ActProgress::TOPIC,
                                "scene",
                                ActProgress::TYPE,
                            )?;
                            let voice =
                                bus.subscribe_typed(VoiceState::TOPIC, "scene", VoiceState::TYPE)?;
                            let id = format!("update-{round}-1");
                            out.telling = Some(Telling {
                                refused: ask_act(bus, id.clone(), None),
                                id,
                                goes,
                                voice,
                                busy_us: None,
                                busy: false,
                                status: None,
                                over_us: None,
                            });
                        }
                    }
                }
                Act::LampStands(up) => {
                    if out.body.is_none() {
                        out.body = Some(body_publishers(bus, speed)?);
                    }
                    stands = Some(*up);
                }
                Act::LampTurns(to) => {
                    if out.body.is_none() {
                        out.body = Some(body_publishers(bus, speed)?);
                    }
                    turned = f64::from(*to).to_radians();
                    if let Some(camera) = out.camera.as_mut() {
                        camera.turned = turned;
                    }
                    stands = stands.or(Some(true));
                }
                Act::End => {}
            }
        }
        if let Some(telling) = out.telling.as_mut() {
            telling.listen(now_us);
        }
        if let Some(telling) = out.telling.take_if(|telling| telling.goes_now(now_us))
            && let Some(update) = out.update.as_mut()
        {
            update.publish_json(now_us, &updater(None, 0))?;
            if telling.status.is_none() {
                let _ = ask_act(bus, format!("{}-back", telling.id), Some(&telling.id));
            }
        }
        // The real body's pose before the look, so that a place in the room is seen from where the head points now.
        if let (Some(real), Some(body)) = (real_body.as_mut(), out.body.as_mut()) {
            real.pass_on(now_us, body)?;
        }
        // The look: the face while in view, an empty list while not.
        let tall = if person.far { FAR_SIZE } else { FACE_SIZE };
        if person.in_view {
            person.last_us = Some(now_us);
            out.near.publish_json(now_us, &EyesNear { size: tall })?;
        } else if person.another {
            person.last_us = Some(now_us);
            out.near
                .publish_json(now_us, &EyesNear { size: ANOTHER[2] })?;
        }
        let side = person
            .arrived_us
            .filter(|at| person.came_in_at.stays() || now_us.saturating_sub(*at) < COMES_IN_US)
            .map_or(0.0, |_| person.came_in_at.side());
        let yaw = real_body.as_ref().and_then(|real| real.yaw);
        // Said with the look: a head that turns has gone on since the pose their place is from.
        let mut posed_ms = None;
        let side = match yaw {
            Some((now, read_ms)) if person.in_view && person.came_in_at.there() => {
                let came = *person.yaw_at_arrival.get_or_insert(now);
                posed_ms = Some(read_ms);
                side + pai_msgs::head_settle::picture_moved([came, 0.0], [now, 0.0])[0]
            }
            _ => side,
        };
        // As wide as a real face so tall, and cut where the picture ends, as the eyes' box is. They
        // hardly find one more than half outside.
        let middle = 0.5 + side;
        let half = tall * pai_msgs::FACE_WIDE_BY_TALL / 2.0;
        let talking = person.talking_until_us.is_some_and(|until| now_us < until);
        let another_talks =
            person.another && (person.another_talks_until_us).is_some_and(|until| now_us < until);
        let mut faces = if person.in_view && (0.0..=1.0).contains(&middle) {
            vec![Face {
                pitch: None,
                looking: None,
                id: format!("scene{}", person.face),
                xmin: (middle - half).max(0.0),
                ymin: 0.5 - tall / 2.0,
                xmax: (middle + half).min(1.0),
                ymax: 0.5 + tall / 2.0,
                confidence: 0.99,
                // Turned away: about 45 degrees, past what the eyes call facing.
                yaw: Some(if person.looking_away { 0.8 } else { 0.0 }),
                facing: Some(!person.looking_away),
                // As the eyes say a face they judged by its lips (Face Mesh's
                // inner lips: `yes` from 0.015).
                speaking: Some(Speaking {
                    state: if talking {
                        SpeakingState::Yes
                    } else {
                        SpeakingState::No
                    },
                    score: if talking { 0.03 } else { 0.0 },
                    from: Some(SpeakingFrom::Mesh),
                    lips: person.lips.look(talking, now_us),
                }),
                follows: None,
            }]
        } else {
            Vec::new()
        };
        if let Some(known) = known.as_mut() {
            known.photo(&mut person);
            let here = person.in_view.then(|| person.known.clone()).flatten();
            let beside = person
                .another
                .then(|| person.another_known.clone())
                .flatten();
            known.look(
                here.map(|id| (format!("scene{}", person.face), id)),
                beside.map(|id| (format!("another{}", person.another_face), id)),
            );
        }
        if person.another {
            let [left, top, size] = ANOTHER;
            faces.push(Face {
                pitch: None,
                looking: None,
                id: format!("another{}", person.another_face),
                xmin: left,
                ymin: top,
                xmax: left + size,
                ymax: top + size,
                confidence: 0.99,
                yaw: Some(if person.another_away { 0.8 } else { 0.0 }),
                facing: Some(!person.another_away),
                speaking: Some(Speaking {
                    state: if another_talks {
                        SpeakingState::Yes
                    } else {
                        SpeakingState::No
                    },
                    score: if another_talks { 0.03 } else { 0.0 },
                    from: Some(SpeakingFrom::Mesh),
                    lips: person.another_lips.look(another_talks, now_us),
                }),
                follows: None,
            });
        }
        if person.blur {
            let [left, top, size] = BLUR;
            faces.push(Face {
                pitch: None,
                looking: None,
                id: format!("blur{}", person.blurs),
                xmin: left,
                ymin: top,
                xmax: left + size,
                ymax: top + size,
                confidence: BLUR_SURE,
                yaw: None,
                facing: None,
                speaking: None,
                follows: None,
            });
        }
        // A film's own people, however many, in the place of the scene's.
        let in_film = out.camera.as_ref().and_then(|camera| camera.sees(now_us));
        let by_film = (in_film.as_ref()).is_some_and(|seen| !seen.faces.is_empty());
        if let Some(seen) = in_film {
            faces = seen.faces;
            if by_film {
                person.last_us = Some(now_us);
                let tall = faces.iter().map(|face| face.ymax - face.ymin);
                let size = tall.fold(0.0, f32::max);
                out.near.publish_json(now_us, &EyesNear { size })?;
            }
        }
        // Once it was read twice, as the eyes do.
        let mut unlike = std::collections::BTreeMap::new();
        if let Some(since) = person.other.as_mut().filter(|_| person.in_view) {
            let since = *since.get_or_insert(now_us);
            let read = pai_msgs::known::RECOGNISE_EVERY.as_micros() as u64;
            if now_us.saturating_sub(since) >= read {
                let before = (0..person.face).map(|n| format!("scene{n}")).collect();
                unlike.insert(format!("scene{}", person.face), before);
            }
        }
        // The place is where the face is as this is said, a picture taken now, or as the body last read its joints.
        let age_ms = posed_ms.map_or(0, |at| wall_ms().saturating_sub(at));
        let seen = FacesAged {
            faces: Faces { faces },
            age_ms: Some(u32::try_from(age_ms).unwrap_or(u32::MAX)),
            again: Default::default(),
            unlike,
        };
        out.faces.publish_json(now_us, &seen)?;
        person.faced.look(&seen.faces, now_us);
        played.looks += 1;
        if let (Some((reading, next_us)), Some(sensor)) = (&mut air, &mut out.air)
            && now_us >= *next_us
        {
            sensor.publish_json(now_us, reading)?;
            *next_us = now_us + AIR_EVERY.as_micros() as u64;
        }
        // While they talk, the ears hear speech in the window just ended; while
        // they laugh, laughter.
        let laughing = person.laughing_until_us.is_some_and(|until| now_us < until);
        let music = now_us < music_until_us;
        // Once the music starts, keep scoring the room through its rests and after the end.
        // Without fresh scores the lamp can only say that it has lost the sound.
        let speech = talking || another_talks;
        if speech || laughing || music_until_us != 0 {
            let window = SoundWindow {
                start_us: now_us.saturating_sub(960_000),
                end_us: now_us,
                completed_us: now_us,
                capture_epoch: 1,
            };
            let heard = SoundClasses::Scored {
                model_id: "pai-sim-scene".to_owned(),
                window,
                scores: SoundScores {
                    speech: if speech { 0.9 } else { 0.0 },
                    music: if music { 0.9 } else { 0.0 },
                    laughter: if laughing { 0.9 } else { 0.0 },
                    door: 0.0,
                    footsteps: 0.0,
                },
                own_voice: OwnVoiceEvidence::Clear,
                styles: if music {
                    vec![MusicStyle::Jazz]
                } else {
                    Vec::new()
                },
                kinds: Vec::new(),
            };
            out.ears.publish_json(now_us, &heard)?;
            played.talking += u64::from(speech);
            played.laughing += u64::from(laughing);
        }
        if let (Some((contact, began_us, until_us)), Some(pet)) = (patting, &mut out.pet) {
            let ended = now_us >= until_us;
            // Three swaps make it one, and they take most of a second.
            if ended || now_us.saturating_sub(began_us) >= 800_000 {
                played.patting += u64::from(!ended);
                let stroked = stimuli::stroked(contact, played.patting, began_us, now_us, ended);
                pet.publish_json(now_us, &stroked)?;
            }
            if ended {
                patting = None;
            }
        }
        if let Some(pads) = &mut out.pads {
            let hand = patting.map(|(contact, began_us, _)| (contact, began_us));
            pads.publish_json(now_us, &stimuli::pads(hand, played.looks, now_us))?;
        }
        if let (Some(sat_us), Some((doing, more))) = (person.sat_us, &mut out.doing)
            && doing_said
                .is_none_or(|at| now_us.saturating_sub(at) >= HumanDoing::EVERY.as_micros() as u64)
        {
            let (its, others) = person.done.told(sat_us, now_us);
            doing.publish_json(now_us, &its)?;
            more.publish_json(now_us, &others)?;
            doing_said = Some(now_us);
        }
        if let Some((doing_now, said)) = out.doing_now.as_mut().filter(|_| person.in_view) {
            let doing = match person.phoning_until_us {
                Some(until) if now_us < until => DoingNow::OnACall,
                Some(_) => DoingNow::Working,
                None => DoingNow::None,
            };
            let every = HumanDoingNow::EVERY.as_micros() as u64;
            if said.is_none_or(|(last, at)| last != doing || now_us.saturating_sub(at) >= every) {
                let confidence = 0.9;
                doing_now.publish_json(now_us, &HumanDoingNow { doing, confidence })?;
                *said = Some((doing, now_us));
            }
        }
        if let Some(camera) = &mut out.camera {
            camera.look(now_us);
        }
        // The lamp's own body, with each look once a pose is said; its limits
        // at once and every ten seconds, as `pai-body` says them.
        if let (Some(up), Some((joints, limits_out))) = (stands, out.body.as_mut()) {
            joints.publish_json(now_us, &turned_pose(up, turned))?;
            played.poses += 1;
            if limits_said
                .is_none_or(|at| now_us.saturating_sub(at) >= LIMITS_EVERY.as_micros() as u64)
            {
                limits_out.publish_json(now_us, &limits())?;
                limits_said = Some(now_us);
            }
        }
        // Presence, once a second and at once when it changes, as `people.rs` says it.
        let presence = crate::people::presence_at(now_us, start_us, person.last_us);
        if said.is_none_or(|(at, someone)| {
            someone != presence.someone
                || now_us.saturating_sub(at) >= RoomPresence::EVERY.as_micros() as u64
        }) {
            out.presence.publish_json(now_us, &presence)?;
            said = Some((now_us, presence.someone));
        }
        // What they are doing, once a second and at once when it changes.
        let state = if person.in_view && person.leans_in {
            Activity::LeaningIn
        } else if person.in_view || person.another || by_film {
            Activity::AtDesk
        } else {
            Activity::Away
        };
        if activity_said.is_none_or(|(at, was)| {
            was != state || now_us.saturating_sub(at) >= RoomActivity::EVERY.as_micros() as u64
        }) {
            let since =
                |at: Option<u64>| at.map_or(0, |at| (now_us.saturating_sub(at) / 1_000_000) as u32);
            let value = RoomActivity {
                left_by: None,
                state,
                // For as long as whoever is there has been: with the first one gone, the second.
                for_s: since(person.arrived_us.or(person.another_since_us)),
                sitting_s: if person.in_view {
                    since(person.sat_us)
                } else {
                    0
                },
                // As the eyes have it: whoever sits closer than before has a before.
                baseline: state == Activity::LeaningIn,
                yawns: 0,
            };
            out.activity.publish_json(now_us, &value)?;
            activity_said = Some((now_us, state));
        }
        if !after_tick(elapsed) || elapsed >= length {
            break;
        }
        let step = passes_until
            .take()
            .map_or(LOOK_EVERY, |until| until.saturating_sub(elapsed))
            .max(LOOK_EVERY);
        elapsed += step;
        // Wait for the look about to be published. Waiting for the one
        // just sent made the first two looks arrive together, 200 ms
        // apart on the scene clock, before the head could aim at either.
        if let Some(speed) = speed.filter(|speed| *speed > 0.0) {
            let due = elapsed
                .saturating_sub(passed(events, elapsed))
                .div_f64(speed);
            wait_for(clock, due, began, speed);
        }
        clock.stand_at(start, elapsed)?;
    }
    Ok(played)
}

/// Where a lamp folder keeps its scene clock.
pub fn clock_path(dir: &Path) -> PathBuf {
    dir.join("scene-clock")
}

/// `pai-sim scene-clock DIR`: makes the scene clock in `DIR/scene-clock`, at
/// the real time now, and leaves it there, so the loop's programs and the
/// recorder (`pai-bus record-all --clock-file DIR/scene-clock --boot-id
/// pai-sim-scene`) attach to it before a scene plays on it.
pub fn make_clock(dir: &Path) -> io::Result<Clock> {
    make_clock_at(dir, None)
}

/// `pai-sim scene-clock DIR --at HH:MM`: the scene clock as [`make_clock`]
/// makes it, but its wall time at `at` of today in `zone`, a minute of the
/// day ([`minute_of_day`]): the hour the scene plays at, for every part
/// attached to it that reads the time of day (a lamp asleep at night builds
/// no need). Only the wall time moves: the monotonic time is the real time
/// now, as a stamp's age is judged by it.
pub fn make_clock_at(
    dir: &Path,
    at: Option<(u16, &pai_local_time::LocalTime)>,
) -> io::Result<Clock> {
    make_clock_when(dir, |now_ms| match at {
        Some((minute, zone)) => wall_at(now_ms, minute, zone),
        None => now_ms,
    })
}

/// `pai-sim scene-clock DIR --at-last HH:MM`: as [`make_clock_at`], at the
/// last time that hour came ([`wall_at_last`]), for a scene that sets a
/// reminder.
pub fn make_clock_at_last(
    dir: &Path,
    minute: u16,
    zone: &pai_local_time::LocalTime,
) -> io::Result<Clock> {
    make_clock_when(dir, |now_ms| wall_at_last(now_ms, minute, zone))
}

/// The scene clock in `dir`, its wall time as `wall` puts it from the real one.
fn make_clock_when(dir: &Path, wall: impl FnOnce(u64) -> u64) -> io::Result<Clock> {
    fs::create_dir_all(dir)?;
    Clock::create(&clock_path(dir), pai_ipc::monotonic_us(), wall(wall_ms()))
}

/// The host's wall clock, in milliseconds since 1970.
fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |now| now.as_millis() as u64)
}

/// `HH:MM` as a minute of the day (0 to 1439), or `None`.
pub fn minute_of_day(text: &str) -> Option<u16> {
    let (hours, minutes) = text.split_once(':')?;
    let two = |part: &str| {
        (part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<u16>().ok())
            .flatten()
    };
    let (hours, minutes) = (two(hours)?, two(minutes)?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

/// The moment of today, the local day of `now_ms` in `zone`, at `minute` of
/// the day, on the minute. Where a change of offset falls between the two,
/// the offset at that moment is taken.
pub fn wall_at(now_ms: u64, minute: u16, zone: &pai_local_time::LocalTime) -> u64 {
    const MINUTE_MS: i64 = 60_000;
    let local = |ms: i64| ms + i64::from(zone.offset_minutes_at(ms.max(0) as u64)) * MINUTE_MS;
    let now = now_ms as i64;
    let midnight = local(now).div_euclid(1_440 * MINUTE_MS) * 1_440 * MINUTE_MS;
    let goal = midnight + i64::from(minute) * MINUTE_MS;
    // From local to UTC with the offset there: twice, so a goal past a change of offset takes the offset it falls in.
    let mut at = goal - (local(now) - now);
    at = goal - (local(at) - at);
    at.max(0) as u64
}

/// The last time `minute` of the day came in `zone`: today's
/// ([`wall_at`]), or yesterday's while today's has not come. For a scene
/// that sets a reminder: `pai-schedule` stamps `schedule/due` in real time
/// and names no clock, so a reader on the scene's wall judges it by that
/// wall, and with the scene ahead of the real time takes it for hours old
/// and drops it.
pub fn wall_at_last(now_ms: u64, minute: u16, zone: &pai_local_time::LocalTime) -> u64 {
    let today = wall_at(now_ms, minute, zone);
    if today <= now_ms {
        return today;
    }
    wall_at(wall_at(now_ms, 0, zone).saturating_sub(1), minute, zone)
}

/// Whether the scene sets a reminder (`remind`): it asks the schedule as the voice does.
fn sets_a_reminder(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event.act, Act::Remind(..)))
}

/// What the updater says of a round begun at `began` that gives the lamp its moment, `asked` for so;
/// with none, of no round.
fn updater(asked: Option<&str>, began: u64) -> Value {
    let round = asked.map(|asked| {
        json!({"started_at_unix_ms": began, "step_started_at_unix_ms": began, "asked": asked,
            "waiting": UpdateRound::WAITING_GIVE_WAY})
    });
    let now = if round.is_some() { "switching" } else { "idle" };
    json!({"running": null, "now": now, "last": null, "round": round})
}

/// Asks `pai-act` as the updater does, by the updater's own way ([`speak::Line`]), on the host's clock, by which every
/// ask is taken: a line of its own words, or `back`, the line it takes back. The play waits for no answer: whether it
/// was refused comes back.
fn ask_act(bus: &Bus, id: String, back: Option<&str>) -> std::sync::mpsc::Receiver<bool> {
    let ask = match back {
        Some(line) => {
            json!({"id": id, "at_us": pai_ipc::monotonic_us(), "cause": null, "from": "part",
            "action": {"kind": "withdraw", "what": line, "args": {ActRequest::SOURCE: "part:update"}}})
        }
        None => {
            let line = speak::Line {
                part: "update",
                says: speak::Says::Words(pai_msgs::update_line::UPDATING_NOW),
                waits: Duration::from_micros(2 * UPDATE_MOMENT_US),
                first: true,
                only_if_here: true,
                voice: None,
            };
            json!(line.asked(&id).expect("the updater's line is a right ask"))
        }
    };
    let (tell, refused) = std::sync::mpsc::channel();
    let root = bus.root().to_owned();
    std::thread::spawn(move || {
        let (service, stem) = (ActAskReply::SERVICE, ActAskReply::STEM);
        let answer = Bus::new(&root)
            .and_then(|hosts| Client::new_private(&hosts, service, stem, "update"))
            .and_then(|mut act| act.call(&id, &ask, ACT_ANSWERS_WITHIN));
        if let Err(error) = &answer {
            eprintln!("pai-sim: the updater's ask: {error}");
        }
        let _ = tell.send(answer.is_ok_and(|answer| answer["turn"] == "refused"));
    });
    refused
}

/// How long `pai-act` may take to say what becomes of an ask, in real time (`pai_ipc::speak`).
const ACT_ANSWERS_WITHIN: Duration = Duration::from_secs(8);

/// Whether the scene mutes (`mute`, `unmute`).
fn mutes(events: &[Event]) -> bool {
    events.iter().any(|event| matches!(event.act, Act::Mute(_)))
}

/// Whether the scene has a camera (`camera open`, `camera shut`, `camera thing`, `camera film`).
fn uses_the_camera(events: &[Event]) -> bool {
    events.iter().any(|event| {
        matches!(
            event.act,
            Act::Camera(_) | Act::CameraThing | Act::CameraFilm(_)
        )
    })
}

/// How much of the scene until `at` a `pass` let go by unplayed.
fn passed(events: &[Event], at: Duration) -> Duration {
    let spans = events.iter().filter_map(|event| match event.act {
        Act::Pass(until) if until <= at => Some(until - event.at),
        _ => None,
    });
    spans.sum()
}

/// `pai-sim scene FILE DIR`: plays the scene in `file` on the bus of the lamp
/// in `dir`, on its scene clock (`DIR/scene-clock`): the one `scene-clock`
/// made, which it goes on from, or else a new one at the real time now. The
/// clock moves a look at a time, as fast as it can go. A process of the
/// virtual lamp that attaches to that clock reads the scene's time.
pub fn run(file: &Path, dir: &Path, speed: Option<f64>) -> io::Result<Played> {
    let text = fs::read_to_string(file)?;
    let events = parse(&text).map_err(io::Error::other)?;
    let root = crate::real_voice::bus_root(dir, std::env::var_os("XDG_RUNTIME_DIR").as_deref());
    fs::create_dir_all(&root)?;
    let clock = match Clock::attach(&clock_path(dir)) {
        Ok(clock) => clock,
        Err(_) => make_clock(dir)?,
    };
    let bus = clock.bus(&root)?;
    // The schedule takes a reminder from the mind and a few others by name, and pai-gate a mute from pai-controls: a
    // scene with either goes in the parts' table as that part (units.rs), as it
    // must on Linux, where a process pai-sim did not start is in no row and is
    // refused.
    if sets_a_reminder(&events) {
        crate::units::started_outside(&fs::canonicalize(&root)?, std::process::id(), "pai-mind")?;
    }
    if mutes(&events) {
        let button = &GateMuteRequest::CALLERS[0];
        crate::units::standing_in_too(&fs::canonicalize(&root)?, button.unit, button.user)?;
    }
    // `stop/heard` is read from pai-stop alone: a scene with a stop sound says it as that part too.
    if events
        .iter()
        .any(|event| matches!(event.act, Act::StopSound(_)))
    {
        for writer in StopHeard::WRITERS {
            crate::units::standing_in_too(&fs::canonicalize(&root)?, writer.unit, writer.user)?;
        }
    }
    // The updater's asks are taken from its unit alone.
    if events
        .iter()
        .any(|event| matches!(event.act, Act::Update(_)))
    {
        crate::units::standing_in_too(
            &fs::canonicalize(&root)?,
            pai_msgs::ActAskReply::UPDATER,
            "root",
        )?;
    }
    // The stream takes a picture from the eyes alone.
    let sees = uses_the_camera(&events);
    if sees {
        for writer in pai_msgs::camera_glimpse::SERVER {
            crate::units::standing_in_too(&fs::canonicalize(&root)?, writer.unit, writer.user)?;
        }
        if speed.is_some_and(|speed| speed > 1.0) {
            return Err(io::Error::other(
                "a scene with camera plays at real time: --speed 1 at most (a permission's life is the host's)",
            ));
        }
    }
    // The schedule keeps the host's time: a scene that sets a reminder plays
    // at real time, never faster.
    let reminds = sets_a_reminder(&events);
    let speed = match speed {
        Some(speed) if reminds && speed > 1.0 => {
            return Err(io::Error::other(
                "a scene with remind plays at real time: --speed 1 at most (the schedule keeps the host's time)",
            ));
        }
        None if reminds || sees => Some(1.0),
        speed => speed,
    };
    let options = Options {
        warmup: WARMUP,
        schedule_root: Some(root.clone()),
        real_body: Some(Bus::new(&root)?),
        camera: Some(Bus::new(&root)?),
    };
    play_paced(&events, &clock, &bus, &options, speed, |_| true)
}

/// Waits for the next look, `due` after `began`. At real speed the clock goes on meanwhile, so that what is told by it (how
/// old a picture is by the time the head turns to a face in it) is as long as it took.
fn wait_for(clock: &Clock, due: Duration, began: std::time::Instant, speed: f64) {
    let look = clock.read().ok();
    loop {
        let left = due.saturating_sub(began.elapsed());
        if left.is_zero() {
            return;
        }
        std::thread::sleep(left.min(CLOCK_STEP));
        // Never as far as the next look: that is the player's own to say.
        let left = due.saturating_sub(began.elapsed()).mul_f64(speed);
        let gone = LOOK_EVERY.checked_sub(left.max(Duration::from_millis(1)));
        if speed <= 1.0
            && let (Some(look), Some(gone)) = (look, gone)
        {
            let _ = clock.stand_at(look, gone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::TouchIntent;
    use std::time::Instant;

    fn folder(tag: &str) -> PathBuf {
        let dir = crate::test_root().join(format!("scene-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bus")).unwrap();
        dir
    }

    #[test]
    fn the_first_two_looks_are_a_step_apart_at_real_speed() {
        let dir = folder("first-look");
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 0).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let events = parse("0 arrive\n1 end\n").unwrap();
        let mut looks = Vec::new();
        let began = Instant::now();
        play_paced(
            &events,
            &clock,
            &bus,
            &Options::default(),
            Some(1.0),
            |at| {
                looks.push((at, began.elapsed()));
                looks.len() < 2
            },
        )
        .unwrap();
        assert_eq!(looks[0].0, Duration::ZERO);
        assert_eq!(looks[1].0, LOOK_EVERY);
        assert!(looks[1].1 >= LOOK_EVERY);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_scene_reads_its_words_times_and_order() {
        let events = parse(
            "# a desk\n0 arrive\n0:05 sit\n30 say Hey Lamp, what's on today?\n9:30 stand\n9:32 leave\n10:00 end\n",
        )
        .unwrap();
        assert_eq!(events.len(), 6);
        assert_eq!(events[1].at, Duration::from_secs(5));
        assert_eq!(
            events[2].act,
            Act::Say("Hey Lamp, what's on today?".to_owned())
        );
        assert_eq!(events[3].at, Duration::from_secs(570));
        assert!(parse("5 arrive\n3 sit").unwrap_err().contains("line 2"));
        assert!(parse("1 dance").unwrap_err().contains("line 1"));
        assert!(parse("1 say").is_err());
        assert!(parse("# nothing\n").is_err());
    }

    /// Every scene file in `scenes/` reads, so a broken one fails here, not
    /// on Monday.
    #[test]
    fn every_scene_file_reads() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("scenes");
        let mut read = 0;
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "scene") {
                let text = fs::read_to_string(&path).unwrap();
                parse(&text).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
                read += 1;
            }
        }
        assert!(read >= 5, "{read} scene files");
    }

    /// Acceptance scenes 3 and 4: the reminder is set at 0:00 and falls due at
    /// 0:30, inside the person's talk (0:25 to 0:40), and scene 4 plays
    /// scene 3's events (it differs by its model script alone).
    #[test]
    fn the_reminder_scenes_fall_due_while_the_person_talks() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("scenes");
        let read = |name: &str| parse(&fs::read_to_string(folder.join(name)).unwrap()).unwrap();
        let steady = read("reminder.scene");
        let stalled = read("reminder-stalled.scene");
        assert_eq!(steady, stalled);
        let due = steady.iter().find_map(|e| match &e.act {
            Act::Remind(due, text) => Some((e.at, *due, text.clone())),
            _ => None,
        });
        assert_eq!(
            due,
            Some((
                Duration::ZERO,
                Duration::from_secs(30),
                "Time for the call.".to_owned()
            ))
        );
        let talk = steady
            .iter()
            .find_map(|e| match e.act {
                Act::Talk(until) => Some((e.at, until)),
                _ => None,
            })
            .unwrap();
        assert!(talk.0 < Duration::from_secs(30) && Duration::from_secs(30) < talk.1);
        assert!(steady.last().is_some_and(|e| e.act == Act::End));
    }

    /// `restart PROGRAM` leaves its file in the lamp's folder, and `press` its time beside the clock.
    #[test]
    fn a_scene_restarts_a_program_and_presses_the_button() {
        for bad in [
            "restart",
            "restart bash",
            "restart pai-",
            "restart pai-../x",
            "restart pai-mind soon",
            "hang pai-world",
            "hang pai-world 0",
            "hang bash 5",
            "press hard",
        ] {
            assert!(parse(&format!("0 {bad}\n1 end\n")).is_err(), "{bad}");
        }
        let dir = folder("again");
        let events =
            parse("0 arrive\n1 restart pai-mind 5\n1 restart pai-gate\n1 hang pai-world 9\n2 press\n3 end\n").unwrap();
        let clock = Clock::create(&clock_path(&dir), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        play(&events, &clock, &bus, |_| true).unwrap();
        for (program, gone) in [
            ("pai-mind", "5"),
            ("pai-gate", "0"),
            ("pai-world", "hang 9"),
        ] {
            assert_eq!(fs::read_to_string(again_path(&dir, program)).unwrap(), gone);
        }
        assert_eq!(clock.pressed_us(), Some(3_000_000));
        let _ = fs::remove_dir_all(&dir);
    }

    /// A scene goes on from a clock made beforehand, so the recorder and the
    /// loop attach before it plays; without one it makes its own.
    #[test]
    fn a_scene_plays_on_the_clock_made_before_it() {
        let dir = folder("before");
        let made = make_clock(&dir).unwrap();
        let start = made.read().unwrap();
        let file = dir.join("one.scene");
        fs::write(&file, "0 arrive\n0:10 end\n").unwrap();
        // The recorder's own view of the clock, attached before the scene.
        let recorder = Clock::attach(&clock_path(&dir)).unwrap();
        run(&file, &dir, None).unwrap();
        let after = recorder.read().unwrap();
        assert_eq!(after.monotonic_us - start.monotonic_us, 10_000_000);
        assert_eq!(after.wall_ms - start.wall_ms, 10_000);
        let _ = fs::remove_dir_all(&dir);
    }

    /// `mute` and `unmute` ask the gate, as the button does; a line said while muted is on no topic, and one after
    /// `unmute` is.
    #[test]
    fn a_muted_scene_asks_the_gate_and_hears_no_line() {
        use pai_bus::service::{Server, Writer};
        let dir = folder("mute");
        let events = parse(
            "0 arrive\n0:01 mute\n0:02 say hello there\n0:04 unmute\n0:05 say thanks\n0:06 end\n",
        )
        .unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut gate = Server::bind_private(
            &Bus::new(dir.join("bus")).unwrap(),
            GateMuteRequest::SERVICE,
            GateMuteRequest::STEM,
            "gate",
            &[Writer::same_user()],
        )
        .unwrap();
        let mut heard = bus
            .subscribe_typed(Speech::TOPICS[0], "scene_test", Speech::TYPE)
            .unwrap();
        let (mut asked, mut lines) = (Vec::new(), Vec::new());
        let mut serve = |within: Duration| {
            while let Some(request) = gate.recv(within).unwrap() {
                let ask: GateMuteRequest = serde_json::from_value(request.body.clone()).unwrap();
                assert_eq!((ask.by, ask.check()), (GateMuteBy::Button, Ok(())));
                asked.push(ask.muted);
                let kept = serde_json::json!({"muted": ask.muted, "kept": true});
                gate.reply(request, Ok(kept)).unwrap();
            }
        };
        play_with(&events, &clock, &bus, &Options::default(), |_| {
            serve(Duration::from_millis(20));
            while let Some(said) = heard.recv(Duration::ZERO).unwrap() {
                lines.push(said.parse::<Speech>().unwrap().text);
            }
            true
        })
        .unwrap();
        serve(Duration::from_millis(500));
        assert_eq!(asked, [true, false]);
        assert_eq!(lines, ["thanks"]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// `update` says what the updater does: a round that gives the lamp its moment, by whose ask, and
    /// over; and for an Update now it asks `pai-act` to have it said, first and in its own words, and
    /// takes that back.
    #[test]
    fn an_update_in_a_scene_is_the_updaters_own_word() {
        let dir = folder("update");
        let events =
            parse("0:01 update now\n0:02 update over\n0:03 update auto\n0:04 end\n").unwrap();
        assert!(parse("0:01 update soon\n").is_err());
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut says = bus
            .subscribe_typed(UpdateStatus::TOPIC, "scene_test", UpdateStatus::TYPE)
            .unwrap();
        let mut act = an_act(&bus);
        let (mut told, mut asked) = (Vec::new(), Vec::new());
        play_with(&events, &clock, &bus, &Options::default(), |_| {
            // The play goes faster than the asks, which are threads of their own.
            let wait = Duration::from_millis(if asked.len() < 2 { 20 } else { 0 });
            asked.extend(taken(&mut act, wait));
            while let Some(said) = says.recv(Duration::ZERO).unwrap() {
                let now: UpdateStatus = said.parse().unwrap();
                let round = now.round.as_ref();
                assert!(round.is_none_or(|round| round.giving_way() && now.now == "switching"));
                told.push(round.map(|round| (round.asked_now(), round.asked_auto())));
            }
            true
        })
        .unwrap();
        assert_eq!(told, [Some((true, false)), None, Some((false, true))]);
        let [line, over] = &asked[..] else {
            panic!("one line and its end: {asked:?}");
        };
        assert_eq!(line.source(), Some("part:update"));
        assert!(line.goes_first() && line.only_if_here());
        assert_eq!(
            line.piece.as_ref().unwrap().text,
            pai_msgs::update_line::UPDATING_NOW
        );
        assert_eq!(over.action.kind, pai_msgs::ActionKind::Withdraw);
        assert_eq!(over.action.what, line.id);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The updater's words have begun when its moment is over: the round goes on until they are said,
    /// and they aren't taken back.
    #[test]
    fn an_update_in_a_scene_lets_the_lamp_finish_its_sentence() {
        let dir = folder("update-begun");
        let events = parse("0:01 update now\n0:02 update over\n0:06 end\n").unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut says = bus
            .subscribe_typed(UpdateStatus::TOPIC, "scene_test", UpdateStatus::TYPE)
            .unwrap();
        let mut act = an_act(&bus);
        let mut goes = bus
            .publisher_declared(ActProgress::TOPIC, &ActProgress::declaration(), "act")
            .unwrap();
        let (mut asked, mut over_at, mut told_at) = (Vec::new(), None, None);
        play_with(&events, &clock, &bus, &Options::default(), |at| {
            let wait = if at >= Duration::from_secs(1) && asked.is_empty() {
                Duration::from_secs(5)
            } else {
                Duration::ZERO
            };
            for ask in taken(&mut act, wait) {
                let of = (ask.id.as_str(), None);
                let kind = pai_msgs::ActSort::Speech;
                let started = ActProgress::started(of, kind, "say".into(), 1, 0);
                goes.publish_json(1, &started).unwrap();
                asked.push(ask);
            }
            if told_at.is_none() && at >= Duration::from_secs(4) {
                told_at = Some(at);
                let end = json!({"id": asked[0].id, "status": "done", "kind": "speech", "what": "say",
                    "at_us": 1, "took_ms": 1});
                goes.publish_json(1, &end).unwrap();
            }
            while let Some(said) = says.recv(Duration::ZERO).unwrap() {
                if said.parse::<UpdateStatus>().unwrap().round.is_none() {
                    over_at = Some(at);
                }
            }
            true
        })
        .unwrap();
        assert_eq!(asked.len(), 1, "not taken back: {asked:?}");
        assert!(over_at >= told_at && told_at.is_some(), "{over_at:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// A `pai-act` for the updater's asks, on the host's clock as the lamp's is.
    fn an_act(bus: &Bus) -> pai_bus::service::Server {
        use pai_bus::service::{Caller, Server, Writer};
        let unit = ActAskReply::UPDATER;
        let caller = Caller {
            pid: 1,
            uid: 0,
            unit: Some(unit.to_owned()),
        };
        let (service, stem) = (ActAskReply::SERVICE, ActAskReply::STEM);
        let allowed = [Writer::new(unit, "root")];
        let hosts = Bus::new(bus.root()).unwrap();
        Server::bind_private_for_test(&hosts, service, stem, "act", &allowed, caller).unwrap()
    }

    /// The asks that came to it, each taken, the first within `wait`.
    fn taken(act: &mut pai_bus::service::Server, mut wait: Duration) -> Vec<ActRequest> {
        let mut asks = Vec::new();
        while let Some(mut call) = act.recv(std::mem::take(&mut wait)).unwrap() {
            let ask: ActRequest = serde_json::from_value(call.body.take()).unwrap();
            ask.check().unwrap();
            let given = ActAskReply {
                turn: "given".to_owned(),
                ..ActAskReply::default()
            };
            act.reply(call, Ok(json!(given))).unwrap();
            asks.push(ask);
        }
        asks
    }

    /// `remind AT TEXT`: the real schedule is asked on real time, its status
    /// for the guard, then a set due in `AT` less the event's own time.
    #[test]
    fn a_reminder_is_set_in_the_schedule_due_at_its_scene_time() {
        use pai_bus::service::{Caller, Server, Writer};
        let dir = folder("remind");
        let events = parse("0:05 remind 0:30 Time for the call.\n0:06 end\n").unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        // The schedule on real time, as it runs.
        let real = Bus::new(dir.join("bus")).unwrap();
        let mut schedule = Server::bind_private_for_test(
            &real,
            "schedule/call",
            "pai_msgs/ScheduleCall",
            "schedule",
            // `root` is a user every test machine has.
            &[Writer::new("pai-mind.service", "root")],
            Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-mind.service".into()),
            },
        )
        .unwrap();
        let played = std::thread::scope(|scope| {
            let server = scope.spawn(move || {
                let status = schedule
                    .recv(Duration::from_secs(10))
                    .unwrap()
                    .expect("status");
                let asked_status = status.body.clone();
                let store = "0123456789abcdef0123456789abcdef";
                schedule
                    .reply(
                        status,
                        Ok(json!({"ok": true, "store_id": store, "revision": 7, "items": 0})),
                    )
                    .unwrap();
                let set = schedule
                    .recv(Duration::from_secs(10))
                    .unwrap()
                    .expect("set");
                let asked_set = set.body.clone();
                schedule
                    .reply(set, Ok(json!({"ok": true, "id": 1})))
                    .unwrap();
                (asked_status, asked_set)
            });
            let options = Options {
                schedule_root: Some(dir.join("bus")),
                ..Options::default()
            };
            let played = play_with(&events, &clock, &bus, &options, |_| true).unwrap();
            let (status, set) = server.join().unwrap();
            assert_eq!(status, json!({"op": "status"}));
            assert_eq!(set["op"], "set");
            assert_eq!(set["text"], "Time for the call.");
            assert_eq!(set["when"], json!({"kind": "after", "seconds": 25}));
            assert_eq!(set["guard"]["store_id"], "0123456789abcdef0123456789abcdef");
            assert_eq!(set["guard"]["revision"], 7);
            played
        });
        assert_eq!(played.reminders, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The slide's word is beside the clock from the look it falls due, and
    /// the next scene starts with none.
    #[test]
    fn a_scene_leaves_the_slide_beside_the_clock() {
        let dir = folder("slide");
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let seen = |text: &str| {
            let mut slides = Vec::new();
            play(&parse(text).unwrap(), &clock, &bus, |_| {
                slides.push(clock.slide());
                true
            })
            .unwrap();
            slides.dedup();
            slides
        };
        assert_eq!(
            seen("0 arrive\n1 slide closed\n2 slide open\n3 slide closed\n4 end\n"),
            [Slide::NotWired, Slide::Closed, Slide::Open, Slide::Closed]
        );
        assert_eq!(clock.slide(), Slide::Closed);
        assert_eq!(seen("0 arrive\n1 end\n"), [Slide::NotWired]);
        assert!(parse("0 slide ajar").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_line_spoken_begins_then_its_words_come() {
        let events = parse("0 arrive\n5 speak 8 the kettle is on\n6 look away\n10 end\n").unwrap();
        let words = "the kettle is on".to_owned();
        assert_eq!(
            events[1].act,
            Act::Speak(Duration::from_secs(8), words.clone())
        );
        // That there is a word in it is told long before its words are, and never of a line that is over by then.
        let word = Event {
            at: Duration::from_millis(5_700),
            act: Act::Word,
        };
        assert_eq!(events[2], word);
        assert_eq!(events[3].act, Act::LookAway(true));
        assert_eq!(
            events[4],
            Event {
                at: Duration::from_secs(8),
                act: Act::Say(words)
            }
        );
        // Its name is heard while the line is still being said, and once; in a line hardly longer than the name, with its words.
        let events = parse("5 speak 9 Hey Lamp, what do bees make?\n10 end\n").unwrap();
        let line = "Hey Lamp, what do bees make?".to_owned();
        assert_eq!(events[1].act, Act::Word);
        assert_eq!(events[2].act, Act::Name(line.clone()));
        assert!(events[2].at > Duration::from_secs(6) && events[2].at < Duration::from_secs(7));
        assert_eq!(events[3].act, Act::Say(line));
        let events = parse("5 speak 5.2 Hey Lamp\n10 end\n").unwrap();
        assert_eq!(events[1].at, events[2].at);
        assert_eq!(events[1].act, Act::Name("Hey Lamp".to_owned()));
        assert!(parse("5 speak 4 too early").unwrap_err().contains("line 1"));
        let events = parse("5 speak 8 the kettle is on\n7 pause the kettle\n10 end\n").unwrap();
        assert_eq!(events[2].act, Act::Pause("the kettle".to_owned()));
        for wrong in ["9 pause the kettle", "7 pause a pot"] {
            let scene = format!("5 speak 8 the kettle is on\n{wrong}\n10 end\n");
            assert!(parse(&scene).unwrap_err().contains("pause"), "{wrong}");
        }
        let events = parse("5 sound 5.8\n10 end\n").unwrap();
        assert_eq!(events[0].act, Act::Sound(Duration::from_millis(5_800)));
        assert_eq!(
            events[1],
            Event {
                at: Duration::from_millis(5_800),
                act: Act::SoundOver
            }
        );
        assert!(parse("5 sound").is_err());
        assert!(parse("5 speak 8").is_err());
        assert!(parse("5 speak 12 cut off\n10 end").is_err());
    }

    #[test]
    fn talk_and_the_lamps_pose_read_as_words() {
        let events =
            parse("0 arrive\n0:10 talk 0:20\n0:30 lamp stands\n0:40 lamp folds\n").unwrap();
        assert_eq!(events[1].act, Act::Talk(Duration::from_secs(20)));
        assert_eq!(events[2].act, Act::LampStands(true));
        assert_eq!(events[3].act, Act::LampStands(false));
        let turns = parse("1 lamp turns -90").unwrap();
        assert_eq!(turns[0].act, Act::LampTurns(-90));
        let [still, aside] = [0.0, 1.0].map(|by| turned_pose(true, by).position);
        assert!((aside[0] - still[0] - 1.0).abs() < 1e-9 && aside[1..] == still[1..]);
        assert!(parse("1 lamp turns far").is_err());
        assert!(parse("1 lamp turns 200").is_err());
        assert!(parse("0:10 talk 0:05").unwrap_err().contains("line 1"));
        assert!(parse("0:10 talk").is_err());
        assert!(parse("0:10 lamp dances").is_err());
        let events = parse("0 remind 0:30 Time for the call.\n").unwrap();
        assert_eq!(
            events[0].act,
            Act::Remind(Duration::from_secs(30), "Time for the call.".to_owned())
        );
        assert!(parse("0:40 remind 0:30 too late").is_err());
        assert!(parse("0 remind 0:30").is_err());
    }

    /// Between two looks the clock goes on at real speed, short of the next look; faster than that it stands.
    #[test]
    fn at_real_speed_the_clock_goes_on_between_two_looks() {
        let dir = folder("goes-on");
        for (speed, least, most) in [(1.0, 150, 199), (2.0, 0, 0)] {
            let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
            wait_for(&clock, LOOK_EVERY.div_f64(speed), Instant::now(), speed);
            let gone = (clock.read().unwrap().monotonic_us - 1_000_000) / 1_000;
            assert!((least..=most).contains(&gone), "{speed}: {gone} ms");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// Across the room their face is small, in the same place, until they are near again or come in anew.
    #[test]
    fn somebody_across_the_room_has_a_small_face() {
        assert!(parse("0:05 far left").is_err());
        let events =
            parse("0 arrive\n0:02 far\n0:04 near\n0:06 far\n0:08 arrive\n0:10 end\n").unwrap();
        let dir = folder("far");
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut seen = Vec::new();
        play(&events, &clock, &bus, |at| {
            if at.as_secs() % 2 == 1 && at.subsec_millis() == 0 {
                let faces = bus.latest(Faces::TOPIC).unwrap().unwrap();
                let face = &faces.parse::<Faces>().unwrap().faces[0];
                let hundredths = |share: f32| (share * 100.0).round() as i32;
                seen.push((
                    hundredths(face.ymax - face.ymin),
                    hundredths((face.xmin + face.xmax) / 2.0),
                ));
            }
            true
        })
        .unwrap();
        assert_eq!(seen, [(60, 50), (10, 50), (60, 50), (10, 50), (60, 50)]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The joints as the real `pai-body` says them: with no clock in the header, and good for a second.
    fn real_joints(host: &Bus) -> Publisher {
        let mut joints = host
            .publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")
            .unwrap();
        joints.expires_after(Some(JOINTS_LAST));
        joints
    }

    /// Someone with a place in the room is seen from where the base points: at the right as they come in, in the middle once it
    /// has turned to them, and on the other side when it has turned past.
    #[test]
    fn a_place_in_the_room_is_seen_from_where_the_base_points() {
        assert!(parse("0 arrive there").is_err());
        let events = parse("0 arrive right there\n0:06 end\n").unwrap();
        assert_eq!(events[0].act, Act::Arrive(ComesIn::ThereRight));
        let dir = folder("there");
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let host = Bus::new(dir.join("bus")).unwrap();
        let mut joints = real_joints(&host);
        let options = Options {
            real_body: Some(host),
            ..Options::default()
        };
        let to_them = f64::from(2.0 * THERE)
            * f64::from(pai_msgs::head_settle::CAMERA_TURN[0])
            * std::f64::consts::TAU
            / 4_096.0;
        let mut seen = Vec::new();
        play_with(&events, &clock, &bus, &options, |at| {
            let mut said = pose(true);
            said.position[0] = to_them
                * match at.as_secs() {
                    0..2 => 0.0,
                    2..4 => 1.0,
                    _ => 1.5,
                };
            // The body's own clock counts from its start, as on a lamp.
            joints
                .publish_json(1 + at.as_micros() as u64, &said)
                .unwrap();
            if [1, 3, 5].contains(&at.as_secs()) && at.subsec_millis() == 600 {
                let faces = bus.latest(Faces::TOPIC).unwrap().unwrap();
                let age = faces.parse::<FacesAged>().unwrap().age_ms;
                assert!(age.is_some_and(|ms| ms < 5_000), "{age:?}");
                let face = &faces.parse::<Faces>().unwrap().faces[0];
                seen.push((face.xmin + face.xmax) / 2.0 - 0.5);
            }
            true
        })
        .unwrap();
        assert_eq!(seen.len(), 3);
        for (is, want) in seen.iter().zip([THERE, 0.0, -THERE / 2.0]) {
            assert!((is - want).abs() < 0.001, "{seen:?}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// `another arrives` puts a second face beside the first, and `another leaves` takes it away.
    #[test]
    fn another_face_comes_in_beside_the_first_and_leaves() {
        let dir = folder("another");
        let events =
            parse("0 arrive\n0:05 another arrives\n0:10 another leaves\n0:15 end\n").unwrap();
        assert_eq!(events[1].act, Act::Another(true));
        assert!(parse("0:05 another").is_err());
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut seen = Vec::new();
        play(&events, &clock, &bus, |at| {
            if [3, 7, 12].contains(&at.as_secs()) && at.subsec_millis() == 0 {
                let faces = bus.latest(Faces::TOPIC).unwrap().unwrap();
                let faces = faces.parse::<Faces>().unwrap().faces;
                let ids: Vec<String> = faces.iter().map(|face| face.id.clone()).collect();
                seen.push(ids.join(" "));
            }
            true
        })
        .unwrap();
        assert_eq!(seen, ["scene0", "scene0 another0", "scene0"]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The second one alone is somebody there, and they turn away and talk as they are told to.
    #[test]
    fn the_second_one_stays_turns_away_and_talks() {
        let dir = folder("another-alone");
        let text = "0 arrive\n0:02 another arrives\n0:04 leave\n0:04 another looks away\n0:28 another talks 0:32\n0:34 another looks back\n0:36 another leaves\n1:00 end\n";
        assert!(parse("0:05 another talks").is_err());
        assert!(parse("0:05 another talks 0:05").is_err());
        let events = parse(text).unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut seen = Vec::new();
        play(&events, &clock, &bus, |at| {
            if [3, 27, 30, 35, 59].contains(&at.as_secs()) && at.subsec_millis() == 0 {
                let faces = bus.latest(Faces::TOPIC).unwrap().unwrap();
                let faces = faces.parse::<Faces>().unwrap().faces;
                let there = bus.latest(RoomPresence::TOPIC).unwrap().unwrap();
                let there = there.parse::<RoomPresence>().unwrap().someone;
                let last = faces.last().map(|face| {
                    let speaks = face.speaking.as_ref().map(|said| said.state);
                    (face.facing, speaks == Some(SpeakingState::Yes))
                });
                seen.push((faces.len(), there, last));
            }
            true
        })
        .unwrap();
        assert_eq!(
            seen,
            [
                (2, true, Some((Some(true), false))),
                (1, true, Some((Some(false), false))),
                (1, true, Some((Some(false), true))),
                (1, true, Some((Some(true), false))),
                (0, false, None),
            ],
            "alone for longer than presence holds a face, and still somebody"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// `known ID`: whoever waits on `eyes/known` is told whose the face in view is, by its number then,
    /// and nobody while none is in view or nobody is known.
    #[test]
    fn the_scenes_eyes_say_whom_they_know() {
        let who = "p-00000000000000a1";
        let text = format!(
            "0 arrive\n0:02 known {who}\n0:04 leave\n0:06 face new\n0:06 arrive\n0:08 known nobody\n0:10 end\n"
        );
        assert!(parse("0 known Ada\n").is_err());
        let events = parse(&text).unwrap();
        let dir = folder("known");
        let clock = Clock::create(&dir.join("clock"), 5_000_000, 0).unwrap();
        let root = dir.join("bus");
        let bus = clock.bus(&root).unwrap();
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut rev, mut last) = (None, None);
            loop {
                let within = pai_msgs::known::WAIT_WITHIN;
                let Ok(said) = pai_ipc::eyes_who::wait(&root, "world", rev, within) else {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                };
                let answer = pai_msgs::known::known_answer(&said.to_string()).unwrap();
                rev = answer.rev;
                let now = answer.id.zip(answer.face);
                if last.as_ref() != Some(&now) {
                    last = Some(now.clone());
                    if tell.send(now).is_err() {
                        return;
                    }
                }
            }
        });
        assert!(play(&events, &clock, &bus, |_| true).is_err());
        let options = Options {
            camera: Some(Bus::new(dir.join("bus")).unwrap()),
            ..Options::default()
        };
        play_with(&events, &clock, &bus, &options, |_| {
            std::thread::sleep(Duration::from_millis(40));
            true
        })
        .unwrap();
        let _ = fs::remove_dir_all(&dir);
        let told: Vec<_> = told.try_iter().collect();
        let known = |face: &str| Some((who.to_owned(), face.to_owned()));
        assert_eq!(told, [None, known("scene0"), None, known("scene1"), None]);
    }

    /// `print KEY` and `remember` on `eyes/who`: the face in view is kept under its name, a print kept under another one is
    /// answered `known_as`, and after a night the same print is known again by memory's id for the name, another print never.
    #[test]
    fn a_remembered_print_is_known_again_and_another_is_not() {
        let text = "0 arrive\n0 print one\n0:04 leave\n0:06 face new\n0:06 print two\n0:06 arrive\n0:10 leave\n\
                    0:11 pass 30000\n30000 face new\n30000 print one\n30000 arrive\n30004 end\n";
        assert!(parse("0 print\n").is_err());
        let events = parse(text).unwrap();
        let dir = folder("print");
        let clock = Clock::create(&dir.join("clock"), 5_000_000, 0).unwrap();
        let root = dir.join("bus");
        let bus = clock.bus(&root).unwrap();
        let options = Options {
            camera: Some(Bus::new(&root).unwrap()),
            ..Options::default()
        };
        let ask = |body: Value| {
            pai_ipc::eyes_who::ask(&root, "act", &body, Duration::from_secs(5)).unwrap()
        };
        let remember = |name: &str, face: &str| json!({"remember": name, "one_face": true, "of": {"face": face}});
        let (mut answers, mut known) = (Vec::new(), Vec::new());
        std::thread::scope(|scope| {
            let (mut asking, mut waiting) = (Vec::new(), Vec::new());
            play_with(&events, &clock, &bus, &options, |at| {
                let ms = at.as_millis();
                let asks: &[Value] = match ms {
                    1_000 => &[remember("Ada", "scene0")],
                    2_000 => &[remember("Bo", "scene0"), remember("Ada", "scene9")],
                    7_000 => &[remember("Bo", "scene1")],
                    30_002_000 => &[json!({"list": true})],
                    _ => &[],
                };
                for body in asks {
                    let (ask, body) = (&ask, body.clone());
                    asking.push(scope.spawn(move || ask(body)));
                    std::thread::sleep(Duration::from_millis(100));
                }
                if [600, 3_000, 8_000, 30_003_000].contains(&ms) {
                    let root = &root;
                    waiting.push(scope.spawn(move || {
                        let said =
                            pai_ipc::eyes_who::wait(root, "world", None, Duration::from_secs(5))
                                .unwrap();
                        pai_msgs::known::known_answer(&said.to_string()).unwrap().id
                    }));
                    std::thread::sleep(Duration::from_millis(100));
                }
                true
            })
            .unwrap();
            answers = asking.into_iter().map(|one| one.join().unwrap()).collect();
            known = waiting.into_iter().map(|one| one.join().unwrap()).collect();
        });
        let _ = fs::remove_dir_all(&dir);
        let (ada, bo) = (
            pai_msgs::known::person_id("Ada"),
            pai_msgs::known::person_id("Bo"),
        );
        assert_eq!(
            answers,
            [
                json!({"remembered": "Ada"}),
                json!({"known_as": "Ada"}),
                json!({"error": "not_in_the_scene"}),
                json!({"remembered": "Bo"}),
                json!({"people": ["Ada", "Bo"], "ids": [ada.clone(), bo.clone()]}),
            ]
        );
        assert_eq!(known, [None, Some(ada.clone()), Some(bo), Some(ada)]);
    }

    /// `another known ID` is the second face's, and `pass` an hour nobody plays: the clock has it, the pace doesn't wait.
    #[test]
    fn a_second_face_is_known_too_and_an_hour_goes_by_at_once() {
        let (ana, bo) = ("p-00000000000000a1", "p-00000000000000b2");
        assert!(parse("5 pass 3\n").is_err());
        let text = format!(
            "0 arrive\n0 known {ana}\n1 leave\n2 pass 3720\n3720 arrive\n3720 another arrives\n3720 another known {bo}\n3721 end\n"
        );
        let events = parse(&text).unwrap();
        let end = Duration::from_secs(3_721);
        assert_eq!(passed(&events, end), Duration::from_secs(3_718));
        let dir = folder("pass");
        let clock = Clock::create(&dir.join("clock"), 5_000_000, 0).unwrap();
        let root = dir.join("bus");
        let bus = clock.bus(&root).unwrap();
        let options = Options {
            camera: Some(Bus::new(&root).unwrap()),
            ..Options::default()
        };
        let mut looks = 0;
        let asked = std::thread::scope(|scope| {
            let mut asking = None;
            play_with(&events, &clock, &bus, &options, |at| {
                looks += 1;
                if at == end - LOOK_EVERY {
                    let root = &root;
                    asking = Some(scope.spawn(move || {
                        let within = Duration::from_secs(5);
                        pai_ipc::eyes_who::wait(root, "world", None, within).unwrap()
                    }));
                    std::thread::sleep(Duration::from_millis(500));
                }
                true
            })
            .unwrap();
            asking.unwrap().join().unwrap()
        });
        let now_us = clock.read().unwrap().monotonic_us;
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(now_us, 5_000_000 + 3_721_000_000);
        assert!(looks < 25, "{looks} looks");
        let told = pai_msgs::known::known_answer(&asked.to_string()).unwrap();
        assert_eq!(
            (told.id.as_deref(), told.face.as_deref()),
            (Some(ana), Some("scene0"))
        );
        let other = &told.faces[0];
        assert_eq!((other.id.as_str(), other.face.as_str()), (bo, "another0"));
    }

    /// `face new` is the same face in the same place under the next id.
    #[test]
    fn a_face_gets_a_new_id_as_the_eyes_find_it_again() {
        let dir = folder("face");
        let events = parse("0 arrive\n0:05 face new\n0:10 face new\n0:15 end\n").unwrap();
        assert_eq!(events[1].act, Act::NewFace);
        assert!(parse("0:05 face old").is_err());
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        // Its id, and where its middle is across the picture, in hundredths.
        let face = |bus: &Bus| -> Option<(String, i32)> {
            let faces = bus.latest(Faces::TOPIC).ok()??.parse::<Faces>().ok()?;
            let face = faces.faces.first()?;
            let middle = (face.xmin + face.xmax) * 50.0;
            Some((face.id.clone(), middle.round() as i32))
        };
        let mut seen = Vec::new();
        play(&events, &clock, &bus, |at| {
            if [3, 7, 12].contains(&at.as_secs()) && at.subsec_millis() == 0 {
                seen.push((at.as_secs(), face(&bus)));
            }
            true
        })
        .unwrap();
        let id = |n: u32| Some((format!("scene{n}"), 50));
        assert_eq!(seen, [(3, id(0)), (7, id(1)), (12, id(2))]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// `face other` is somebody else's: once it was read twice the eyes say so, and `face new` ends it.
    #[test]
    fn a_face_that_is_somebody_elses_is_said_to_be() {
        let dir = folder("other");
        let events = parse("0 arrive\n0:05 face other\n0:12 face new\n0:15 end\n").unwrap();
        assert_eq!(events[1].act, Act::OtherFace);
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut seen = Vec::new();
        play(&events, &clock, &bus, |at| {
            if [3, 6, 11, 14].contains(&at.as_secs()) && at.subsec_millis() == 0 {
                let said = bus.latest(Faces::TOPIC).unwrap().unwrap();
                seen.push(said.parse::<FacesAged>().unwrap().unlike);
            }
            true
        })
        .unwrap();
        let other = [("scene1".to_owned(), vec!["scene0".to_owned()])];
        let none = std::collections::BTreeMap::new();
        assert_eq!(seen, [none.clone(), none.clone(), other.into(), none]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// A face looks at the lamp until `look away`, and again from `look back`,
    /// as the eyes say it (`facing`, with the yaw past facing while away).
    #[test]
    fn a_face_looks_away_and_back_as_the_eyes_say_it() {
        let dir = folder("look");
        let events = parse("0 arrive\n0:05 look away\n0:10 look back\n0:15 end\n").unwrap();
        assert_eq!(events[1].act, Act::LookAway(true));
        assert_eq!(events[2].act, Act::LookAway(false));
        assert!(parse("0:05 look around").is_err());
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let facing = |bus: &Bus| -> Option<(bool, f32)> {
            let faces = bus.latest(Faces::TOPIC).ok()??.parse::<Faces>().ok()?;
            let face = faces.faces.first()?;
            Some((face.facing?, face.yaw?))
        };
        let mut seen = Vec::new();
        play(&events, &clock, &bus, |at| {
            if [3, 7, 12].contains(&at.as_secs()) && at.subsec_millis() == 0 {
                seen.push((at.as_secs(), facing(&bus)));
            }
            true
        })
        .unwrap();
        assert_eq!(
            seen,
            [
                (3, Some((true, 0.0))),
                (7, Some((false, 0.8))),
                (12, Some((true, 0.0)))
            ]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn music_leaves_fresh_scores_through_the_quiet() {
        let dir = folder("music-quiet");
        let events = parse("0:01 music 0:04\n0:07 music 0:10\n0:18 end\n").unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut samples = Vec::new();
        play(&events, &clock, &bus, |at| {
            if at.subsec_millis() == 0 && matches!(at.as_secs(), 3 | 6 | 9 | 16) {
                let heard = bus.latest(SoundClasses::TOPIC).unwrap().unwrap();
                if let SoundClasses::Scored {
                    scores,
                    styles,
                    window,
                    ..
                } = heard.parse::<SoundClasses>().unwrap()
                {
                    samples.push((scores.music, styles.is_empty(), window.end_us));
                }
            }
            true
        })
        .unwrap();
        assert_eq!(
            samples.iter().map(|s| (s.0, s.1)).collect::<Vec<_>>(),
            [(0.9, false), (0.0, true), (0.9, false), (0.0, true)]
        );
        assert!(samples[3].2 - samples[2].2 >= 6_000_000);
        let _ = fs::remove_dir_all(&dir);
    }

    /// A span of laughter is the ears' laughter score, with no speech, a look
    /// at a time; a laugh's end must come after its start.
    #[test]
    fn a_span_of_laughter_is_said_as_the_ears_say_it() {
        assert!(parse("0 arrive\n0:05 laugh 0:05\n").is_err());
        let dir = folder("laugh");
        let events = parse("0 arrive\n0:05 laugh 0:07\n0:10 end\n").unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut scores = Vec::new();
        let played = play(&events, &clock, &bus, |at| {
            if at.as_secs() == 6 && at.subsec_millis() == 0 {
                let heard = bus.latest(SoundClasses::TOPIC).ok().flatten();
                if let Some(SoundClasses::Scored {
                    scores: s,
                    own_voice,
                    ..
                }) = heard.and_then(|m| m.parse::<SoundClasses>().ok())
                {
                    scores.push((s.laughter, s.speech, own_voice));
                }
            }
            true
        })
        .unwrap();
        // 0:05 to 0:07, a look at a time, and no speech.
        assert_eq!((played.laughing, played.talking), (10, 0));
        assert_eq!(scores, [(0.9, 0.0, OwnVoiceEvidence::Clear)]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// On the phone is said as the eyes read it: at once, every five seconds, and that they work again as soon as it is over.
    #[test]
    fn somebody_on_the_phone_is_said_as_the_eyes_read_it() {
        assert!(parse("0 arrive\n0:05 phone 0:05\n").is_err());
        let dir = folder("phone");
        let events = parse("0 arrive\n0:05 phone 0:17\n0:20 end\n").unwrap();
        assert_eq!(events[1].act, Act::Phone(Duration::from_secs(17)));
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let (mut last, mut said) = (0, Vec::new());
        play(&events, &clock, &bus, |at| {
            let read = bus.latest(HumanDoingNow::TOPIC).ok().flatten();
            if let Some(read) = read.filter(|read| read.header.seq != last) {
                last = read.header.seq;
                let doing = read.parse::<HumanDoingNow>().unwrap().doing;
                said.push((at.as_secs(), doing));
            }
            true
        })
        .unwrap();
        let on = |at| (at, DoingNow::OnACall);
        let (before, after) = ((0, DoingNow::None), (17, DoingNow::Working));
        assert_eq!(said, [before, on(5), on(10), on(15), after]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// A knock is one short `ears/sudden`, at its time.
    #[test]
    fn a_knock_is_said_as_the_ears_say_it() {
        assert!(parse("0 knock loud").is_err());
        let dir = folder("knock");
        let events = parse("0 arrive\n0:02 knock\n0:04 end\n").unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut sudden = bus
            .subscribe_typed(SuddenSound::TOPIC, "check", SuddenSound::TYPE)
            .unwrap();
        let mut heard = Vec::new();
        play(&events, &clock, &bus, |at| {
            while let Ok(Some(message)) = sudden.recv(Duration::ZERO) {
                let sound = message.parse::<SuddenSound>().unwrap();
                sound.check().unwrap();
                heard.push((at.as_secs(), sound.short));
            }
            true
        })
        .unwrap();
        assert_eq!(heard, [(2, true)]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The air is read every 5 s from its time on, and as it is from then.
    #[test]
    fn the_air_is_said_as_its_sensor_says_it() {
        assert!(parse("0 air").is_err() && parse("0 air smoke").is_err());
        let dir = folder("air");
        let events =
            parse("0 arrive\n0:01 air pm2_5=8 co2_ppm=700\n0:12 air pm2_5=300\n0:14 end\n")
                .unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut air = bus
            .subscribe_typed(AirState::TOPIC, "check", AirState::TYPE)
            .unwrap();
        let mut told = Vec::new();
        play(&events, &clock, &bus, |at| {
            while let Ok(Some(message)) = air.recv(Duration::ZERO) {
                let read = message.parse::<AirState>().unwrap();
                read.check().unwrap();
                told.push((at.as_secs(), read.pm2_5, read.co2_ppm));
            }
            true
        })
        .unwrap();
        let clean = |at| (at, Some(8.0), Some(700));
        assert_eq!(
            told,
            [clean(1), clean(6), clean(11), (12, Some(300.0), None)]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// A touch is a hand laid on the head, a stop for a lamp that speaks, and let go a look later: one contact.
    #[test]
    fn a_touch_is_laid_on_and_let_go_as_the_controls_say_it() {
        assert!(parse("0 touch hard").is_err());
        let dir = folder("touch");
        let events = parse("0 arrive\n0:02 touch\n0:04 touch\n0:06 end\n").unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut touches = bus
            .subscribe_typed(TouchEvent::TOPIC, "check", TouchEvent::TYPE)
            .unwrap();
        let mut told = Vec::new();
        play(&events, &clock, &bus, |at| {
            while let Ok(Some(message)) = touches.recv(Duration::ZERO) {
                let touch = message.parse::<TouchEvent>().unwrap();
                touch.check().unwrap();
                told.push((at.as_millis(), touch.contact_id, touch.when_speaking));
            }
            true
        })
        .unwrap();
        assert_eq!(
            told,
            [
                (2_000, 1, TouchIntent::Stop),
                (2_200, 1, TouchIntent::Attend),
                (4_000, 2, TouchIntent::Stop),
                (4_200, 2, TouchIntent::Attend),
            ]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// The camera's word moves the slide the gate goes by, at once.
    #[test]
    fn a_camera_is_open_until_it_is_shut() {
        assert!(parse("0 camera").is_err());
        let dir = folder("camera");
        let events = parse("0 arrive\n0:01 camera open\n0:03 camera shut\n0:05 end\n").unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        assert!(
            play(&events, &clock, &bus, |_| true).is_err(),
            "no bus to answer camera/glimpse on"
        );
        let mut said = Vec::new();
        let options = Options {
            camera: Some(Bus::new(dir.join("bus")).unwrap()),
            ..Options::default()
        };
        play_with(&events, &clock, &bus, &options, |at| {
            if said.last().is_none_or(|(_, was)| *was != clock.slide()) {
                said.push((at, clock.slide()));
            }
            true
        })
        .unwrap();
        let slides: Vec<_> = said.iter().map(|(_, slide)| *slide).collect();
        assert_eq!(slides, [Slide::NotWired, Slide::Open, Slide::Closed]);
        assert!((Duration::from_millis(900)..Duration::from_millis(1_200)).contains(&said[1].0));
        assert!((Duration::from_millis(2_900)..Duration::from_millis(3_200)).contains(&said[2].0));
        let _ = fs::remove_dir_all(&dir);
    }

    /// A film goes at its own pace and its last picture stands. One with no beginning, or a picture that no time names, is refused.
    #[test]
    fn a_film_shows_the_picture_of_its_moment() {
        assert!(parse("0 camera film\n0:01 end\n").is_err());
        let events = parse("0 camera open\n0:01 camera film a folder/of it\n0:02 end\n").unwrap();
        assert_eq!(events[1].act, Act::CameraFilm("a folder/of it".into()));
        assert!(uses_the_camera(&events));
        let dir = folder("film");
        fs::write(dir.join("200.jpg"), b"second").unwrap();
        assert!(Film::from(&dir, 0).is_err(), "no first picture");
        fs::write(dir.join("0.jpg"), b"first").unwrap();
        fs::write(dir.join("about.txt"), b"no picture").unwrap();
        let film = Film::from(&dir, 5_000_000).unwrap();
        for (at_us, shown) in [
            (5_000_000, "first"),
            (5_199_999, "first"),
            (5_200_000, "second"),
            (90_000_000, "second"),
        ] {
            assert_eq!(film.shows(at_us), Some(shown.as_bytes()), "{at_us}");
        }
        fs::write(dir.join("later.jpg"), b"when?").unwrap();
        assert!(Film::from(&dir, 0).is_err(), "named by no time");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The people of a film are the ones who are there, as the eyes read them in each picture; nobody while the camera is shut. Read from other pictures, the
    /// film is refused.
    #[test]
    fn the_people_of_a_film_are_there_as_its_pictures_have_them() {
        use crate::faces::{FILM_FACES, FilmLook};
        let dir = folder("film-faces");
        for ms in [0, 200, 400] {
            fs::write(dir.join(format!("{ms}.jpg")), b"a picture").unwrap();
        }
        let one = |id: &str| -> Face {
            serde_json::from_value(
                json!({"id": id, "xmin": 0.1, "ymin": 0.2, "xmax": 0.2, "ymax": 0.5,
                "confidence": 0.9, "yaw": null, "facing": null, "speaking": null}),
            )
            .unwrap()
        };
        let looks = [vec![], vec![one("1"), one("2"), one("3")], vec![one("2")]];
        let lines = |step: u64| {
            let line = |(n, faces): (u64, &Vec<Face>)| {
                let faces = Faces {
                    faces: faces.clone(),
                };
                let look = FilmLook {
                    ms: n * step,
                    faces,
                };
                serde_json::to_string(&look).unwrap() + "\n"
            };
            (0..).zip(&looks).map(line).collect::<String>()
        };
        let who = |film: &Film, at_us| {
            film.who(at_us)
                .map(|seen| seen.faces.iter().map(|one| one.id.clone()).collect())
        };
        let film = Film::from(&dir, 1_000_000).unwrap();
        assert_eq!(who(&film, 1_300_000), None::<Vec<_>>, "nobody read it");
        fs::write(dir.join(FILM_FACES), lines(200)).unwrap();
        let film = Film::from(&dir, 1_000_000).unwrap();
        for (at_us, ids) in [
            (1_000_000, &[][..]),
            (1_200_000, &["1", "2", "3"]),
            (1_399_999, &["1", "2", "3"]),
            (9_000_000, &["2"]),
        ] {
            assert_eq!(who(&film, at_us).unwrap(), ids, "{at_us}");
        }
        fs::write(dir.join(FILM_FACES), lines(100)).unwrap();
        assert!(Film::from(&dir, 0).is_err(), "of other pictures");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The thing is in the picture afterwards, in its place alone, bright enough on its own to be found.
    #[test]
    fn a_thing_is_laid_in_the_test_picture() {
        assert!(uses_the_camera(
            &parse("0 camera thing\n0:01 end\n").unwrap()
        ));
        let grey = |jpeg: &[u8]| {
            use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};
            let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::Luma);
            let mut decoder = zune_jpeg::JpegDecoder::new_with_options(jpeg, options);
            let grey = decoder.decode().unwrap();
            (grey, decoder.dimensions().unwrap())
        };
        let card = crate::kit_stand_ins::test_card().unwrap();
        let ((was, size), (is, now)) = (grey(&card), grey(&with_a_thing(&card).unwrap()));
        assert_eq!(size, now);
        let (width, height) = size;
        // The mean apart over an eighth by an eighth, from this corner on.
        let apart = |left: usize, top: usize| {
            let points = (top..top + height / 8)
                .flat_map(|y| (left..left + width / 8).map(move |x| y * width + x));
            let (sum, n) = points.fold((0i64, 0i64), |(sum, n), at| {
                (sum + i64::from(is[at]) - i64::from(was[at]), n + 1)
            });
            (sum / n).abs()
        };
        assert!(apart(width * 3 / 4, height * 3 / 4) > 16);
        assert!(apart(width / 4, height / 4) < 4);
    }

    /// A face that comes in at a side is there for a second, wholly in the picture, then in the middle; a plain `arrive`
    /// is in the middle from the start.
    #[test]
    fn a_face_comes_in_at_the_side_and_is_then_in_the_middle() {
        assert!(parse("0 arrive behind").is_err());
        let middles = |scene: &str, tag: &str| {
            let dir = folder(tag);
            let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
            let bus = clock.bus(&dir.join("bus")).unwrap();
            let mut seen = Vec::new();
            play(&parse(scene).unwrap(), &clock, &bus, |at| {
                if [1_000, 1_800, 2_000, 3_000].contains(&at.as_millis()) {
                    let faces = bus.latest(Faces::TOPIC).unwrap().unwrap();
                    let face = faces.parse::<Faces>().unwrap().faces.remove(0);
                    assert!(face.xmin >= 0.0 && face.xmax <= 1.0);
                    seen.push(((face.xmin + face.xmax) * 50.0).round() as i32);
                }
                true
            })
            .unwrap();
            let _ = fs::remove_dir_all(&dir);
            seen
        };
        assert_eq!(
            middles("0:01 arrive right\n0:03 end\n", "right"),
            [75, 75, 50, 50]
        );
        assert_eq!(
            middles("0:01 arrive left\n0:03 end\n", "left"),
            [25, 25, 50, 50]
        );
        assert_eq!(
            middles("0:01 arrive right stays\n0:03 end\n", "right-stays"),
            [75, 75, 75, 75]
        );
        assert_eq!(
            middles("0:01 arrive left stays\n0:03 end\n", "left-stays"),
            [25, 25, 25, 25]
        );
        assert_eq!(
            middles("0:01 arrive\n0:03 end\n", "middle"),
            [50, 50, 50, 50]
        );
    }

    /// A span of talk is the face's `speaking`, yes for the span and no after;
    /// the lamp's pose is `pai-body`'s, standing then folded, with its limits.
    #[test]
    fn a_span_of_talk_and_the_lamps_pose_are_said_as_the_eyes_and_the_body_say_them() {
        let dir = folder("talk");
        let events =
            parse("0 arrive\n0:05 lamp stands\n0:10 talk 0:20\n0:30 lamp folds\n0:40 end\n")
                .unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let speaking = |bus: &Bus| -> Option<SpeakingState> {
            let faces = bus.latest(Faces::TOPIC).ok()??.parse::<Faces>().ok()?;
            Some(faces.faces.first()?.speaking?.state)
        };
        let shoulder = |bus: &Bus| -> Option<f64> {
            let joints = bus
                .latest(JointState::TOPIC)
                .ok()??
                .parse::<JointState>()
                .ok()?;
            joints.position.get(1).copied()
        };
        let mut seen = Vec::new();
        let played = play(&events, &clock, &bus, |at| {
            if [3, 15, 25, 35].contains(&at.as_secs()) && at.subsec_millis() == 0 {
                seen.push((at.as_secs(), speaking(&bus), shoulder(&bus)));
            }
            true
        })
        .unwrap();
        // The ears hear speech for the span, a look at a time: 0:10 to 0:20.
        assert_eq!(played.talking, 50);
        let ears = bus.latest(SoundClasses::TOPIC).unwrap().unwrap();
        assert!(ears.parse::<SoundClasses>().unwrap().check().is_ok());
        let radians = |c: u16| (f64::from(c) - 2048.0) * std::f64::consts::TAU / 4096.0;
        let up = Some(radians(crate::servo::FC4B.stand[3]));
        let down = Some(radians(crate::servo::FC4B.found[1]));
        assert_eq!(
            seen,
            vec![
                (3, Some(SpeakingState::No), None),
                (15, Some(SpeakingState::Yes), up),
                (25, Some(SpeakingState::No), up),
                (35, Some(SpeakingState::No), down),
            ],
            "{played:?}"
        );
        let limits = bus
            .latest(BodyLimits::TOPIC)
            .unwrap()
            .unwrap()
            .parse::<BodyLimits>()
            .unwrap();
        assert!(limits.stands);
        let arm = &limits.joints[1];
        assert_eq!(
            (arm.folded, arm.stand),
            (
                Some(crate::servo::FC4B.folded_arm[0]),
                Some(crate::servo::FC4B.stand[3])
            )
        );
        assert!(arm.min <= arm.folded.unwrap() && arm.stand.unwrap() <= arm.max);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The real body's pose and limits, said on the host's clock, are said again on the scene's: only by a scene with no
    /// `lamp` word of its own, and never a scene's own word taken for the body's.
    #[test]
    fn the_real_bodys_pose_is_passed_on_in_the_scenes_time_unless_the_scene_says_the_body() {
        // How fast it plays, and how long a word is good then: a second of life, as the real body's (`pai-thought` waits only while its last one is).
        for (n, (scene, passed_on, speed, good_ms)) in [
            ("0 arrive\n0:02 end\n", true, None, None),
            ("0 arrive\n0:02 end\n", true, Some(1.0), Some(1_000)),
            ("0 arrive\n0:02 end\n", true, Some(10.0), Some(10_000)),
            ("0 lamp folds\n0:02 end\n", false, Some(10.0), Some(10_000)),
        ]
        .into_iter()
        .enumerate()
        {
            let dir = folder(&format!("real-body-{n}"));
            let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
            let bus = clock.bus(&dir.join("bus")).unwrap();
            let host = Bus::new(dir.join("bus")).unwrap();
            let (mut joints, (_, mut said_limits)) =
                (real_joints(&host), body_publishers(&host, None).unwrap());
            said_limits
                .publish_json(pai_ipc::monotonic_us(), &limits())
                .unwrap();
            let mut poses = bus
                .subscribe_typed(JointState::TOPIC, "test", JointState::TYPE)
                .unwrap();
            let mut heard_limits = bus
                .subscribe_typed(BodyLimits::TOPIC, "test", BodyLimits::TYPE)
                .unwrap();
            let options = Options {
                real_body: Some(host),
                ..Options::default()
            };
            let on_the_scene = |from: &mut Subscriber| {
                std::iter::from_fn(|| from.recv(Duration::ZERO).unwrap())
                    .filter(|message| message.header.clock.as_deref() == Some(BOOT_ID))
                    .collect::<Vec<_>>()
            };
            let mut heard = Vec::new();
            play_paced(
                &parse(scene).unwrap(),
                &clock,
                &bus,
                &options,
                speed,
                |at| {
                    // The body's stamp counts from its own start.
                    joints
                        .publish_json(1 + at.as_micros() as u64, &pose(true))
                        .unwrap();
                    heard.extend(on_the_scene(&mut poses));
                    true
                },
            )
            .unwrap();
            heard.extend(on_the_scene(&mut poses));
            let poses = heard;
            let stands = |message: &pai_bus::Message| {
                message.parse::<JointState>().unwrap().position == pose(true).position
            };
            assert!(poses.len() >= 8, "{} poses", poses.len());
            assert!(poses.iter().all(|pose| stands(pose) == passed_on));
            assert!(poses.iter().all(|pose| pose.header.at_us <= 3_000_000));
            assert!(poses.iter().all(|pose| pose.header.expires_ms == good_ms));
            assert_eq!(on_the_scene(&mut heard_limits).len(), 1);
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_line_calls_the_lamp_only_by_its_name_at_its_start() {
        assert!(calls_the_lamp("Hey Lamp, what's on today?"));
        assert!(calls_the_lamp("lamp: lights off"));
        assert!(!calls_the_lamp("I need a new lamp"));
        assert!(!calls_the_lamp("hey you"));
    }

    #[test]
    fn the_clock_moves_only_when_told_and_another_process_reads_it() {
        let dir = folder("clock");
        let clock = Clock::create(&dir.join("clock"), 1_000, 5_000).unwrap();
        let other = Clock::attach(&dir.join("clock")).unwrap();
        clock.advance(Duration::from_secs(60)).unwrap();
        assert_eq!(
            other.read().unwrap(),
            Reading {
                monotonic_us: 60_001_000,
                wall_ms: 65_000
            }
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// The rig's part 1 is done when one scenario file plays ten minutes of
    /// a desk in a few seconds: the repo's `desk-10min.scene`, read back by a
    /// second bus on the same clock at each step.
    #[test]
    fn an_hour_of_the_day_is_hh_mm_and_nothing_else() {
        assert_eq!(minute_of_day("10:00"), Some(600));
        assert_eq!(minute_of_day("00:00"), Some(0));
        assert_eq!(minute_of_day("23:59"), Some(1_439));
        for bad in [
            "24:00", "9:00", "10:60", "10-00", "", "10:0a", "+1:00", "10:00:00",
        ] {
            assert_eq!(minute_of_day(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_hour_that_has_not_come_today_was_last_yesterdays() {
        // 03:15 on 20 Dec in Vietnam: 10:00 last came on the 19th (03:00 UTC), 02:00 today.
        let vietnam = pai_local_time::LocalTime::Offset(420);
        let early = 1_797_711_300_000;
        assert_eq!(wall_at_last(early, 600, &vietnam), 1_797_649_200_000);
        assert_eq!(wall_at_last(early, 120, &vietnam), 1_797_706_800_000);
        assert_eq!(
            wall_at_last(early, 120, &vietnam),
            wall_at(early, 120, &vietnam)
        );
        for minute in [0, 90, 195, 196, 600, 1_439] {
            let at = wall_at_last(early, minute, &vietnam);
            assert!(at <= early && early - at < 86_400_000, "{minute}");
            assert_eq!(vietnam.minute_of_day(at), minute);
        }
        // The day after New York's 23-hour one (8 Mar 2026), at 00:30: 10:00 last came on that day.
        let new_york = pai_local_time::LocalTime::zone("America/New_York").unwrap();
        let after = 1_773_030_600_000;
        assert_eq!(new_york.minute_of_day(after), 30);
        assert_eq!(wall_at_last(after, 600, &new_york), 1_772_978_400_000);
    }

    #[test]
    fn a_scene_hour_is_today_at_that_minute_in_the_zone() {
        // 23:05:30 on 20 Dec in Vietnam (UTC+7): 10:00 that day is 03:00 UTC.
        let vietnam = pai_local_time::LocalTime::Offset(420);
        assert_eq!(wall_at(1_797_782_730_000, 600, &vietnam), 1_797_735_600_000);
        // New York on the day summer time starts (2 a.m., 8 Mar 2026), at 20:00 EDT: 01:30 is
        // before the change (EST, 06:30 UTC) and 10:00 after it (EDT, 14:00 UTC).
        let new_york = pai_local_time::LocalTime::zone("America/New_York").unwrap();
        let evening = 1_773_014_400_000;
        assert_eq!(wall_at(evening, 90, &new_york), 1_772_951_400_000);
        assert_eq!(wall_at(evening, 600, &new_york), 1_772_978_400_000);
        for minute in [0, 90, 600, 1_439] {
            let at = wall_at(evening, minute, &new_york);
            assert_eq!(new_york.minute_of_day(at), minute);
            assert_eq!(new_york.day(at), new_york.day(evening));
        }
    }

    #[test]
    fn a_clock_made_at_an_hour_moves_only_its_wall_time() {
        let dir = folder("clock-at");
        let vietnam = pai_local_time::LocalTime::Offset(420);
        let before = pai_ipc::monotonic_us();
        let clock = make_clock_at(&dir, Some((600, &vietnam))).unwrap();
        let reading = Clock::attach(&clock_path(&dir)).unwrap().read().unwrap();
        assert_eq!(reading, clock.read().unwrap());
        assert_eq!(vietnam.minute_of_day(reading.wall_ms), 600);
        assert_eq!(reading.wall_ms % 60_000, 0);
        assert!(reading.monotonic_us >= before && reading.monotonic_us <= pai_ipc::monotonic_us());
        let _ = fs::remove_dir_all(&dir);
    }

    /// A stop sound is on `stop/heard` with no word, or with the one the scene names, and says no line; a muted lamp
    /// hears none.
    #[test]
    fn a_stop_sound_is_heard_with_its_word_only_when_it_is_told() {
        let dir = folder("stop-sound");
        let events = parse(
            "0:01 stop sound\n0:02 stop sound pause\n0:03 stop sound stop\n0:04 mute\n0:06 stop sound\n0:07 end",
        )
        .unwrap();
        assert!(parse("0:01 stop").is_err());
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut sounds = bus
            .subscribe_typed(StopHeard::TOPIC, "scene_test", StopHeard::TYPE)
            .unwrap();
        let mut words: Vec<Option<String>> = Vec::new();
        let played = play(&events, &clock, &bus, |_| {
            while let Some(message) = sounds.recv(Duration::ZERO).unwrap() {
                message.parse::<StopHeard>().unwrap().check().unwrap();
                let heard = message.parse::<Value>().unwrap();
                words.push(heard["word"].as_str().map(str::to_owned));
            }
            true
        })
        .unwrap();
        assert_eq!(
            words,
            [None, Some("pause".to_owned()), Some("stop".to_owned())]
        );
        assert_eq!(played.lines, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    /// What it says of whoever sits there is a word that the contract takes: refused, `pai-world` never heard that somebody leaned in (Radio on #13392, 1 January).
    #[test]
    fn whoever_leans_in_is_told_as_the_eyes_would() {
        let dir = folder("leans");
        let events =
            parse("0 arrive\n0:01 sit\n0:02 leans in\n0:04 leans back\n0:06 end\n").unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let reader = Clock::attach(&dir.join("clock"))
            .unwrap()
            .bus(&dir.join("bus"))
            .unwrap();
        let mut said = reader
            .subscribe_typed(RoomActivity::TOPIC, "scene_test", RoomActivity::TYPE)
            .unwrap();
        let mut states = Vec::new();
        play(&events, &clock, &bus, |_| {
            while let Some(message) = said.recv(Duration::ZERO).unwrap() {
                let one = message.parse::<RoomActivity>().unwrap();
                one.check().unwrap();
                if states.last() != Some(&one.state) {
                    states.push(one.state);
                }
            }
            true
        })
        .unwrap();
        states.retain(|state| *state != Activity::Away);
        let (sits, leans) = (Activity::AtDesk, Activity::LeaningIn);
        assert_eq!(states, [sits, leans, sits]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ten_minutes_of_a_desk_play_in_a_few_seconds() {
        let dir = folder("desk");
        let events = parse(include_str!("../scenes/desk-10min.scene")).unwrap();
        let clock = Clock::create(&dir.join("clock"), 1_000_000, 1_766_000_000_000).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let reader = Clock::attach(&dir.join("clock"))
            .unwrap()
            .bus(&dir.join("bus"))
            .unwrap();
        let mut heard = reader
            .subscribe_typed(Speech::TOPICS[0], "scene_test", Speech::TYPE)
            .unwrap();
        let mut names = reader
            .subscribe_typed(NameHeard::TOPIC, "scene_test", NameHeard::TYPE)
            .unwrap();
        let mut stood = reader
            .subscribe_typed(StoodUp::TOPIC, "scene_test", StoodUp::TYPE)
            .unwrap();
        let someone = |reader: &Bus| -> Option<bool> {
            let message = reader.latest(RoomPresence::TOPIC).ok()??;
            Some(message.parse::<RoomPresence>().ok()?.someone)
        };
        let state = |reader: &Bus| -> Option<Activity> {
            let message = reader.latest(RoomActivity::TOPIC).ok()??;
            Some(message.parse::<RoomActivity>().ok()?.state)
        };
        let mut seen: Vec<(u64, Option<bool>, Option<Activity>)> = Vec::new();
        // The events, read as they come, as a live reader takes them: an
        // event's short life is over long before the scene's end.
        let (mut lines, mut called, mut ups) = (Vec::new(), 0, Vec::new());
        let began = Instant::now();
        let played = play(&events, &clock, &bus, |at| {
            while let Some(message) = heard.recv(Duration::ZERO).unwrap() {
                lines.push(message.parse::<Speech>().unwrap().text);
            }
            while names.recv(Duration::ZERO).unwrap().is_some() {
                called += 1;
            }
            while let Some(message) = stood.recv(Duration::ZERO).unwrap() {
                ups.push((at.as_secs(), message.parse::<StoodUp>().unwrap().sitting_s));
            }
            // The checkpoints, in the scene's own seconds.
            if [0, 20, 300, 535, 600].contains(&(at.as_millis() as u64 / 1000))
                && at.subsec_millis() == 0
            {
                seen.push((at.as_secs(), someone(&reader), state(&reader)));
            }
            true
        })
        .unwrap();
        let took = began.elapsed();
        eprintln!("ten minutes of desk played in {took:?}: {played:?}");
        assert_eq!(played.length, Duration::from_secs(600));
        assert!(
            took < Duration::from_secs(10),
            "ten minutes of desk took {took:?}"
        );
        // Nobody until they arrive at 0:10, then at the desk until they go
        // at 9:02; nobody once the eyes' 20 s have passed after that.
        assert_eq!(
            seen,
            vec![
                (0, Some(false), Some(Activity::Away)),
                (20, Some(true), Some(Activity::AtDesk)),
                (300, Some(true), Some(Activity::AtDesk)),
                (535, Some(true), Some(Activity::AtDesk)),
                (600, Some(false), Some(Activity::Away)),
            ],
            "{played:?}"
        );
        // Every line heard whole, in order; only the call by name sets off the name.
        assert_eq!(
            lines,
            vec![
                "Hey Lamp, what's on today?".to_owned(),
                "Thanks.".to_owned()
            ]
        );
        assert_eq!(called, 1);
        // Stood up once, at 9:00, after a sitting from 0:15.
        assert_eq!(ups, vec![(540, 525)]);
        // A process on real time takes a scene's value as expired: another
        // boot's on Linux, and here a wall time long past.
        let real = Bus::new(dir.join("bus")).unwrap();
        let latest = real.latest(RoomPresence::TOPIC).unwrap().expect("kept");
        assert_eq!(latest.header.clock.as_deref(), Some(BOOT_ID));
        assert!(
            latest.expired,
            "a reader on real time took a scene's stamp as fresh"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
