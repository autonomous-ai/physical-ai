//! Each action routed to the part of the lamp that already does it
//! (docs/control.md, "Routing"), held to that part's own limits:
//!
//! - `gesture` and `move` → `pai-act` (`act/ask`, `from: computer`) with the
//!   source `control:<client>`, a `move` as the drawing it is. It gives them
//!   their turn: a computer's new motion interrupts the one playing (another
//!   computer's, a skill's, the lamp's own), but not what a person asked for
//!   or the lamp's conversation (`busy`). The body plays them with its own
//!   move check, reach, speed and anti-tip limits. How each went comes later
//!   as a `done`.
//! - `light` → `pai-act` too, lapsing at its `for_ms` unless asked again, the
//!   ring's own night caps on top. `stop` gives the light back at once.
//! - `say` → the voice's say socket as written words (`text`), through its
//!   quiet, privacy, pause and busy gates. Its outcome comes later as a
//!   `done` event: spoken, dropped, expired or refused, with why. The
//!   client's `stop` cancels each of its own says on the connection that
//!   asked it ([`SAY_CANCEL`]): waiting, the voice lets it go; playing, the
//!   voice cuts that turn alone. Its `done` is then dropped, "stopped by its
//!   asker". Another client's say, the person's turn and the voice's own
//!   words are never reached. A `sound` is cancelled by `stop` as a say is.
//! - `turn.start` → the voice's say socket as a turn (`turn: "start"`,
//!   with its prompt as `text`), opened as a tap on the head opens one. Its
//!   outcome comes later as a `done`; the turn's id, from the voice's
//!   `begun`, is kept for the computer, so its `turn.end` names its own
//!   turn and no other. It is kept past the outcome, as the turn's
//!   conversation may go on, until a newer turn's `begun` replaces it or a
//!   `turn.end` used it; a start refused before its `begun` leaves it. A
//!   start while one is kept names it as `after`, so the voice continues
//!   that computer's own conversation rather than refusing it.
//!   A start still waiting for its `begun` when the computer is gone (its
//!   last connection, a revoke) has its connection shut, and the voice
//!   drops it: no cue and no window for a computer gone.
//!   `turn.end` → `turn: "end"` with that id, answered once the voice says.
//! - `listen.set` → the voice's say socket as `listen`: `false` holds one
//!   connection for the computer, which holds the voice's mute while it is
//!   open; `true` lifts it on that connection and closes it. The door
//!   closes it too when the computer is gone (its last connection, a
//!   revoke), so a computer gone never leaves the lamp deaf. A hand on the
//!   head lifts it in the voice, told to the computer as a `done`.
//!   A `stop` ends neither a computer's turn (`turn.end` does) nor its
//!   mute (`listen.set true` does).
//! - `express` → the `feelings` skill's own move for it, sent whole as
//!   `move` is, and its light as `light` is
//!   (`crate::feelings`). With no light to show (off, not known, or at its
//!   dimmest with no warmth to add) the move goes alone, and the answer says
//!   why.
//!
//! The priority is this part's, never the caller's: a client cannot claim
//! more than `skill`. With the parts' own caller check (#3720, Ten's caps)
//! the body and the ring hold `pai-control` to `skill` as well.
//!
//! - `look` at `ahead` or `{yaw, pitch}` → the body's lease socket, under
//!   the lease the door holds for the computer (`crate::body_lease`); its
//!   end comes later as a `done` event, with the angles the head reached.
//!
//! `look` at `face` goes the same way as `{"look":"face"}`: the body turns
//! once toward the face the eyes last showed, by the gaze's measure, and
//! answers `refused` (a `done` `dropped`) with "no face in view" when there
//! is none. `look` at `name` is not in this release (the lamp has no sound
//! direction), and refused as that. `joints`' `yaw` and `pitch` go as the holder's look, the same
//! degrees from home; its `roll`, `shoulder` and `elbow` as the holder's
//! pose, on the same socket. Not routed yet, each refused with what it waits for: `play`
//! and `sound` (a client's package,
//! with the Store's packaging). State and events from the
//! bus come in their own piece.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc::channel};
use std::time::Duration;

use pai_msgs::{
    ActFrom, ActRequest, ActionKind, Drawn, DrawnMove, DrawnPath, Light, LightPattern, PatternKind,
    Went,
};
use serde_json::{Value, json};

use crate::acts::{self, Acts, Lane};
use crate::feelings;
use crate::protocol::{
    Angles, Error, ErrorCode, LookAt, LookTarget, Op, Pattern, StateKind, VolumeStep,
};
use crate::session::{Parts, Reply};

/// How long a `say` may wait to begin before the voice lets it go.
pub const SAY_EXPIRES_MS: u64 = 30_000;
/// How long the say socket's answer may take, its turn included.
pub const SAY_ANSWER_WITHIN: Duration = Duration::from_secs(90);
/// The line that cancels a say on the connection that asked it: the
/// voice's `pai_voice::say::CANCEL_LINE`.
pub const SAY_CANCEL: &str = r#"{"cancel":true}"#;
/// Why a say its client stopped is dropped: the voice's own words for it.
pub const STOPPED_BY_ASKER: &str = "stopped by its asker";
/// The longest the door's lock waits to write a cancel to the voice.
const SAY_CANCEL_WITHIN: Duration = Duration::from_millis(100);

/// The says each client still waits on, by client and then by the say's
/// own number: the connection to the voice once it is open. A say no
/// longer listed was stopped.
type Says = Arc<std::sync::Mutex<HashMap<String, HashMap<u64, Option<UnixStream>>>>>;

/// How long the voice's first answer to a `turn.end` or a `listen` may
/// take: it waits at most 10 s on an end (`say::TURN_END_EXPIRY_MS`) and
/// 5 s to take a mute (`control_mute::TAKE_WITHIN`).
pub const VOICE_ANSWER_WITHIN: Duration = Duration::from_secs(15);
/// What a voice says of a line it doesn't know: a field it doesn't take,
/// so a voice from before turns and a computer's mute.
pub const NOT_ITS_PROTOCOL: &str = "not a say request";
/// A `turn.start` or `turn.end` an older voice refused.
pub const NO_TURNS: &str = "the voice here doesn't take turns from a computer";
/// A `listen.set` an older voice refused.
pub const NO_MUTE: &str = "the voice here doesn't take a computer's mute";
/// A `turn.end` with no turn of this computer's to end, the voice's words.
pub const NOT_THIS_TURN: &str = "not this computer's turn";
/// A `listen.set` asked while this computer's last is still with the voice.
pub const MUTE_BEING_TAKEN: &str = "this computer's mute is still being taken by the voice";

/// Where the events of actions that end later go: the client, and the
/// event (`done`).
pub type Events = Arc<dyn Fn(&str, Value) + Send + Sync>;
/// Where a client's binary frames go (`crate::camera`'s fast stream and
/// `crate::microphone`'s blocks): whether every connection of the client
/// had room for it.
/// A binary frame for a client: its kind, the turn of the stream that made
/// it (a camera stream's, #5881, or a microphone stream's), and the bytes. A
/// queued frame goes only while that very stream runs (Second's P1 on #5839).
pub type Binary = Arc<dyn Fn(&str, Media, Option<u64>, &[u8]) -> bool + Send + Sync>;

/// What a binary frame carries: a camera picture or a microphone block.
/// Each goes only to a connection whose computer holds its grant, and a
/// queued one only while that computer's stream of it still runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    Camera,
    Microphone,
    /// Not a frame to a computer: the one kind that goes the other way. It
    /// names the speaker's stream, so a re-pairing without its grant ends it
    /// as it ends the camera's and the microphone's.
    Speaker,
}

impl Media {
    /// The grant its frames need.
    pub fn grant(self) -> crate::protocol::Grant {
        match self {
            Self::Camera => crate::protocol::Grant::Camera,
            Self::Microphone => crate::protocol::Grant::Microphone,
            Self::Speaker => crate::protocol::Grant::Speaker,
        }
    }
}

/// How long the pairing cue's light request holds: the pulse's one way
/// around ([`LightPattern::PULSE_DEFAULT_MS`]) and a half second more, then
/// the ring shows the person's light as before.
pub const PAIR_CUE_HOLD_MS: u32 = LightPattern::PULSE_DEFAULT_MS + 500;

/// The most characters of a run's first finished say kept for its end
/// (`said_first`, #8180): what a make's try is told it said.
pub const SAID_FIRST_CHARS: usize = 120;

/// A client's finished says, until taken (#8158, #8180).
#[derive(Debug, Default)]
struct Said {
    count: u32,
    first: Option<String>,
}

/// `text` on one line, at most [`SAID_FIRST_CHARS`] characters.
pub fn said_first(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(SAID_FIRST_CHARS) {
        Some((at, _)) => line[..at].to_owned(),
        None => line,
    }
}

/// The field a `done` for one connection carries inside the door, taken
/// off by the server before it is sent (`Shared::send_to`).
pub const CONNECTION: &str = "_connection";

/// The name a computer's `move` is asked by.
pub const MOVE_NAME: &str = "control";

/// `look` at `name`: out of this release, the lamp having no direction of a
/// voice.
pub const NOT_IN_THIS_RELEASE: &str =
    "not in this release: look at who said the lamp's name (the lamp has no sound direction)";

/// The lamp's parts, as `pai-control` reaches them.
pub struct Lamp {
    pub say: Option<PathBuf>,
    pub events: Events,
    /// Where a `look` goes: the body's lease socket, through the door's
    /// hold of it (`--lease-socket`).
    looks: Option<crate::body_lease::Looks>,
    /// Where a motion and a light go: `pai-act`; none without the bus.
    asks: Option<Asks>,
    /// Each client's light still asked for, by its act's id and when it
    /// ends: asked again under that id, and given back at its `stop`.
    lights: HashMap<String, (String, u64)>,
    /// What the bus says, for `get` (docs/control.md, "Events").
    watch: Option<Arc<std::sync::Mutex<crate::watch::Watch>>>,
    /// The boot's monotonic clock (`CLOCK_MONOTONIC`), the one a claim's
    /// `until_us` is read against: not the door's own, which starts with
    /// pai-control (the Reviewer-lead's P2 on #3805).
    clock: fn() -> u64,
    /// Whether the body follows the hand in view while the lease holds,
    /// told to it on the lease socket (`crate::body_lease`); none without
    /// one.
    follow: Option<crate::body_lease::Follower>,
    /// pai-actions' `actions/call` on the bus ([`actions_calls`]), where the
    /// speaker's volume is the person's own: the same as the voice and the
    /// app set.
    actions: Option<pai_bus::service::Calls>,
    /// The camera, read from `camera/image` (`--camera-image-folder`); none
    /// without it.
    camera: Option<crate::camera::Camera>,
    /// The lamp's NPU service, for `pose` (`crate::npu`);
    /// none, and `pose` is told it is off.
    npu: Option<crate::npu::Npu>,
    /// The robot's tools, for `tool.call` (`crate::tools`).
    tools: Option<crate::tools::Tools>,
    /// Where the computers' own clips are kept (`crate::sounds`), which the
    /// voice plays from; none, and `sound` is the hum only.
    clips: Option<PathBuf>,
    /// Each computer's turns and mute on the voice, shared with the threads
    /// that wait on the say socket.
    voice: Arc<Mutex<Voice>>,
    /// Each client's says still waiting on the voice, for its `stop`.
    says: Says,
    /// Each client's `say`s the voice said whole, until taken
    /// ([`Parts::said_take`], #8158): a skill run's sign it said something;
    /// and the first one's words ([`Parts::said_take_first`], #8180).
    said: Arc<Mutex<HashMap<String, Said>>>,
    /// The number the next say is kept under.
    next_say: u64,
    /// The microphone, the ears' blocks on the bus; none without the bus.
    microphone: Option<crate::microphone::Microphone>,
    /// The speaker, through the voice and the bus; none without both.
    speaker: Option<Arc<crate::speaker::Speaker>>,
    /// The connection the request in hand came on (`Parts::asking`), for a
    /// motion's `done`.
    asking: Option<u64>,
    /// The installed app the request in hand came from, its id and title
    /// (`Parts::asking_app`), for an exact `say`'s `app`.
    asking_app: Option<(String, String)>,
    /// `agent.task`'s way to pai-tasks, and the tasks it started
    /// ([`Lamp::telling_tasks`]).
    agent_tasks: Option<crate::agent_tasks::AgentTasks>,
}

/// What each computer has going on the voice.
#[derive(Default)]
struct Voice {
    /// Each computer's turn starts not yet answered.
    turns: HashMap<String, Vec<Turn>>,
    /// Each computer's latest begun turn: the voice's id for it and the
    /// request that started it. Kept past its outcome, since the voice
    /// holds the conversation a turn grew until quiet and may still end it
    /// by this id; replaced only by a newer turn's `begun`, forgotten once
    /// a `turn.end` used it. A stale id is harmless: the voice refuses it.
    begun: HashMap<String, Begun>,
    mutes: HashMap<String, Mute>,
    /// Numbers each turn and mute, so a thread that ends one never ends a
    /// newer one in its place.
    last: u64,
}

impl Voice {
    fn next(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    /// `client`'s turn start numbered `seq`, while not yet answered.
    fn turn(&mut self, client: &str, seq: u64) -> Option<&mut Turn> {
        self.turns
            .get_mut(client)?
            .iter_mut()
            .find(|turn| turn.seq == seq)
    }

    /// Forgets `client`'s mute numbered `seq`: whether it was still held.
    fn forget_mute(&mut self, client: &str, seq: u64) -> bool {
        let ours = self.mutes.get(client).is_some_and(|mute| mute.seq == seq);
        if ours {
            self.mutes.remove(client);
        }
        ours
    }
}

/// A computer's turn start not yet answered.
struct Turn {
    seq: u64,
    /// Its say socket connection while the voice has not begun it: shut
    /// when the computer goes (`gone`), which drops it at the
    /// voice, so a computer gone or revoked gets no cue and no window.
    /// Let go once it began: a begun turn is ended by its `turn.end` or
    /// the person, as before.
    waiting: Option<UnixStream>,
}

/// A computer's begun turn: the voice's id for it, and the request that
/// started it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Begun {
    id: u64,
    re: u64,
}

/// A computer's mute: the say socket's connection holding it, once the
/// voice has taken it.
struct Mute {
    seq: u64,
    held: Option<UnixStream>,
}

impl Lamp {
    pub fn new(say: Option<PathBuf>, events: Events) -> Self {
        Self {
            say,
            events,
            asks: None,
            lights: HashMap::new(),
            looks: None,
            watch: None,
            clock: pai_ipc::monotonic_us,
            follow: None,
            camera: None,
            npu: None,
            tools: None,
            clips: None,
            voice: Arc::default(),
            actions: None,
            says: Says::default(),
            said: Arc::default(),
            next_say: 0,
            microphone: None,
            speaker: None,
            asking: None,
            asking_app: None,
            agent_tasks: None,
        }
    }

    /// `agent.task`'s reads of pai-tasks (`status`, `targets`) on the bus
    /// at `bus` instead of `request.sock` (#10152), after
    /// [`Self::telling_tasks`]; without it, nothing.
    pub fn tasks_read_on_bus(mut self, bus: &pai_bus::Bus) -> Self {
        self.agent_tasks = self.agent_tasks.take().map(|tasks| tasks.on_bus(bus));
        self
    }

    /// `agent.task` through pai-tasks' sockets in `dir`, and each task's
    /// steps (`tasks/step`) and end (`tasks/status`) told as `task.progress`
    /// and `task.done` to the computer that started it, by a thread of its
    /// own for each of `subscribers`.
    pub fn telling_tasks(
        mut self,
        dir: PathBuf,
        subscribers: Vec<(&'static str, pai_bus::Subscriber)>,
    ) -> Self {
        let tasks = crate::agent_tasks::AgentTasks::new(dir);
        let events = self.events.clone();
        for (topic, mut subscriber) in subscribers {
            let (kept, events) = (tasks.clone(), events.clone());
            std::thread::spawn(move || {
                loop {
                    match subscriber.recv(std::time::Duration::from_secs(1)) {
                        Ok(Some(message)) => {
                            let Ok(payload) = message.json() else {
                                continue;
                            };
                            let at = crate::server::rfc3339_utc(std::time::SystemTime::now());
                            for (client, event) in kept.told(topic, &payload, &at) {
                                events(&client, event);
                            }
                        }
                        Ok(None) => {}
                        Err(_) => std::thread::sleep(std::time::Duration::from_millis(200)),
                    }
                }
            });
        }
        self.agent_tasks = Some(tasks);
        self
    }

    /// Motions and lights through `acts`.
    pub fn acting(mut self, acts: &Acts) -> Self {
        self.asks = Some(Asks {
            motions: Lane::new(acts),
            lights: Lane::new(acts),
        });
        self
    }

    /// `client`'s request `re`, a motion named `name`, asked of `pai-act`:
    /// its `done` says how it went, also when it got no turn.
    fn motion(
        &self,
        client: &str,
        re: u64,
        name: &str,
        drawn: Option<DrawnMove>,
    ) -> Result<Value, Error> {
        let asks = self.asks.as_ref().ok_or_else(|| not_here("the body"))?;
        let args = BTreeMap::from([(ActRequest::SOURCE.to_owned(), json!(source(client)))]);
        let ask = ActRequest {
            drawn: drawn.map(Drawn::Move),
            ..acts::request(
                &acts::new_id(),
                ActFrom::Computer,
                ActionKind::Body,
                name,
                args,
            )
        };
        ask.check()
            .map_err(|invalid| Error::new(ErrorCode::Refused, invalid.0))?;
        let (events, client, connection) = (self.events.clone(), client.to_owned(), self.asking);
        let taken = asks.motions.ask(move |acts| {
            let tell = move |how: &str, why: Option<&str>| {
                events(&client, motion_done(connection, re, how, why));
            };
            // Before the ask, so that a quick end is never missed.
            let mut ends = match acts.ends() {
                Ok(ends) => ends,
                Err(error) => {
                    eprintln!("pai-control: robot/outcome not read: {error}");
                    return tell("dropped", Some("away"));
                }
            };
            match acts.ask(&ask) {
                Ok(reply) if reply.turn != "refused" => {
                    std::thread::spawn(move || match ends.wait(&ask.id) {
                        Ok(end) => match end.outcome {
                            Went::Did => tell("finished", None),
                            Went::Dropped => tell("dropped", end.why.as_deref()),
                            Went::Cut | Went::Failed => tell("cut_short", end.why.as_deref()),
                        },
                        Err(why) => tell("cut_short", Some(why)),
                    });
                }
                Ok(reply) => tell("dropped", reply.why.as_deref()),
                Err(why) => tell("dropped", Some(&why)),
            }
        });
        if taken {
            Ok(json!({"to": "body"}))
        } else {
            Err(full("the body"))
        }
    }

    /// The computers' own clips, kept under `folder` (the door's
    /// `with_sound_folder`).
    pub fn with_clips(mut self, folder: PathBuf) -> Self {
        self.clips = Some(folder);
        self
    }

    /// The camera's fast stream, its frames sent through `sink` once the
    /// server has set it.
    pub fn fast_frames(mut self, sink: crate::camera::Sink) -> Self {
        self.camera = self.camera.map(|camera| camera.fast(sink));
        self
    }

    /// A camera that opens when asked (`--camera-opens-on-demand`).
    pub fn camera_on_demand(mut self, yes: bool) -> Self {
        self.camera = self.camera.map(|camera| camera.on_demand(yes));
        self
    }

    /// `camera.snapshot` and `camera.stream` from `camera/image` (`topic`),
    /// never while `watch` says the lamp is private: after [`Self::watching`],
    /// whose watch it reads. Without a watch nothing tells the door the lamp
    /// is private, so the camera is refused.
    pub fn seeing(mut self, topic: crate::camera_topic::Topic, mark: crate::camera::Mark) -> Self {
        let watch = self.watch.clone();
        let private: crate::camera::Private = Arc::new(move || {
            watch
                .as_ref()
                .is_none_or(|watch| watch.lock().map_or(true, |watch| watch.slide_shut()))
        });
        let watch = self.watch.clone();
        let muted: crate::camera::Muted = Arc::new(move || {
            watch
                .as_ref()
                .is_none_or(|watch| watch.lock().map_or(true, |watch| watch.voice_muted()))
        });
        self.camera = Some(
            crate::camera::Camera::new(topic, private)
                .muting(muted)
                .marking(mark),
        );
        self
    }

    /// `tool.call` through the robot's own programs on the bus.
    pub fn with_tools(mut self, tools: crate::tools::Tools) -> Self {
        self.tools = Some(tools);
        self
    }

    /// `pose` through pai-npu's `npu/app` on the bus.
    pub fn posing(mut self, npu: crate::npu::Npu) -> Self {
        self.npu = Some(npu);
        self
    }

    /// `pose`: never while `watch` says the lamp is private, asked and
    /// again when the answer comes; without a watch the lamp is taken as
    /// private. Sent on off the door's lock.
    fn pose(&self, client: &str, jpeg: &str) -> Result<Reply, Error> {
        let npu = self
            .npu
            .clone()
            .ok_or_else(|| Error::new(ErrorCode::Off, crate::npu::OFF))?;
        let watch = self.watch.clone();
        let private = move || {
            watch
                .as_ref()
                .is_none_or(|watch| watch.lock().map_or(true, |watch| watch.private()))
        };
        if private() {
            return Err(Error::new(ErrorCode::Private, "the lamp is private"));
        }
        let (client, jpeg) = (client.to_owned(), jpeg.to_owned());
        Ok(Reply::Later(Box::new(move || {
            let answer = npu.pose(&client, &jpeg)?;
            if private() {
                return Err(Error::new(ErrorCode::Private, "the lamp is private"));
            }
            Ok(answer)
        })))
    }

    /// The `volume` op through pai-actions' `actions/call`, asked with
    /// `calls` ([`actions_calls`]; a test's own names the server).
    pub fn volume_through(mut self, calls: pai_bus::service::Calls) -> Self {
        self.actions = Some(calls);
        self
    }

    /// One `volume` op: pai-actions' app calls (`volume_to`, `volume_step`,
    /// `volume_muted`), which answer in numbers and change the volume as the
    /// voice and the app do, ceiling and floor included. The answer is the
    /// level it left, `{level, muted}`; `volume.changed` follows from
    /// `speaker/volume`. A few tens of milliseconds on a lamp (one `amixer`
    /// write and its readback), bounded by [`ACTIONS_WAIT`].
    fn volume(
        &self,
        to: Option<u8>,
        step: Option<VolumeStep>,
        mute: Option<bool>,
    ) -> Result<Value, Error> {
        let Some(calls) = self.actions.as_ref() else {
            return Err(not_here("the speaker's volume"));
        };
        let (name, args) = match (to, step, mute) {
            (Some(to), _, _) => ("volume_to", json!({"volume": to})),
            (_, Some(VolumeStep::Up), _) => ("volume_step", json!({"step": "up"})),
            (_, Some(VolumeStep::Down), _) => ("volume_step", json!({"step": "down"})),
            (_, _, Some(muted)) => ("volume_muted", json!({"muted": muted})),
            _ => return Err(Error::new(ErrorCode::BadRequest, "one of to, step or mute")),
        };
        let answer = actions_call(calls, name, args).map_err(|why| {
            Error::new(ErrorCode::Refused, format!("the speaker's volume: {why}"))
        })?;
        volume_of(&answer).ok_or_else(|| {
            Error::new(
                ErrorCode::Refused,
                "the speaker's volume: an answer it can't read",
            )
        })
    }

    /// `microphone.stream` from the ears' blocks that `listen` opens, its
    /// blocks sent through `sink`, only when `switched` on (the owner's
    /// `--microphone on`), and never while `watch` says the lamp is private,
    /// more than one person is in view, or the room is unseen (no fresh
    /// face count): after [`Self::watching`], as [`Self::seeing`]. Without a
    /// watch the lamp is taken as private and the room as unseen.
    pub fn hearing(
        mut self,
        listen: crate::microphone::Listen,
        mark: crate::camera::Mark,
        sink: crate::camera::Sink,
        switched: bool,
    ) -> Self {
        let read = |says: fn(&crate::watch::Watch) -> bool| -> crate::camera::Private {
            let watch = self.watch.clone();
            Arc::new(move || {
                watch
                    .as_ref()
                    .is_none_or(|watch| watch.lock().map_or(true, |watch| says(&watch)))
            })
        };
        let private = read(|watch| watch.slide_shut());
        // Without a watch the lamp is private already.
        let muted = read(|watch| watch.voice_muted());
        let watch = self.watch.clone();
        let room: crate::microphone::Room = Arc::new(move || {
            watch
                .as_ref()
                .and_then(|watch| watch.lock().ok().and_then(|watch| watch.room()))
        });
        self.microphone = Some(
            crate::microphone::Microphone::new(listen, private, sink)
                .switched(switched)
                .room(room)
                .muting(muted)
                .marking(mark),
        );
        self
    }

    /// `speaker.stream` through `speaker`, built by the caller with this
    /// lamp's watch ([`crate::speaker::gates`]); given too to the server,
    /// which hands it each binary frame.
    pub fn speaking(mut self, speaker: Arc<crate::speaker::Speaker>) -> Self {
        self.speaker = Some(speaker);
        self
    }

    /// Another clock for claims, for tests.
    pub fn with_clock(mut self, clock: fn() -> u64) -> Self {
        self.clock = clock;
        self
    }

    /// `look` at `hand` follows it, through the body's lease socket.
    pub fn following(mut self, follow: crate::body_lease::Follower) -> Self {
        self.follow = Some(follow);
        self
    }

    /// Sends a `look` to the body's lease socket through the door's hold.
    pub fn looking(mut self, looks: crate::body_lease::Looks) -> Self {
        self.looks = Some(looks);
        self
    }

    /// Answers `get` from what `watch` keeps of the bus.
    pub fn watching(mut self, watch: Arc<std::sync::Mutex<crate::watch::Watch>>) -> Self {
        self.watch = Some(watch);
        self
    }

    /// A computer's own colour or pixels (`rgb`, `pixels`), at `brightness`
    /// (0 to 100 of the ring's own ceiling): drawn as given at rest, under
    /// the same claim and priority as a named light, with the nearest named
    /// colour and level beside them for a ring that draws no pixels.
    fn own_light(
        &mut self,
        client: &str,
        given: Vec<[u8; 3]>,
        brightness: u8,
        fade_ms: Option<u32>,
        for_ms: u32,
    ) -> Result<Reply, Error> {
        let share = f32::from(brightness.min(100)) / 100.0;
        let pixels: Vec<[u8; 3]> = given
            .iter()
            .map(|pixel| pixel.map(|channel| (f32::from(channel) * share).round() as u8))
            .collect();
        let shown = Shown {
            light: nearest_light(&pixels),
            pattern: None,
            fade_ms,
            pixels: Some(pixels),
            for_ms,
        };
        let answer = json!({"to": "ring", "pixels": given.len()});
        self.ring(client, shown, answer)
    }

    fn light(
        &mut self,
        client: &str,
        colour: &str,
        level: u8,
        pattern: Option<Pattern>,
        fade_ms: Option<u32>,
        for_ms: u32,
    ) -> Result<Reply, Error> {
        let pattern = pattern.map(|pattern| {
            let kind = match pattern {
                Pattern::Breathe => PatternKind::Breathe,
                Pattern::Candle => PatternKind::Candle,
                Pattern::Pulse => PatternKind::Pulse,
            };
            LightPattern {
                kind,
                period_ms: LightPattern::default_ms(kind),
                low: 1,
            }
        });
        if let Some(pattern) = &pattern {
            pattern
                .check(level)
                .map_err(|invalid| Error::new(ErrorCode::Refused, invalid.0))?;
        }
        let light = Light {
            on: true,
            colour: colour.to_owned(),
            level,
        };
        let shown = Shown {
            light,
            pattern,
            fade_ms,
            pixels: None,
            for_ms,
        };
        self.ring(client, shown, json!({"to": "ring"}))
    }

    /// A feeling's move and its light, each asked as any other is.
    fn express(
        &mut self,
        client: &str,
        re: u64,
        feeling: &str,
        strength: f32,
    ) -> Result<Value, Error> {
        let feeling =
            feelings::named(feeling).map_err(|why| Error::new(ErrorCode::BadRequest, why))?;
        let mut answer = json!({"to": "body"});
        match feeling
            .scaled(strength)
            .map_err(|why| Error::new(ErrorCode::Refused, why))?
        {
            Some(scaled) => {
                answer["move"] = json!(scaled.name);
                let drawn = DrawnMove {
                    step_ms: scaled.step_ms,
                    frames: scaled.frames,
                    hand_over_at_ms: scaled.hand_over_at_ms,
                    path: DrawnPath::Smooth,
                };
                self.motion(client, re, &scaled.name, Some(drawn))?;
            }
            None => answer["move"] = Value::Null,
        }
        let now = self.state(StateKind::Light);
        match feeling.light(&now) {
            Ok((light, pattern)) => {
                let shown = Shown {
                    light,
                    pattern,
                    fade_ms: None,
                    pixels: None,
                    for_ms: feeling.lasting_ms,
                };
                answer["light"] = match self.light_asked(client, shown, |_| {}) {
                    Ok(()) => json!(true),
                    Err(error) => json!(error.why),
                };
            }
            Err(why) => answer["light"] = json!(why),
        }
        Ok(answer)
    }

    fn look(&self, client: &str, re: u64, at: &LookAt) -> Result<Value, Error> {
        // A look at `hand` starts the body following it (said on each hold);
        // any other look ends that once it is taken, never a refused one
        // (Nine's P3 on #4375: the SDKs end a following only on a taken look).
        let look = match at {
            LookAt::Target(LookTarget::Hand) => {
                let Some(follow) = &self.follow else {
                    return Err(waits_for("the body's lease socket"));
                };
                *follow.lock().expect("follower") = Some(client.to_owned());
                return Ok(json!({"to": "body", "follow": "hand"}));
            }
            LookAt::Angles(Angles { yaw, pitch }) => json!({"yaw": yaw, "pitch": pitch}),
            LookAt::Target(LookTarget::Ahead) => json!("ahead"),
            // One turn toward the face the eyes last showed, said by the body.
            LookAt::Target(LookTarget::Face) => json!("face"),
            // Out of this release, said as that (the local leader, 29 Oct).
            LookAt::Target(LookTarget::Name) => {
                return Err(Error::new(ErrorCode::Refused, NOT_IN_THIS_RELEASE));
            }
        };
        let Some(looks) = &self.looks else {
            return Err(Error::new(
                ErrorCode::Refused,
                "the body's lease socket is not on here",
            ));
        };
        looks
            .send(crate::body_lease::Look {
                client: client.to_owned(),
                re,
                line: json!({ "look": look }).to_string(),
                join: None,
            })
            .map_err(|_| not_here("the body's lease"))?;
        if let Some(follow) = &self.follow {
            *follow.lock().expect("follower") = None;
        }
        Ok(json!({"to": "body"}))
    }

    /// `joints`: the head's `yaw` and `pitch`, in degrees from home, go as
    /// the holder's look on the body's lease socket, said `"from":"home"`:
    /// the body takes its pose's offset off, so a standing lamp's stand pose
    /// doesn't move the frame (its `done` says where the head got to, from
    /// home too). The head's `roll` and the arm's `shoulder` and `elbow` go
    /// as the holder's pose on the same socket (`{"pose":…}`, pai-body's
    /// `Posing`), in degrees as `get` `body` counts them: the roll from its
    /// found home, the arm from the folded arm; the body takes a pose only
    /// while it stands, inside the arm's window, and says `refused` with why
    /// otherwise. A `joints` naming both sends both lines, and its one `done`
    /// comes when both are answered ([`crate::body_lease::Join`]).
    ///
    /// When `yaw` or `pitch` is named, the other one not named stays where
    /// it is now, as `get` `body` says it; with no position heard in the last
    /// 15 s (the body stopped or restarted) it is refused, never sent from an
    /// old one. An arm joint not named stays where the pose has it.
    fn joints(
        &self,
        client: &str,
        re: u64,
        targets: &crate::protocol::Joints,
    ) -> Result<Value, Error> {
        let head = targets.yaw.is_some() || targets.pitch.is_some();
        let arm = targets.roll.is_some() || targets.shoulder.is_some() || targets.elbow.is_some();
        let mut lines = Vec::new();
        if head {
            let now = |joint: &str| {
                self.watch
                    .as_ref()
                    .and_then(|watch| watch.lock().ok().map(|watch| watch.state(StateKind::Body)))
                    .and_then(|body| body["joints"][joint]["deg"].as_f64())
                    .map(|deg| deg as f32)
            };
            let (Some(yaw), Some(pitch)) = (
                targets.yaw.or_else(|| now("yaw")),
                targets.pitch.or_else(|| now("pitch")),
            ) else {
                return Err(Error::new(
                    ErrorCode::Refused,
                    "name both yaw and pitch while the body has not said where it is in the last 15 s (get body)",
                ));
            };
            lines.push(json!({"look": {"yaw": yaw, "pitch": pitch, "from": "home"}}).to_string());
        }
        if arm {
            let mut pose = serde_json::Map::new();
            for (name, degrees) in [
                ("roll", targets.roll),
                ("shoulder", targets.shoulder),
                ("elbow", targets.elbow),
            ] {
                if let Some(degrees) = degrees {
                    pose.insert(name.to_owned(), json!(degrees));
                }
            }
            lines.push(json!({ "pose": pose }).to_string());
        }
        let Some(looks) = &self.looks else {
            return Err(Error::new(
                ErrorCode::Refused,
                "the body's lease socket is not on here",
            ));
        };
        let join = (lines.len() > 1).then(crate::body_lease::Join::default);
        for line in lines {
            looks
                .send(crate::body_lease::Look {
                    client: client.to_owned(),
                    re,
                    line,
                    join: join.clone(),
                })
                .map_err(|_| not_here("the body's lease"))?;
        }
        // As any look taken: a hand-follow ends.
        if head && let Some(follow) = &self.follow {
            *follow.lock().expect("follower") = None;
        }
        Ok(json!({"to": "body"}))
    }

    /// `client`'s light asked of `pai-act`, and `answer` once it has its turn.
    fn ring(&mut self, client: &str, shown: Shown, answer: Value) -> Result<Reply, Error> {
        let (told, came) = channel();
        self.light_asked(client, shown, move |refused| {
            let _ = told.send(refused);
        })?;
        Ok(Reply::Later(Box::new(move || match came.recv() {
            Ok(None) => Ok(answer),
            Ok(Some(why)) => Err(Error::new(
                ErrorCode::Refused,
                format!("the ring did not take it: {why}"),
            )),
            Err(_) => Err(not_here("the ring")),
        })))
    }

    /// `client`'s light asked of `pai-act`, its last one asked again while
    /// that is on, so the ring changes one light and ends none. `told` why it
    /// got no turn, or nothing.
    fn light_asked(
        &mut self,
        client: &str,
        shown: Shown,
        told: impl FnOnce(Option<String>) + Send + 'static,
    ) -> Result<(), Error> {
        let asks = self.asks.as_ref().ok_or_else(|| not_here("the ring"))?;
        let now_us = (self.clock)();
        let on = self.lights.get(client);
        let on = on.filter(|(_, until_us)| *until_us > now_us);
        let id = on.map_or_else(acts::new_id, |(id, _)| id.clone());
        let until_us = now_us + u64::from(shown.for_ms) * 1_000;
        let ask = light_ask(&id, &source(client), &shown);
        ask.check()
            .map_err(|invalid| Error::new(ErrorCode::Refused, invalid.0))?;
        let (watch, asker) = (self.watch.clone(), client.to_owned());
        let taken = asks.lights.ask(move |acts| {
            let refused = match acts.ask(&ask) {
                Ok(reply) if reply.turn != "refused" => None,
                Ok(reply) => Some(reply.why.unwrap_or_else(|| "refused".to_owned())),
                Err(why) => Some(why),
            };
            // Its own pixels are kept to be shown as `shows.pixels` while it
            // holds them; any other light from it (or its stop) ends that.
            if refused.is_none()
                && let Some(watch) = &watch
                && let Ok(mut watch) = watch.lock()
            {
                match &shown.pixels {
                    Some(pixels) => watch.hold_pixels(&asker, &shown.light, pixels, until_us),
                    None => watch.release_pixels(&asker),
                }
            }
            told(refused);
        });
        if !taken {
            return Err(full("the ring"));
        }
        self.lights.insert(client.to_owned(), (id, until_us));
        Ok(())
    }

    /// `say`: the computer's words exactly as sent, rendered straight
    /// through the voice's speech service with no model or tools (`exact`),
    /// spoken once the person isn't talking; with `rephrase`, given to the
    /// voice's model as a written turn, as before.
    fn say(&mut self, client: &str, re: u64, text: &str, rephrase: bool) -> Result<Value, Error> {
        let mut line = json!({"skill": "control", "text": text, "expires_in_ms": SAY_EXPIRES_MS});
        if !rephrase {
            line["exact"] = json!(true);
            // Who had it said, so the voice can tell `lamp.said` to this
            // computer alone; a voice from before refuses it and the line
            // is said again without (`say_to_voice`).
            line["by"] = json!(client);
            // An installed app's line names the app, as its socket's cgroup
            // did, never its words: the voice tells it to the model once
            // it played whole (#8386's stopgap, `PAI_APP_MEMORY`).
            if let Some((id, title)) = &self.asking_app {
                line["app"] = json!(id);
                line["app_name"] = json!(title);
            }
        }
        self.say_to_voice_counted(client, re, line, true)
    }

    /// `sound`: the lamp's own short hum, the voice's built-in cue (no file,
    /// no model), through the same queue, quiet, rarity and privacy gates as
    /// a skill's sound; or one of the computer's own clips by name, played
    /// from the clips folder as an exact line is (once the person isn't
    /// talking, no rarity). Its outcome is a `done`, as a say's is.
    fn sound(&mut self, client: &str, re: u64, name: &str) -> Result<Value, Error> {
        if crate::protocol::SOUNDS.contains(&name) {
            return self.say_to_voice(
                client,
                re,
                json!({"skill": "control", "cue": "hum", "expires_in_ms": SAY_EXPIRES_MS}),
            );
        }
        let Some(folder) = &self.clips else {
            return Err(Error::new(ErrorCode::Refused, crate::session::SOUNDS_OFF));
        };
        let Some(path) =
            crate::sounds::Sounds::path(folder, client, name).filter(|path| path.is_file())
        else {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "no clip named {name} on this lamp for this computer: sound.upload it first"
                ),
            ));
        };
        self.say_to_voice(
            client,
            re,
            json!({"skill": "control", "clip": path, "expires_in_ms": SAY_EXPIRES_MS}),
        )
    }

    /// `turn.start`: a turn asked of the voice, as a say is, its outcome a
    /// `done`. The turn's id from the voice's `begun` is kept for this
    /// computer's `turn.end`, in place of its earlier turn's; a start
    /// refused before its `begun` leaves the earlier id. The earlier id
    /// goes with the start as `after`: the voice opens a turn of the same
    /// computer's during that turn's own conversation, and refuses it only
    /// for the person's conversation or another computer's turn.
    fn turn_start(&self, client: &str, re: u64, prompt: Option<&str>) -> Result<Value, Error> {
        let Some(path) = self.say.clone() else {
            return Err(not_here("the voice"));
        };
        let mut line =
            json!({"skill": "control", "turn": "start", "expires_in_ms": SAY_EXPIRES_MS});
        if let Some(prompt) = prompt {
            line["text"] = json!(prompt);
        }
        let seq = {
            let mut voice = self.voice.lock().expect("voice");
            if let Some(earlier) = voice.begun.get(client) {
                line["after"] = json!(earlier.id);
            }
            let seq = voice.next();
            voice
                .turns
                .entry(client.to_owned())
                .or_default()
                .push(Turn { seq, waiting: None });
            seq
        };
        let (voice, events, client) = (self.voice.clone(), self.events.clone(), client.to_owned());
        // Off the door's lock, as a say.
        std::thread::spawn(move || {
            // Its id replaces the earlier turn's only now, as it begins.
            let begun = |said: &Value| {
                if let Some(id) = said["id"].as_u64() {
                    let mut voice = voice.lock().expect("voice");
                    voice.begun.insert(client.clone(), Begun { id, re });
                    if let Some(turn) = voice.turn(&client, seq) {
                        turn.waiting = None;
                    }
                }
            };
            let (how, why) = match UnixStream::connect(&path)
                .and_then(|mut stream| writeln!(stream, "{line}").map(|()| stream))
            {
                Ok(stream) => {
                    // Kept with the start while it waits; gone meanwhile, its
                    // computer's start is let go at once.
                    let kept = stream.try_clone().ok();
                    let waits = match voice.lock().expect("voice").turn(&client, seq) {
                        Some(turn) => {
                            turn.waiting = kept;
                            true
                        }
                        None => false,
                    };
                    if !waits {
                        let _ = stream.shutdown(Shutdown::Both);
                    }
                    let _ = stream.set_read_timeout(Some(SAY_ANSWER_WITHIN));
                    outcome_with(BufReader::new(stream), begun)
                }
                Err(error) => (
                    "dropped",
                    Some(format!("the voice did not take it: {error}")),
                ),
            };
            // A voice from before turns refuses the field it doesn't know.
            let why = why.map(|why| {
                if why == format!("refused: {NOT_ITS_PROTOCOL}") {
                    format!("refused: {NO_TURNS}")
                } else {
                    why
                }
            });
            // Answered: no longer a start waiting. Its id, if it began,
            // stays for a `turn.end` while its conversation may go on.
            {
                let mut voice = voice.lock().expect("voice");
                if let Some(turns) = voice.turns.get_mut(&client) {
                    turns.retain(|turn| turn.seq != seq);
                    if turns.is_empty() {
                        voice.turns.remove(&client);
                    }
                }
            }
            let mut done = json!({"ev": "done", "re": re, "how": how});
            if let Some(why) = why {
                done["why"] = json!(why);
            }
            events(&client, done);
        });
        Ok(json!({"to": "voice"}))
    }

    /// `turn.end`: the end of this computer's own turn, by the id the voice
    /// gave its latest begun turn, answered once the voice says. Without a
    /// turn of its own the voice isn't asked. The id is forgotten once the
    /// voice ended it or said it is no turn of this computer's.
    fn turn_end(&self, client: &str) -> Result<Reply, Error> {
        let Some(path) = self.say.clone() else {
            return Err(not_here("the voice"));
        };
        let begun = {
            let voice = self.voice.lock().expect("voice");
            match voice.begun.get(client) {
                Some(begun) => *begun,
                // Asked and not begun: the voice has no id for it yet.
                None if voice
                    .turns
                    .get(client)
                    .is_some_and(|turns| !turns.is_empty()) =>
                {
                    return Err(Error::new(
                        ErrorCode::Busy,
                        "this computer's turn has not begun yet",
                    ));
                }
                None => return Err(Error::new(ErrorCode::Busy, NOT_THIS_TURN)),
            }
        };
        let (voice, client) = (self.voice.clone(), client.to_owned());
        Ok(Reply::Later(Box::new(move || {
            let (_, said) = ask_voice(
                &path,
                &json!({"skill": "control", "turn": "end", "id": begun.id}),
            )?;
            let ended = said["outcome"] == "ended";
            if ended || said["why"] == NOT_THIS_TURN {
                // Used: forgotten, unless a newer turn began meanwhile.
                let mut voice = voice.lock().expect("voice");
                if voice.begun.get(&client) == Some(&begun) {
                    voice.begun.remove(&client);
                }
            }
            if ended {
                Ok(json!({"turn": "ended", "started": begun.re}))
            } else {
                Err(refusal_of(&said, NO_TURNS))
            }
        })))
    }

    /// `listen.set`: `false` holds this computer's mute on one say socket
    /// connection, answered once the voice took it; again while held, the
    /// same. `true` lifts it on that connection and closes it; with none
    /// held, nothing is asked.
    fn listen(&self, client: &str, re: u64, on: bool) -> Result<Reply, Error> {
        let mut voice = self.voice.lock().expect("voice");
        match voice.mutes.get(client) {
            Some(Mute { held: None, .. }) => {
                return Err(Error::new(ErrorCode::Busy, MUTE_BEING_TAKEN));
            }
            Some(Mute { held: Some(_), .. }) if !on => {
                return Ok(Reply::Now(json!({"mute": "held"})));
            }
            Some(Mute { held: Some(_), .. }) => {
                if let Some(Mute {
                    held: Some(held), ..
                }) = voice.mutes.remove(client)
                {
                    lift(&held);
                }
                return Ok(Reply::Now(json!({"mute": "lifted"})));
            }
            None if on => return Ok(Reply::Now(json!({"mute": "nothing_held"}))),
            None => {}
        }
        let Some(path) = self.say.clone() else {
            return Err(not_here("the voice"));
        };
        let seq = voice.next();
        voice
            .mutes
            .insert(client.to_owned(), Mute { seq, held: None });
        drop(voice);
        let (voice, events, client) = (self.voice.clone(), self.events.clone(), client.to_owned());
        Ok(Reply::Later(Box::new(move || {
            let asked = ask_voice(&path, &json!({"skill": "control", "listen": false}));
            let reader = match asked {
                Ok((reader, said)) if said["outcome"] == "muted" => reader,
                Ok((_, said)) => {
                    voice.lock().expect("voice").forget_mute(&client, seq);
                    return Err(refusal_of(&said, NO_MUTE));
                }
                Err(error) => {
                    voice.lock().expect("voice").forget_mute(&client, seq);
                    return Err(error);
                }
            };
            {
                let mut held = voice.lock().expect("voice");
                let kept = reader.get_ref().try_clone();
                match (held.mutes.get_mut(&client), kept) {
                    (Some(mute), Ok(kept)) if mute.seq == seq => mute.held = Some(kept),
                    // Gone while the voice took it (its last connection, a
                    // revoke), or no way to keep it: let go at once.
                    (_, kept) => {
                        held.forget_mute(&client, seq);
                        drop(held);
                        let _ = reader.get_ref().shutdown(Shutdown::Both);
                        return Err(Error::new(
                            ErrorCode::Refused,
                            match kept {
                                Ok(_) => "this computer went as the voice took its mute".to_owned(),
                                Err(error) => {
                                    format!("the mute's connection can't be kept: {error}")
                                }
                            },
                        ));
                    }
                }
            }
            std::thread::spawn(move || watch_mute(reader, &voice, &client, seq, re, &events));
            Ok(json!({"mute": "held"}))
        })))
    }

    /// A line to the voice for `client`'s action `re`, kept for its `stop`
    /// (`{"cancel":true}` on the same connection) until its outcome comes.
    fn say_to_voice(&mut self, client: &str, re: u64, line: Value) -> Result<Value, Error> {
        self.say_to_voice_counted(client, re, line, false)
    }

    /// [`Self::say_to_voice`], a line said whole counted for `client` when
    /// `counted` (a `say`, never a sound: #8158's [`Parts::said_take`]).
    fn say_to_voice_counted(
        &mut self,
        client: &str,
        re: u64,
        line: Value,
        counted: bool,
    ) -> Result<Value, Error> {
        let Some(path) = self.say.clone() else {
            return Err(not_here("the voice"));
        };
        let events = self.events.clone();
        let client = client.to_owned();
        // Kept before the thread starts, so that a `stop` right after the
        // reply still reaches it.
        let number = self.next_say;
        self.next_say += 1;
        let says = Arc::clone(&self.says);
        let said = counted.then(|| Arc::clone(&self.said));
        says.lock()
            .expect("says")
            .entry(client.clone())
            .or_default()
            .insert(number, None);
        // Off the door's lock, connecting included (the Reviewer-lead's P3
        // on #3805: a voice whose backlog is full must not hold every
        // connection). The outcome comes when the turn ends, as `done`; a
        // voice that can't be reached is a `done` dropped, with why.
        std::thread::spawn(move || {
            let attempt =
                |line: &Value| match ask_voice_for_say(&path, line, &says, &client, number) {
                    Ok(Some(stream)) => {
                        let _ = stream.set_read_timeout(Some(SAY_ANSWER_WITHIN));
                        outcome(BufReader::new(stream))
                    }
                    Ok(None) => ("dropped", Some(format!("dropped: {STOPPED_BY_ASKER}"))),
                    Err(error) => (
                        "dropped",
                        Some(format!("the voice did not take it: {error}")),
                    ),
                };
            let mut result = attempt(&line);
            // A voice from before `by` refuses the field it doesn't know as
            // no say request: said again without it, so a computer's line
            // is still said (only `lamp.said` can't name it then).
            if line.get("by").is_some()
                && result.1.as_deref() == Some(&format!("refused: {NOT_ITS_PROTOCOL}"))
            {
                let mut plain = line.clone();
                if let Some(fields) = plain.as_object_mut() {
                    for field in ["by", "app", "app_name"] {
                        fields.remove(field);
                    }
                }
                result = attempt(&plain);
            }
            let (how, why) = result;
            forget_say(&says, &client, number);
            // Counted before its `done` is sent, so a run that waited for
            // the `done` ends with it counted.
            if let Some(said) = said.filter(|_| how == "finished") {
                let mut said = said.lock().expect("said");
                let kept = said.entry(client.clone()).or_default();
                kept.count += 1;
                if kept.first.is_none() {
                    kept.first = line["text"].as_str().map(said_first);
                }
            }
            let mut done = json!({"ev": "done", "re": re, "how": how});
            if let Some(why) = why {
                done["why"] = json!(why);
            }
            events(&client, done);
        });
        Ok(json!({"to": "voice"}))
    }
}

/// The voice's why for a computer's turn ended by the person beginning to
/// talk with the lamp in its window (`pai_voice::control_turn::PERSON_TALKING`).
const PERSON_TALKING: &str = "the person is talking";
/// The voice's whys a turn's `done` gives as `cut_short`, not `dropped`:
/// the person began talking in its window, or its own computer's
/// `turn.end` cut its answer (`pai_voice::control_turn::CUT_BY_ITS_COMPUTER`).
const CUT_SHORT_WHYS: [&str; 2] = [PERSON_TALKING, "ended by this computer"];

/// Asks the voice for say `number` of `client`, unless its `stop` came
/// first (`None`): the connection the outcome comes on, kept for a `stop`;
/// one that came while connecting is sent on at once.
fn ask_voice_for_say(
    path: &std::path::Path,
    line: &Value,
    says: &Says,
    client: &str,
    number: u64,
) -> std::io::Result<Option<UnixStream>> {
    if !is_kept(says, client, number) {
        return Ok(None);
    }
    let mut stream = UnixStream::connect(path)?;
    writeln!(stream, "{line}")?;
    let _ = stream.set_write_timeout(Some(SAY_CANCEL_WITHIN));
    let kept = stream.try_clone()?;
    let mut says = says.lock().expect("says");
    match says
        .get_mut(client)
        .and_then(|asked| asked.get_mut(&number))
    {
        Some(slot) => *slot = Some(kept),
        None => {
            let _ = writeln!(&kept, "{SAY_CANCEL}");
        }
    }
    Ok(Some(stream))
}

fn is_kept(says: &Says, client: &str, number: u64) -> bool {
    says.lock()
        .expect("says")
        .get(client)
        .is_some_and(|asked| asked.contains_key(&number))
}

/// Say `number` of `client` is answered: no `stop` reaches it now.
fn forget_say(says: &Says, client: &str, number: u64) {
    let mut says = says.lock().expect("says");
    if let Some(asked) = says.get_mut(client) {
        asked.remove(&number);
        if asked.is_empty() {
            says.remove(client);
        }
    }
}

/// The say socket's outcome, past the `begun` event, in the protocol's
/// words (`done.how`: `finished`, `cut_short`, `dropped`; the Reviewer-lead's
/// and harness-reviewer's P2 on #3805): `spoken` is `finished`; `dropped`,
/// `expired`, `refused` and no outcome at all are `dropped`, the voice's
/// own word and why in `why`.
fn outcome(reader: impl std::io::BufRead) -> (&'static str, Option<String>) {
    outcome_with(reader, |_| {})
}

/// As [`outcome`], each event before it (`begun`) handed to `event`.
fn outcome_with(
    reader: impl std::io::BufRead,
    mut event: impl FnMut(&Value),
) -> (&'static str, Option<String>) {
    for line in reader.lines() {
        let Ok(line) = line else { break };
        let Ok(said) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if said.get("event").is_some() {
            event(&said);
            continue;
        }
        let word = said["outcome"].as_str().unwrap_or("failed");
        if word == "spoken" {
            return ("finished", None);
        }
        // A computer's turn ended because the person began talking with
        // the lamp in its window: the person wins, and the turn was cut
        // short, not dropped.
        // So is one whose answer its own computer cut with `turn.end`.
        if let Some(why) = said["why"]
            .as_str()
            .filter(|why| CUT_SHORT_WHYS.contains(why))
            && word == "dropped"
        {
            return ("cut_short", Some(why.to_owned()));
        }
        let why = match said["why"].as_str() {
            Some(why) => format!("{word}: {why}"),
            None => word.to_owned(),
        };
        return ("dropped", Some(why));
    }
    ("dropped", Some("the voice gave no outcome".to_owned()))
}

/// `line` on a new say socket connection, and the voice's first outcome on
/// it (past any event): the connection kept, to read on or hold.
fn ask_voice(
    path: &std::path::Path,
    line: &Value,
) -> Result<(BufReader<UnixStream>, Value), Error> {
    let not_taken = |error: std::io::Error| {
        Error::new(
            ErrorCode::Refused,
            format!("the voice did not take it: {error}"),
        )
    };
    let mut stream = UnixStream::connect(path).map_err(not_taken)?;
    writeln!(stream, "{line}").map_err(not_taken)?;
    let _ = stream.set_read_timeout(Some(VOICE_ANSWER_WITHIN));
    let mut reader = BufReader::new(stream);
    let mut said = String::new();
    loop {
        said.clear();
        match reader.read_line(&mut said) {
            Ok(0) | Err(_) => {
                return Err(Error::new(ErrorCode::Refused, "the voice gave no answer"));
            }
            Ok(_) => {}
        }
        if let Ok(said) = serde_json::from_str::<Value>(&said)
            && said.get("outcome").is_some()
        {
            return Ok((reader, said));
        }
    }
}

/// The voice's refusal of a `turn.end` or a `listen`, in the protocol's
/// words: `busy` for another's turn, the voice's own why otherwise, and
/// `older` for a voice from before these, which doesn't know the field.
fn refusal_of(said: &Value, older: &str) -> Error {
    let word = said["outcome"].as_str().unwrap_or("failed");
    let why = said["why"].as_str();
    match (word, why) {
        ("refused", Some(NOT_THIS_TURN)) => Error::new(ErrorCode::Busy, NOT_THIS_TURN),
        ("refused", Some(NOT_ITS_PROTOCOL)) => Error::new(ErrorCode::Refused, older),
        ("refused", Some(why)) => Error::new(ErrorCode::Refused, why),
        (word, Some(why)) => Error::new(ErrorCode::Refused, format!("{word}: {why}")),
        (word, None) => Error::new(ErrorCode::Refused, word),
    }
}

/// Lifts a held mute: `listen: true` on its own connection, then closed,
/// which lifts it too if the line didn't reach the voice.
fn lift(held: &UnixStream) {
    let _ = held.set_write_timeout(Some(Duration::from_millis(200)));
    let mut out = held;
    let _ = writeln!(out, "{}", json!({"skill": "control", "listen": true}));
    let _ = held.shutdown(Shutdown::Both);
}

/// Reads a held mute's connection until it ends. Ended by the voice (a
/// hand on the head lifted it, or the voice let the connection go) while
/// still this computer's, it is forgotten and the computer told, a `done`
/// naming the `listen.set` that asked for it, `cut_short` with the voice's
/// why. Ended by the door (`listen.set true`, the computer gone), nothing
/// is told.
fn watch_mute(
    mut reader: BufReader<UnixStream>,
    voice: &Mutex<Voice>,
    client: &str,
    seq: u64,
    re: u64,
    events: &Events,
) {
    let _ = reader.get_ref().set_read_timeout(None);
    let mut why = "the voice let it go".to_owned();
    for line in (&mut reader).lines() {
        let Ok(line) = line else { break };
        if let Ok(said) = serde_json::from_str::<Value>(&line)
            && said["outcome"] == "lifted"
        {
            why = said["why"].as_str().unwrap_or("lifted").to_owned();
            break;
        }
    }
    if voice.lock().expect("voice").forget_mute(client, seq) {
        eprintln!("pai-control: {client}'s mute was lifted by the voice: {why}");
        events(
            client,
            json!({"ev": "done", "re": re, "how": "cut_short", "why": why}),
        );
    }
}

/// The named light nearest a computer's own pixels, for a ring that draws
/// none and for `light/drawn`: the tint nearest their mean colour, at the
/// level nearest their brightness (the brightest channel of the brightest
/// pixel), off when every pixel is.
fn nearest_light(pixels: &[[u8; 3]]) -> Light {
    let brightest = pixels
        .iter()
        .flat_map(|pixel| pixel.iter().copied())
        .max()
        .unwrap_or(0);
    if brightest == 0 {
        return Light {
            on: false,
            colour: "warm".to_owned(),
            level: 1,
        };
    }
    let lit: Vec<&[u8; 3]> = pixels
        .iter()
        .filter(|pixel| pixel.iter().any(|c| *c > 0))
        .collect();
    let mean: [f32; 3] = [0, 1, 2]
        .map(|at| lit.iter().map(|pixel| f32::from(pixel[at])).sum::<f32>() / lit.len() as f32);
    let top = mean.iter().copied().fold(0.0_f32, f32::max).max(1.0);
    let tint = mean.map(|channel| channel / top);
    let colour = Light::TINTS
        .iter()
        .min_by(|(_, a), (_, b)| {
            let far = |t: &[f32; 3]| (0..3).map(|at| (t[at] - tint[at]).powi(2)).sum::<f32>();
            far(a).total_cmp(&far(b))
        })
        .map_or("white", |(name, _)| name);
    let level = ((f32::from(brightest) / 255.0 * f32::from(Light::BRIGHTEST)).round() as u8)
        .clamp(1, Light::BRIGHTEST);
    Light {
        on: true,
        colour: colour.to_owned(),
        level,
    }
}

/// Where a computer's motions and lights are asked, each in its order.
struct Asks {
    motions: Lane,
    lights: Lane,
}

/// A light as it is asked.
struct Shown {
    light: Light,
    pattern: Option<LightPattern>,
    fade_ms: Option<u32>,
    pixels: Option<Vec<[u8; 3]>>,
    for_ms: u32,
}

fn light_ask(id: &str, source: &str, shown: &Shown) -> ActRequest {
    let mut args = BTreeMap::from([
        (ActRequest::SOURCE.to_owned(), json!(source)),
        ("level".to_owned(), json!(shown.light.level)),
        ("lasts_ms".to_owned(), json!(shown.for_ms)),
    ]);
    let more = [
        ("pattern", shown.pattern.map(|pattern| json!(pattern))),
        ("fade_ms", shown.fade_ms.map(|fade_ms| json!(fade_ms))),
        ("pixels", shown.pixels.as_ref().map(|pixels| json!(pixels))),
    ];
    for (name, value) in more {
        args.extend(value.map(|value| (name.to_owned(), value)));
    }
    let what = if shown.light.on {
        &shown.light.colour
    } else {
        "off"
    };
    acts::request(id, ActFrom::Computer, ActionKind::Light, what, args)
}

/// A motion's end, for the connection that asked it alone.
fn motion_done(connection: Option<u64>, re: u64, how: &str, why: Option<&str>) -> Value {
    let mut done = json!({"ev": "done", "re": re, "how": how});
    if let Some(why) = why {
        done["why"] = json!(why);
    }
    if let Some(connection) = connection {
        done[CONNECTION] = json!(connection);
    }
    done
}

fn full(part: &str) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!("{part} is busy: its queue is full"),
    )
}

fn source(client: &str) -> String {
    format!("control:{client}")
}

/// How long a call to pai-actions may take, asking and the answer: an
/// `amixer` write and its readback are tens of milliseconds.
pub const ACTIONS_WAIT: Duration = Duration::from_millis(1_500);

/// `pai-actions`' private service on the bus, which admits
/// `pai-control.service`: the same call and answer as its socket's line.
pub const ACTIONS_SERVICE: &str = "actions/call";
pub const ACTIONS_TYPE: &str = "pai_msgs/ActionsCall";
/// The only server `actions/call`'s answers are taken from: pai-actions'
/// unit, which runs as `pai`. Its socket lived in its own folder; on the bus
/// any part of the bus's group could answer otherwise.
pub const ACTIONS_SERVER: &[pai_bus::Writer] =
    &[pai_bus::Writer::new("pai-actions.service", "pai")];

/// The product's `actions/call` callers on `bus`: private, sending only to
/// a service socket pai-actions' user owns and taking answers only from
/// [`ACTIONS_SERVER`]. Nothing is made until the first call.
pub fn actions_calls(bus: &pai_bus::Bus) -> pai_bus::service::Calls {
    pai_bus::service::Calls::new_private_from(
        bus,
        ACTIONS_SERVICE,
        ACTIONS_TYPE,
        "control",
        ACTIONS_SERVER,
    )
}

/// One call on pai-actions' `actions/call`, its answer when `ok`, or why
/// not. Each call has an id no other call has, this process's or an
/// earlier one's with the same pid: pai-actions keeps its last answers by
/// caller and id, and a reused id would be given the old answer.
fn actions_call(calls: &pai_bus::service::Calls, name: &str, args: Value) -> Result<Value, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CALLS: AtomicU64 = AtomicU64::new(0);
    static STARTED: std::sync::OnceLock<u128> = std::sync::OnceLock::new();
    let started = STARTED.get_or_init(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos())
    });
    let id = format!(
        "volume.{}.{started}.{}",
        std::process::id(),
        CALLS.fetch_add(1, Ordering::Relaxed)
    );
    let call = json!({"op": "call", "name": name, "args": args});
    let (answer, _) = calls
        .call_attached(&id, &call, None, 0, ACTIONS_WAIT)
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::TimedOut => "pai-actions did not answer".to_owned(),
            _ => "pai-actions is not running".to_owned(),
        })?;
    if answer["ok"] == true {
        Ok(answer)
    } else {
        Err(answer["error"].as_str().unwrap_or("not done").to_owned())
    }
}

/// `{level, muted}` from pai-actions' `{"level": {"volume", "raw", ...}}`:
/// muted is a raw level of nothing.
fn volume_of(answer: &Value) -> Option<Value> {
    let level = answer["level"]["volume"]
        .as_u64()
        .filter(|level| *level <= 100)?;
    let raw = answer["level"]["raw"].as_u64()?;
    Some(json!({"level": level, "muted": raw == 0}))
}

fn not_here(part: &str) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!("{part} is not reachable from pai-control here"),
    )
}

fn waits_for(what: &str) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!("not routed yet: waits for {what}"),
    )
}

impl Parts for Lamp {
    fn act(&mut self, client: &str, re: u64, op: &Op, _now_us: u64) -> Result<Value, Error> {
        match op {
            Op::Gesture { name } => self.motion(client, re, name, None),
            Op::Move { step_ms, frames } => {
                let far = |_| Error::new(ErrorCode::Refused, "a count no joint has");
                let frames = frames.iter().map(|frame| {
                    let mut counts = [0; 5];
                    for (count, asked) in counts.iter_mut().zip(frame) {
                        *count = i16::try_from(*asked).map_err(far)?;
                    }
                    Ok(counts)
                });
                let drawn = DrawnMove {
                    step_ms: u16::try_from(*step_ms).map_err(far)?,
                    frames: frames.collect::<Result<_, Error>>()?,
                    hand_over_at_ms: None,
                    path: DrawnPath::Smooth,
                };
                self.motion(client, re, MOVE_NAME, Some(drawn))
            }
            Op::Say { text, rephrase } => self.say(client, re, text, rephrase.unwrap_or(false)),
            Op::Volume { to, step, mute } => self.volume(*to, *step, *mute),
            Op::Look { at } => self.look(client, re, at),
            Op::Joints { targets, .. } => self.joints(client, re, targets),
            Op::CameraSnapshot {} => self
                .camera
                .as_ref()
                .ok_or_else(|| not_here("the camera"))?
                .snapshot(client),
            Op::CameraStream { on, fps, size } => {
                let events = self.events.clone();
                self.camera
                    .as_mut()
                    .ok_or_else(|| not_here("the camera"))?
                    .stream(client, *on, *fps, size.as_deref(), events)
            }
            Op::MicrophoneStream { on } => {
                let events = self.events.clone();
                self.microphone
                    .as_mut()
                    .ok_or_else(|| not_here("the microphone"))?
                    .stream(client, *on, events)
            }
            Op::SpeakerStream { on, sample_rate } => {
                let events = self.events.clone();
                let speaker = self
                    .speaker
                    .clone()
                    .ok_or_else(|| not_here("the speaker"))?;
                // The stream is the connection's own: its frames come on it.
                let conn = self.asking.ok_or_else(|| {
                    Error::new(
                        ErrorCode::Refused,
                        "a speaker stream needs its own connection",
                    )
                })?;
                speaker.stream(conn, client, client, *on, *sample_rate, events)
            }
            Op::Express { feeling, strength } => self.express(client, re, feeling, *strength),
            Op::Sound { name } => self.sound(client, re, name),
            // The door sends a recorded move as a `move` (session.rs).
            Op::Play { .. } => Err(waits_for("the door's recorded moves")),
            Op::TurnStart { prompt } => self.turn_start(client, re, prompt.as_deref()),
            // Answered later, off the door's lock ([`Parts::reply`]): never here.
            Op::AgentTask { .. } => Err(Error::new(
                ErrorCode::BadRequest,
                "agent.task is answered off the door's lock",
            )),
            _ => Err(Error::new(ErrorCode::BadRequest, "not an action")),
        }
    }

    fn reply(&mut self, client: &str, re: u64, op: &Op, now_us: u64) -> Result<Reply, Error> {
        match op {
            Op::TurnEnd {} => self.turn_end(client),
            Op::ListenSet { on } => self.listen(client, re, *on),
            Op::Pose { jpeg } => self.pose(client, jpeg),
            Op::ToolCall { name, args, task } => {
                let tools = self
                    .tools
                    .clone()
                    .ok_or_else(|| Error::new(ErrorCode::Off, crate::tools::OFF))?;
                let (task, name, args) = (*task, name.clone(), Value::Object(args.clone()));
                Ok(Reply::Later(Box::new(move || {
                    tools.call(task, &name, &args)
                })))
            }
            // Up to five round trips to pai-tasks: run off the door's and
            // the parts' locks, its answer to the asking connection (Seventh's
            // P2 on #9130), so no other computer waits on it. The grant, the
            // switch's absence here and the rate were checked under the lock.
            Op::AgentTask { text } => {
                let tasks = self
                    .agent_tasks
                    .clone()
                    .ok_or_else(|| Error::new(ErrorCode::Off, crate::agent_tasks::OFF))?;
                // Its ticket is taken here, with the grant just checked: a
                // revoke or the grant taken away before its confirm is sent
                // keeps it from starting (the Reviewer's P2 on #9130).
                let (ticket, text) = (tasks.ticket(client), text.clone());
                Ok(Reply::Later(Box::new(move || tasks.start(&ticket, &text))))
            }
            Op::Light {
                colour: Some(colour),
                level,
                pattern,
                fade_ms,
                for_ms,
                ..
            } => self.light(
                client,
                colour,
                level.unwrap_or(1),
                *pattern,
                *fade_ms,
                *for_ms,
            ),
            Op::Light {
                rgb,
                pixels,
                brightness,
                fade_ms,
                for_ms,
                ..
            } => {
                let given: Vec<[u8; 3]> = match (rgb, pixels) {
                    (Some(rgb), _) => vec![
                        crate::protocol::hex_rgb(rgb).unwrap_or_default();
                        pai_msgs::LightRequest::PIXELS
                    ],
                    (_, Some(pixels)) => pixels
                        .iter()
                        .map(|pixel| crate::protocol::hex_rgb(pixel).unwrap_or_default())
                        .collect(),
                    _ => {
                        return Err(Error::new(
                            ErrorCode::BadRequest,
                            "one of colour, rgb or pixels",
                        ));
                    }
                };
                self.own_light(client, given, brightness.unwrap_or(100), *fade_ms, *for_ms)
            }
            _ => self.act(client, re, op, now_us).map(Reply::Now),
        }
    }

    /// As `stop`, and its mute's connection closed, which lifts it, and
    /// the connection of each turn start still waiting for the voice
    /// shut, which drops it there: no cue and no window for a computer
    /// gone or revoked. A begun turn is left to its `turn.end` and the
    /// person, as before. Shut off the lock: a shutdown never waits.
    fn agent_taken(&mut self, client: &str) {
        if let Some(tasks) = &self.agent_tasks {
            tasks.cut(client);
        }
    }

    fn gone(&mut self, client: &str, now_us: u64) {
        self.agent_taken(client);
        self.stop(client, now_us);
        let (held, turns) = {
            let mut voice = self.voice.lock().expect("voice");
            (voice.mutes.remove(client), voice.turns.remove(client))
        };
        for waiting in turns.into_iter().flatten().filter_map(|turn| turn.waiting) {
            let _ = waiting.shutdown(Shutdown::Both);
        }
        if let Some(Mute {
            held: Some(held), ..
        }) = held
        {
            let _ = held.shutdown(Shutdown::Both);
        }
    }

    fn motion_done(&self) -> bool {
        self.asks.is_some()
    }

    fn asking(&mut self, connection: Option<u64>) {
        self.asking = connection;
    }

    fn asking_app(&mut self, app: Option<(&str, &str)>) {
        self.asking_app = app.map(|(id, title)| (id.to_owned(), title.to_owned()));
    }

    fn said_take(&mut self, client: &str) -> u32 {
        self.said_take_first(client).0
    }

    fn say_tried(&mut self, client: &str, re: u64, text: &str) -> Result<Value, Error> {
        // Counted with its words as a say the voice said whole is, before
        // its `done` is sent, so a try that waited for the `done` ends with
        // it counted; its words go to the make's tried line.
        {
            let mut said = self.said.lock().expect("said");
            let kept = said.entry(client.to_owned()).or_default();
            kept.count += 1;
            if kept.first.is_none() {
                kept.first = Some(said_first(text));
            }
        }
        // Off the door's lock, as a voice's `done` is.
        let (events, client) = (self.events.clone(), client.to_owned());
        std::thread::spawn(move || {
            events(&client, json!({"ev": "done", "re": re, "how": "finished"}));
        });
        Ok(json!({"to": "make"}))
    }

    fn said_take_first(&mut self, client: &str) -> (u32, Option<String>) {
        self.said
            .lock()
            .expect("said")
            .remove(client)
            .map_or((0, None), |said| (said.count, said.first))
    }

    fn state(&self, kind: StateKind) -> Value {
        self.watch
            .as_ref()
            .and_then(|watch| watch.lock().ok().map(|watch| watch.state(kind)))
            .unwrap_or(Value::Null)
    }

    fn arrival_now(&self) -> Option<Value> {
        self.watch
            .as_ref()
            .and_then(|watch| watch.lock().ok().and_then(|watch| watch.arrival_now()))
    }

    fn streaming(&self, client: &str, media: Media, turn: Option<u64>) -> bool {
        match media {
            // A camera frame always carries its stream's turn (#5881).
            Media::Camera => turn.is_some_and(|turn| {
                self.camera
                    .as_ref()
                    .is_some_and(|camera| camera.streaming(client, turn))
            }),
            Media::Microphone => self
                .microphone
                .as_ref()
                .is_some_and(|microphone| microphone.streaming(client, turn)),
            Media::Speaker => self
                .speaker
                .as_ref()
                .is_some_and(|speaker| speaker.streaming(client)),
        }
    }

    fn newest_turn(&self, client: &str, media: Media) -> Option<u64> {
        match media {
            Media::Camera => self.camera.as_ref().and_then(|camera| camera.turn(client)),
            Media::Microphone => self
                .microphone
                .as_ref()
                .and_then(|microphone| microphone.newest_turn(client)),
            Media::Speaker => None,
        }
    }

    fn pair_cue(&mut self) {
        // The person's own light, or none when a cue would be out of place
        // (private, paused, asleep, talking, the light off, or the ring
        // showing another light): then nothing is asked at all.
        let Some(light) = self
            .watch
            .as_ref()
            .and_then(|watch| watch.lock().ok().and_then(|watch| watch.cue_light()))
        else {
            return;
        };
        let Some(asks) = &self.asks else {
            return;
        };
        let shown = Shown {
            light,
            // The ring's own "something came": one soft arc once around, then
            // the person's light as it was (a request that lapses).
            pattern: Some(LightPattern {
                kind: PatternKind::Pulse,
                period_ms: LightPattern::PULSE_DEFAULT_MS,
                low: 1,
            }),
            fade_ms: None,
            pixels: None,
            for_ms: PAIR_CUE_HOLD_MS,
        };
        let ask = light_ask(&acts::new_id(), &source("pairing"), &shown);
        // One that isn't taken is no one's business: the cue is a courtesy,
        // never a reason to fail.
        asks.lights.ask(move |acts| {
            if matches!(acts.ask(&ask), Ok(reply) if reply.turn != "refused") {
                eprintln!(
                    "pai-control: pairing cue: a pulse asked of the ring (a new computer was let in)"
                );
            }
        });
    }

    fn media_end(&mut self, client: &str, media: Media) {
        match media {
            Media::Camera => {
                if let Some(camera) = &mut self.camera {
                    camera.end(client);
                }
            }
            Media::Microphone => {
                if let Some(microphone) = &mut self.microphone {
                    microphone.end(client);
                }
            }
            Media::Speaker => {
                if let Some(speaker) = &self.speaker {
                    speaker.end_client(client);
                }
            }
        }
    }

    fn stop(&mut self, client: &str, _: u64) {
        if let Some(speaker) = &self.speaker {
            speaker.end_client(client);
        }
        if let Some(camera) = &mut self.camera {
            camera.end(client);
        }
        if let Some(microphone) = &mut self.microphone {
            microphone.end(client);
        }
        if let Some(follow) = &self.follow {
            let mut follower = follow.lock().expect("follower");
            if follower.as_deref() == Some(client) {
                *follower = None;
            }
        }
        // The light given back now: the same light, lapsing at once.
        let now_us = (self.clock)();
        if let Some((id, until_us)) = self.lights.remove(client)
            && until_us > now_us
            && let Some(asks) = &self.asks
        {
            if let Some(Ok(mut watch)) = self.watch.as_ref().map(|watch| watch.lock()) {
                watch.release_pixels(client);
            }
            let args = BTreeMap::from([(ActRequest::SOURCE.to_owned(), json!(source(client)))]);
            let (from, kind) = (ActFrom::Computer, ActionKind::Withdraw);
            let back = acts::request(&acts::new_id(), from, kind, &id, args);
            if !asks.lights.ask(move |acts| drop(acts.ask(&back))) {
                eprintln!("pai-control: a light not given back before its end: pai-act is busy");
            }
        }
        // Its own says cancelled, each on the connection that asked it, and
        // no other client's: one still connecting cancels itself when it
        // finds it is no longer kept (`ask_voice_for_say`).
        let stopped = self.says.lock().expect("says").remove(client);
        for stream in stopped.into_iter().flat_map(HashMap::into_values).flatten() {
            let _ = writeln!(&stream, "{SAY_CANCEL}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::tests::{Act, did, given};

    /// A lamp whose asks go to a pretend `pai-act` that gives each its turn,
    /// and what its computers are told.
    fn with_acts(
        turn: fn(&ActRequest) -> Value,
        ends: fn(&ActRequest) -> (&'static str, Option<&'static str>),
    ) -> (Lamp, Act, std::sync::mpsc::Receiver<(String, Value)>) {
        let act = Act::new(Duration::from_millis(20), turn, ends);
        let (tell, told) = channel();
        let events: Events = Arc::new(move |client: &str, event| {
            let _ = tell.send((client.to_owned(), event));
        });
        let lamp = Lamp::new(None, events)
            .acting(&act.acts)
            .with_clock(booted_61s_ago);
        (lamp, act, told)
    }

    /// The answer to one op, waited for.
    fn answer(lamp: &mut Lamp, client: &str, re: u64, op: &Op) -> Result<Value, Error> {
        match lamp.reply(client, re, op, 0)? {
            Reply::Now(answer) => Ok(answer),
            Reply::Later(run) => run(),
        }
    }

    /// The first `n` asks, once `pai-act` has them.
    fn asked(act: &Act, n: usize) -> Vec<ActRequest> {
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while act.asked().len() < n && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let asked = act.asked();
        assert_eq!(asked.len(), n, "{asked:?}");
        asked
    }

    fn dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("lamp-control-parts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn op(frame: &str) -> Op {
        crate::protocol::parse(frame).unwrap().op
    }

    fn quiet() -> Events {
        Arc::new(|_, _| {})
    }

    /// A gesture, a move and a feeling's move are asked of `pai-act` as a
    /// computer's, in the order they came, and each is told its end where it
    /// was asked.
    #[test]
    fn a_computers_motions_are_asked_of_the_action_layer_and_told_their_end() {
        let (mut lamp, act, told) = with_acts(given, did);
        lamp.asking(Some(9));
        let to_body = json!({"to": "body"});
        assert_eq!(answer(&mut lamp, "c_1", 1, &op(NOD)).unwrap(), to_body);
        lamp.asking(None);
        assert_eq!(answer(&mut lamp, "c_2", 3, &op(WALK)).unwrap(), to_body);
        let glad = op(r#"{"id":4,"op":"express","feeling":"glad"}"#);
        answer(&mut lamp, "c_1", 4, &glad).unwrap();
        let asked = asked(&act, 3);
        for (ask, (what, whose)) in asked.iter().zip([
            ("nod", "control:c_1"),
            ("control", "control:c_2"),
            ("glad-lift", "control:c_1"),
        ]) {
            assert_eq!(
                (ask.from, ask.action.kind),
                (ActFrom::Computer, ActionKind::Body)
            );
            assert_eq!(
                (ask.action.what.as_str(), ask.source()),
                (what, Some(whose))
            );
        }
        let drawn = |ask: &ActRequest| match &ask.drawn {
            Some(Drawn::Move(drawn)) => Some((drawn.step_ms, drawn.frames.clone())),
            _ => None,
        };
        assert_eq!(drawn(&asked[0]), None);
        assert_eq!(drawn(&asked[1]).unwrap().1[1], [20, 0, 30, 0, 0]);
        let written = crate::feelings::named("glad").unwrap().written();
        assert_eq!(
            drawn(&asked[2]),
            Some((written.step_ms, written.frames.clone()))
        );
        let mut ends: Vec<_> = (0..3)
            .map(|_| told.recv_timeout(Duration::from_secs(5)).unwrap())
            .collect();
        ends.sort_by_key(|(_, done)| done["re"].as_u64());
        let done = |re: u64| json!({"ev": "done", "re": re, "how": "finished"});
        let mut first = done(1);
        first[CONNECTION] = json!(9);
        assert_eq!(
            ends,
            [
                ("c_1".to_owned(), first),
                ("c_2".to_owned(), done(3)),
                ("c_1".to_owned(), done(4))
            ]
        );
    }

    /// One that gets no turn, one cut while it played and one the body lets go
    /// each say why, and a count no joint has is refused at once.
    #[test]
    fn a_motion_that_does_not_come_off_says_why() {
        let busy = |ask: &ActRequest| match ask.action.what.as_str() {
            "nod" => json!({"turn": "refused", "why": "busy"}),
            _ => given(ask),
        };
        let ends = |ask: &ActRequest| match ask.action.what.as_str() {
            "shy" => ("dropped", Some("held")),
            _ => ("cut", Some("replaced")),
        };
        let (mut lamp, _act, told) = with_acts(busy, ends);
        for (name, how, why) in [
            ("nod", "dropped", "busy"),
            ("shy", "dropped", "held"),
            ("bob", "cut_short", "replaced"),
        ] {
            let ask = op(&json!({"id": 5, "op": "gesture", "name": name}).to_string());
            answer(&mut lamp, "c_1", 5, &ask).unwrap();
            assert_eq!(
                told.recv_timeout(Duration::from_secs(5)).unwrap().1,
                json!({"ev": "done", "re": 5, "how": how, "why": why})
            );
        }
        let far = Op::Move {
            step_ms: 500,
            frames: vec![[0; 5], [70_000, 0, 0, 0, 0], [0; 5]],
        };
        assert!(answer(&mut lamp, "c_1", 6, &far).is_err());
    }

    /// The pairing cue (#7471): one light request, the ring's own "something
    /// came" (one pulse once around, four seconds) in the person's light, at
    /// skill priority so a conversation or a person overrides it, holding
    /// four and a half seconds and then lapsing; and nothing at all when the
    /// lamp is private, paused, asleep, talking, the light is off or not
    /// known, or the ring shows another light.
    #[test]
    fn a_pairing_cue_is_one_pulse_in_the_persons_light_and_none_when_it_is_out_of_place() {
        let (lamp, act, _told) = with_acts(given, did);
        let watch = Arc::new(Mutex::new(crate::watch::Watch::new()));
        let mut lamp = lamp.watching(watch.clone());
        // Asked in order, so what a cue asks is there before a light's answer.
        let lone = |act: &Act| {
            std::thread::sleep(Duration::from_millis(50));
            act.asked().len() == 1
        };
        // No light known: nothing is asked.
        lamp.pair_cue();
        assert!(act.asked().is_empty());
        let take = |topic: &str, payload: Value| {
            watch.lock().unwrap().take(topic, &payload, 1_000_000);
        };
        // A dim room (level 1, under the pulse's least): left quiet, not raised.
        take(
            "light/state",
            json!({"on": true, "colour": "warm", "level": 1}),
        );
        lamp.pair_cue();
        assert!(act.asked().is_empty(), "a dim room gets no cue");
        take(
            "light/state",
            json!({"on": true, "colour": "warm", "level": 2}),
        );
        lamp.pair_cue();
        let request = asked(&act, 1).remove(0);
        assert_eq!(request.source(), Some("control:pairing"));
        // The person's own warm at their own level, not a colour of ours.
        assert_eq!(request.action.what, "warm");
        assert_eq!(
            json!(request.action.args),
            json!({"source": "control:pairing", "level": 2, "lasts_ms": 4_500,
                "pattern": {"kind": "pulse", "period_ms": 4_000, "low": 1}})
        );
        // Each way a cue would be out of place: asked of nothing.
        for (topic, on, off) in [
            (
                "voice/privacy",
                json!({"permitted": false}),
                json!({"permitted": true}),
            ),
            (
                "robot/pause",
                json!({"paused": true}),
                json!({"paused": false}),
            ),
            (
                "voice/mute",
                json!({"muted": true, "reason": "sleep"}),
                json!({"muted": false}),
            ),
            (
                "voice/state",
                json!({"state": "speaking"}),
                json!({"state": "resting"}),
            ),
        ] {
            take(topic, on);
            lamp.pair_cue();
            assert!(lone(&act), "{topic}: no request");
            take(topic, off);
        }
        take(
            "light/state",
            json!({"on": false, "colour": "warm", "level": 3}),
        );
        lamp.pair_cue();
        assert!(lone(&act), "the light is off");
        take(
            "light/state",
            json!({"on": true, "colour": "warm", "level": 3}),
        );
        take(
            "light/drawn",
            json!({"on": true, "colour": "red", "level": 5}),
        );
        lamp.pair_cue();
        assert!(lone(&act), "the ring shows another light");
    }

    /// A light `pai-act` refuses is refused with its why, and a cue it refuses,
    /// or with no way to it at all, is nobody's business.
    #[test]
    fn a_light_with_no_turn_is_refused_and_a_cue_is_not_told() {
        let no = |_: &ActRequest| json!({"turn": "refused", "why": "busy"});
        let (lamp, act, _told) = with_acts(no, did);
        let watch = Arc::new(Mutex::new(crate::watch::Watch::new()));
        let light = json!({"on": true, "colour": "warm", "level": 3});
        watch.lock().unwrap().take("light/state", &light, 1);
        let mut lamp = lamp.watching(watch.clone());
        lamp.pair_cue();
        asked(&act, 1);
        let warm = op(r#"{"id":2,"op":"light","colour":"warm","level":2,"for_ms":1000}"#);
        let error = answer(&mut lamp, "c_1", 2, &warm).unwrap_err();
        assert_eq!(error.why, "the ring did not take it: busy");
        let mut none = Lamp::new(None, quiet()).watching(watch);
        none.pair_cue();
        assert!(answer(&mut none, "c_1", 2, &warm).is_err());
    }

    /// `express` is the feelings skill's own move and its light on the ring:
    /// glad's lift, breathing from the person's warm 3 down to 2 for 12 s;
    /// smaller below strength 0.5; with no light known, the move alone, said.
    #[test]
    fn express_is_the_feelings_skills_move_and_light() {
        let (lamp, act, _told) = with_acts(given, did);
        let watch = Arc::new(Mutex::new(crate::watch::Watch::new()));
        let mut lamp = lamp.watching(watch.clone());
        let glad = r#"{"id":1,"op":"express","feeling":"glad"}"#;
        // No light state yet: the move goes alone, and the answer says why.
        assert_eq!(
            answer(&mut lamp, "c_1", 1, &op(glad)).unwrap(),
            json!({"to": "body", "move": "glad-lift", "light": "the light shown is not known"})
        );
        let light = json!({"on": true, "colour": "warm", "level": 3});
        watch.lock().unwrap().take("light/state", &light, 0);
        let small = r#"{"id":2,"op":"express","feeling":"glad","strength":0.25}"#;
        assert_eq!(
            answer(&mut lamp, "c_1", 2, &op(small)).unwrap(),
            json!({"to": "body", "move": "glad-lift-50", "light": true})
        );
        let asked = asked(&act, 3);
        let peak = |ask: &ActRequest| match &ask.drawn {
            Some(Drawn::Move(drawn)) => {
                let counts = drawn.frames.iter().flatten();
                counts.map(|count| count.abs()).max()
            }
            _ => None,
        };
        let moves: Vec<_> = asked.iter().filter_map(peak).collect();
        assert!(moves.len() == 2 && moves[1] < moves[0], "{moves:?}");
        let lit = asked
            .iter()
            .find(|ask| ask.action.kind == ActionKind::Light)
            .unwrap();
        assert_eq!(lit.action.what, "warm");
        assert_eq!(
            json!(lit.action.args),
            json!({"source": "control:c_1", "level": 3, "lasts_ms": 12_000,
                "pattern": {"kind": "breathe", "period_ms": 6_000, "low": 2}})
        );
        // A feeling the skill doesn't have.
        let cross = op(r#"{"id":3,"op":"express","feeling":"cross"}"#);
        let error = answer(&mut lamp, "c_1", 3, &cross).unwrap_err();
        assert_eq!(error.code, ErrorCode::BadRequest);
    }

    const NOD: &str = r#"{"id":1,"op":"gesture","name":"nod"}"#;

    const WALK: &str = r#"{"id":3,"op":"move","step_ms":500,"frames":[[0,0,0,0,0],[20,0,30,0,0],[20,0,30,0,0],[0,0,0,0,0]]}"#;

    /// 61 s since boot.
    fn booted_61s_ago() -> u64 {
        61_000_000
    }

    /// A light is asked for as long as its `for_ms`, again under its own id
    /// while it is on, and its computer's `stop` takes it back, once.
    #[test]
    fn a_light_lapses_is_renewed_under_its_id_and_stop_takes_it_back() {
        let (mut lamp, act, _told) = with_acts(given, did);
        let breathe =
            r#"{"id":1,"op":"light","colour":"warm","level":3,"pattern":"breathe","for_ms":10000}"#;
        let to_ring = json!({"to": "ring"});
        assert_eq!(answer(&mut lamp, "c_1", 1, &op(breathe)).unwrap(), to_ring);
        // A candle at level 2 is the ring's own refusal, said.
        let candle =
            r#"{"id":2,"op":"light","colour":"warm","level":2,"pattern":"candle","for_ms":1000}"#;
        let error = answer(&mut lamp, "c_1", 2, &op(candle)).unwrap_err();
        assert_eq!(error.code, ErrorCode::Refused);
        assert!(error.why.contains("level 3"), "{}", error.why);
        let blue = r#"{"id":3,"op":"light","colour":"blue","level":2,"for_ms":10000}"#;
        answer(&mut lamp, "c_1", 3, &op(blue)).unwrap();
        answer(&mut lamp, "c_2", 3, &op(blue)).unwrap();
        lamp.stop("c_1", 0);
        lamp.stop("c_1", 0);
        answer(&mut lamp, "c_1", 4, &op(blue)).unwrap();
        let asked = asked(&act, 5);
        assert_eq!(
            json!(asked[0].action),
            json!({"kind": "light", "what": "warm", "args": {"source": "control:c_1",
                "level": 3, "lasts_ms": 10_000,
                "pattern": {"kind": "breathe", "period_ms": 6_000, "low": 1}}})
        );
        assert_eq!(asked[1].id, asked[0].id, "one light, changed");
        assert_ne!(asked[2].id, asked[0].id, "another computer's own");
        assert_eq!(asked[3].action.kind, ActionKind::Withdraw);
        assert_eq!(asked[3].action.what, asked[0].id);
        assert_eq!(asked[3].source(), Some("control:c_1"));
        assert_ne!(asked[4].id, asked[0].id, "a new one after its stop");
    }

    /// "The ring, pixel by pixel": a computer's own colour or pixels go to
    /// the ring as given, at their brightness, with the nearest named light
    /// beside them for a ring that draws none, off when every one is black.
    #[test]
    fn a_computers_own_pixels_go_to_the_ring_at_their_brightness() {
        let (mut lamp, act, _told) = with_acts(given, did);
        let mut pixels = vec!["#000000"; 32];
        let off = json!({"id": 1, "op": "light", "pixels": pixels, "for_ms": 1000});
        answer(&mut lamp, "c_1", 1, &op(&off.to_string())).unwrap();
        pixels[0] = "#ff0000";
        pixels[1] = "#00ff80";
        let frame =
            json!({"id": 1, "op": "light", "pixels": pixels, "brightness": 50, "for_ms": 3000});
        assert_eq!(
            answer(&mut lamp, "c_1", 1, &op(&frame.to_string())).unwrap(),
            json!({"to": "ring", "pixels": 32})
        );
        let rgb = r##"{"id":2,"op":"light","rgb":"#2040ff","fade_ms":2000,"for_ms":1000}"##;
        answer(&mut lamp, "c_1", 2, &op(rgb)).unwrap();
        let asked = asked(&act, 3);
        assert_eq!(asked[0].action.what, "off");
        let args = &asked[1].action.args;
        assert_eq!(args["lasts_ms"], 3_000);
        assert_eq!(args["pixels"].as_array().unwrap().len(), 32);
        assert_eq!(
            (&args["pixels"][0], &args["pixels"][1], &args["pixels"][2]),
            (&json!([128, 0, 0]), &json!([0, 128, 64]), &json!([0, 0, 0]))
        );
        // Red and teal, half bright: their mean is near white, at level 3,
        // on a ring without pixels.
        assert_eq!(
            (asked[1].action.what.as_str(), &args["level"]),
            ("white", &json!(3))
        );
        assert_eq!(asked[2].action.args["fade_ms"], 2_000);
        assert_eq!(asked[2].action.args["pixels"][31], json!([32, 64, 255]));
    }

    /// pai-actions' call socket answering `calls` the way it does: each
    /// asked line is kept, and the level moves as the voice's own steps do.
    /// A bus with a stand-in pai-actions answering `calls` calls on
    /// `actions/call` from pai-control with `answer`, the callers that ask
    /// it (each answer named as pai-actions' own in the kernel's place,
    /// both units root's here: `pai` has no uid on a Mac), and the bodies
    /// it took.
    fn actions(
        calls: usize,
        mut answer: impl FnMut(&Value) -> Value + Send + 'static,
    ) -> (
        crate::npu::tests::Dir,
        pai_bus::service::Calls,
        std::thread::JoinHandle<Vec<Value>>,
    ) {
        use pai_bus::service::{Caller, Server, Writer};
        const ACTIONS: &[Writer] = &[Writer::new("pai-actions.service", "root")];
        const CONTROL: &[Writer] = &[Writer::new("pai-control.service", "root")];
        let named = |unit: &str| Caller {
            pid: 1,
            uid: 0,
            unit: Some(unit.into()),
        };
        let dir = crate::npu::tests::Dir::new();
        let bus = pai_bus::Bus::new(&dir.0).unwrap();
        let mut server = Server::bind_private_for_test(
            &bus,
            ACTIONS_SERVICE,
            ACTIONS_TYPE,
            "actions",
            CONTROL,
            named("pai-control.service"),
        )
        .unwrap();
        let serving = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for _ in 0..calls {
                let call = loop {
                    if let Some(call) = server.recv(Duration::from_secs(5)).unwrap() {
                        break call;
                    }
                };
                let said = answer(&call.body);
                asked.push(call.body.clone());
                server.reply(call, Ok(said)).unwrap();
            }
            asked
        });
        let calls = pai_bus::service::Calls::new_private_from_naming(
            &bus,
            ACTIONS_SERVICE,
            ACTIONS_TYPE,
            "control",
            ACTIONS,
            Arc::new(move || Box::new(move |_| Some(named("pai-actions.service")))),
        );
        (dir, calls, serving)
    }

    /// pai-actions' volume, as its executive answers the app's calls.
    fn volume_level() -> impl FnMut(&Value) -> Value + Send + 'static {
        let (mut level, mut before) = (50u64, 50u64);
        move |call: &Value| {
            match (call["name"].as_str().unwrap(), &call["args"]) {
                ("volume_to", args) => level = args["volume"].as_u64().unwrap(),
                ("volume_step", args) if args["step"] == "up" => level = (level + 20).min(100),
                ("volume_step", _) => level = level.saturating_sub(20).max(10),
                ("volume_muted", args) if args["muted"] == true => (before, level) = (level, 0),
                ("volume_muted", _) => level = before,
                _ => {}
            }
            json!({"ok": true, "level": {"volume": level, "raw": level, "max_volume": 100}})
        }
    }

    /// `pose` (#7415): off without an NPU socket; never while the
    /// lamp is private, or with no watch to say it isn't; else sent on to
    /// pai-npu off the door's lock, its answer given back, and dropped if
    /// the lamp turned private meanwhile.
    #[test]
    fn a_pose_goes_to_the_npu_service_and_never_while_private() {
        let pose = op(r#"{"id":1,"op":"pose","jpeg":"AAAA"}"#);
        let mut off = Lamp::new(None, quiet());
        assert_eq!(
            off.reply("c_1", 1, &pose, 0).unwrap_err().code,
            ErrorCode::Off
        );
        let (_bus, npu, served) = crate::npu::tests::stand_in(vec![
            json!({"ok":true,"pose":null,"width":640,"height":480,"model":"m","ms":{"total":12.5}}),
            json!({"ok":false,"code":"preparing","why":"the pose model is being fetched","retry_ms":2000}),
        ]);
        let unwatched = Lamp::new(None, quiet()).posing(npu.clone());
        let mut unwatched = unwatched;
        assert_eq!(
            unwatched.reply("c_1", 1, &pose, 0).unwrap_err().code,
            ErrorCode::Private
        );
        let watch = Arc::new(Mutex::new(crate::watch::Watch::new()));
        let mut lamp = Lamp::new(None, quiet()).watching(watch.clone()).posing(npu);
        let later = |reply: Result<Reply, Error>| match reply.unwrap() {
            Reply::Later(run) => run(),
            Reply::Now(now) => panic!("answered at once: {now}"),
        };
        let answer = later(lamp.reply("c_1", 1, &pose, 0)).unwrap();
        assert_eq!(answer["width"], 640);
        assert_eq!(answer["ms"]["total"], 12.5);
        let preparing = later(lamp.reply("c_1", 2, &pose, 0)).unwrap_err();
        assert_eq!(
            (preparing.code, preparing.retry_ms),
            (ErrorCode::Preparing, Some(2000))
        );
        let asked = served.join().unwrap();
        assert_eq!(
            asked[0],
            (json!({"op": "pose", "client": "c_1"}), vec![0, 0, 0])
        );
        // Private: refused at the ask, nothing sent.
        watch
            .lock()
            .unwrap()
            .take("voice/privacy", &json!({"permitted": false}), 1);
        assert_eq!(
            lamp.reply("c_1", 3, &pose, 0).unwrap_err().code,
            ErrorCode::Private
        );
    }

    #[test]
    fn the_volume_op_sets_steps_and_mutes_through_lamp_actions_app_calls() {
        let (_dir, calls, serving) = actions(4, volume_level());
        let mut lamp = Lamp::new(None, quiet()).volume_through(calls);
        let mut ask = |frame: &str| lamp.act("c_1", 1, &op(frame), 0).unwrap();
        assert_eq!(
            ask(r#"{"id":1,"op":"volume","to":35}"#),
            json!({"level": 35, "muted": false})
        );
        assert_eq!(
            ask(r#"{"id":2,"op":"volume","step":"up"}"#),
            json!({"level": 55, "muted": false})
        );
        assert_eq!(
            ask(r#"{"id":3,"op":"volume","mute":true}"#),
            json!({"level": 0, "muted": true})
        );
        assert_eq!(
            ask(r#"{"id":4,"op":"volume","mute":false}"#),
            json!({"level": 55, "muted": false})
        );
        let asked = serving.join().unwrap();
        assert_eq!(
            asked
                .iter()
                .map(|call| (call["name"].clone(), call["args"].clone()))
                .collect::<Vec<_>>(),
            [
                (json!("volume_to"), json!({"volume": 35})),
                (json!("volume_step"), json!({"step": "up"})),
                (json!("volume_muted"), json!({"muted": true})),
                (json!("volume_muted"), json!({"muted": false})),
            ]
        );
    }

    #[test]
    fn a_volume_without_lamp_actions_or_refused_by_it_says_why() {
        let mut lamp = Lamp::new(None, quiet());
        let error = lamp
            .act("c_1", 1, &op(r#"{"id":1,"op":"volume","to":10}"#), 0)
            .unwrap_err();
        assert!(error.why.contains("not reachable"), "{}", error.why);
        let (_dir, calls, actions) = actions(
            1,
            |_| json!({"ok": false, "error": "this lamp has no volume control"}),
        );
        let mut lamp = Lamp::new(None, quiet()).volume_through(calls);
        let error = lamp
            .act("c_1", 1, &op(r#"{"id":1,"op":"volume","step":"down"}"#), 0)
            .unwrap_err();
        actions.join().unwrap();
        assert_eq!(error.code, ErrorCode::Refused);
        assert!(error.why.contains("no volume control"), "{}", error.why);
    }

    #[test]
    fn a_say_is_written_words_and_its_outcome_comes_as_done() {
        let dir = dir("say");
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let told: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let sink = told.clone();
        let events: Events =
            Arc::new(move |client, event| sink.lock().unwrap().push((client.to_owned(), event)));
        let voice = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            let mut out = &stream;
            writeln!(out, r#"{{"event":"begun","at_us":5}}"#).unwrap();
            writeln!(out, r#"{{"outcome":"spoken"}}"#).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        });
        let mut lamp = Lamp::new(Some(path), events);
        assert_eq!(
            lamp.act(
                "c_1",
                14,
                &op(r#"{"id":14,"op":"say","text":"Build passed."}"#),
                0
            )
            .unwrap(),
            json!({"to": "voice"})
        );
        let asked = voice.join().unwrap();
        assert_eq!(
            asked,
            json!({"skill": "control", "text": "Build passed.", "expires_in_ms": 30000, "exact": true, "by": "c_1"})
        );
        for _ in 0..200 {
            if !told.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            told.lock().unwrap()[0],
            (
                "c_1".to_owned(),
                json!({"ev": "done", "re": 14, "how": "finished"})
            )
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #8180: a run's first finished say is kept on one line, at most
    /// [`SAID_FIRST_CHARS`] characters, for its end's `said_first`.
    #[test]
    fn a_runs_first_say_is_kept_on_one_line_capped() {
        assert_eq!(
            said_first("  The tide is\nlow at  six. "),
            "The tide is low at six."
        );
        let long = "é".repeat(SAID_FIRST_CHARS + 30);
        assert_eq!(said_first(&long).chars().count(), SAID_FIRST_CHARS);
        assert_eq!(said_first("short"), "short");
    }

    /// #8158: a `say` the voice said whole is counted for its client until
    /// taken, once; one dropped is not, nor the hum (a `sound`), so a skill
    /// run's `run` step is told only of the words it had said.
    #[test]
    fn a_say_said_whole_is_counted_for_its_client_until_taken() {
        let dir = dir("said");
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let told: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let sink = told.clone();
        let events: Events =
            Arc::new(move |client, event| sink.lock().unwrap().push((client.to_owned(), event)));
        let voice = std::thread::spawn(move || {
            for answer in [
                r#"{"outcome":"spoken"}"#,
                r#"{"outcome":"dropped","why":"expired"}"#,
                r#"{"outcome":"spoken"}"#,
            ] {
                let (stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                let mut out = &stream;
                writeln!(out, "{answer}").unwrap();
            }
        });
        let mut lamp = Lamp::new(Some(path), events);
        let wait_for = |n: usize| {
            for _ in 0..500 {
                if told.lock().unwrap().len() >= n {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("no done");
        };
        assert_eq!(lamp.said_take("c_9"), 0);
        lamp.act("c_9", 1, &op(r#"{"id":1,"op":"say","text":"One."}"#), 0)
            .unwrap();
        wait_for(1);
        lamp.act("c_9", 2, &op(r#"{"id":2,"op":"say","text":"Two."}"#), 0)
            .unwrap();
        wait_for(2);
        // The hum: said, but no say of the client's.
        lamp.act("c_9", 3, &op(r#"{"id":3,"op":"sound","name":"hum"}"#), 0)
            .unwrap();
        wait_for(3);
        voice.join().unwrap();
        assert_eq!(told.lock().unwrap()[2].1["how"], "finished");
        assert_eq!(lamp.said_take("c_8"), 0, "another client's none");
        // #8180: with the first finished say's words.
        assert_eq!(lamp.said_take_first("c_9"), (1, Some("One.".to_owned())));
        assert_eq!(lamp.said_take("c_9"), 0, "taken once");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A voice from before `by` refuses the field as no say request: the
    /// line is said again without it, and the computer's `done` is the
    /// second try's, not a refusal.
    #[test]
    fn a_voice_that_refuses_by_is_asked_again_without_it() {
        let dir = dir("say-older");
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let told: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let sink = told.clone();
        let events: Events =
            Arc::new(move |client, event| sink.lock().unwrap().push((client.to_owned(), event)));
        let voice = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for answer in [
                r#"{"outcome":"refused","why":"not a say request"}"#,
                r#"{"outcome":"spoken"}"#,
            ] {
                let (stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                asked.push(serde_json::from_str::<Value>(&line).unwrap());
                let mut out = &stream;
                writeln!(out, "{answer}").unwrap();
            }
            asked
        });
        let mut lamp = Lamp::new(Some(path), events);
        lamp.act(
            "c_1",
            14,
            &op(r#"{"id":14,"op":"say","text":"Build passed."}"#),
            0,
        )
        .unwrap();
        let asked = voice.join().unwrap();
        assert_eq!(asked[0]["by"], "c_1");
        assert!(asked[1].get("by").is_none(), "{:?}", asked[1]);
        assert_eq!(asked[1]["text"], "Build passed.");
        for _ in 0..200 {
            if !told.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            told.lock().unwrap()[0].1,
            json!({"ev": "done", "re": 14, "how": "finished"})
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #8386's stopgap: an installed app's exact `say` names the app, as its
    /// socket named it, to the voice; a voice from before is asked again
    /// with none of `by`, `app` and `app_name`; the next request, not an
    /// app's, names none.
    #[test]
    fn an_apps_say_names_the_app_and_a_voice_from_before_is_asked_without() {
        let dir = dir("say-app");
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let voice = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for answer in [
                r#"{"outcome":"refused","why":"not a say request"}"#,
                r#"{"outcome":"spoken"}"#,
                r#"{"outcome":"spoken"}"#,
            ] {
                let (stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                asked.push(serde_json::from_str::<Value>(&line).unwrap());
                let mut out = &stream;
                writeln!(out, "{answer}").unwrap();
            }
            asked
        });
        let mut lamp = Lamp::new(Some(path), quiet());
        lamp.asking_app(Some(("gym-coach", "Gym Coach")));
        lamp.act(
            "coach",
            1,
            &op(r#"{"id":1,"op":"say","text":"Trained before?"}"#),
            0,
        )
        .unwrap();
        // The retry's, before the next say, so the voice reads them in turn.
        for _ in 0..200 {
            if lamp.says.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        lamp.asking_app(None);
        lamp.act("c_1", 2, &op(r#"{"id":2,"op":"say","text":"Hi."}"#), 0)
            .unwrap();
        let asked = voice.join().unwrap();
        assert_eq!(
            (&asked[0]["by"], &asked[0]["app"], &asked[0]["app_name"]),
            (&json!("coach"), &json!("gym-coach"), &json!("Gym Coach"))
        );
        for field in ["by", "app", "app_name"] {
            assert!(asked[1].get(field).is_none(), "{field}: {:?}", asked[1]);
            assert!(
                field == "by" || asked[2].get(field).is_none(),
                "{field}: {:?}",
                asked[2]
            );
        }
        assert_eq!(asked[1]["text"], "Trained before?");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A client's `stop` cancels its own say on the connection that asked
    /// it, and its `done` is dropped with the voice's why; another client's
    /// say on the same voice is untouched and still answered.
    #[test]
    fn a_stop_cancels_the_clients_own_say_and_no_other() {
        let dir = dir("say-stop");
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let told: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let sink = told.clone();
        let events: Events =
            Arc::new(move |client, event| sink.lock().unwrap().push((client.to_owned(), event)));
        let mut lamp = Lamp::new(Some(path), events);
        lamp.act("c_1", 1, &op(r#"{"id":1,"op":"say","text":"Mine."}"#), 0)
            .unwrap();
        lamp.act("c_2", 2, &op(r#"{"id":2,"op":"say","text":"Theirs."}"#), 0)
            .unwrap();
        // The voice's side: each connection by its words.
        let mut by_text = HashMap::new();
        for _ in 0..2 {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let asked: Value = serde_json::from_str(&line).unwrap();
            by_text.insert(asked["text"].as_str().unwrap().to_owned(), (stream, reader));
        }
        // Both kept with their connections before the stop.
        for _ in 0..200 {
            let kept = lamp
                .says
                .lock()
                .unwrap()
                .values()
                .flat_map(HashMap::values)
                .flatten()
                .count();
            if kept == 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        lamp.stop("c_1", 0);
        let (mine, mine_reader) = by_text.get_mut("Mine.").unwrap();
        let mut line = String::new();
        mine_reader.read_line(&mut line).unwrap();
        assert_eq!(line.trim_end(), SAY_CANCEL);
        writeln!(
            mine,
            r#"{{"outcome":"dropped","why":"{STOPPED_BY_ASKER}"}}"#
        )
        .unwrap();
        // Theirs hears nothing from c_1's stop.
        let (theirs, theirs_reader) = by_text.get_mut("Theirs.").unwrap();
        theirs
            .set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        let mut line = String::new();
        assert!(theirs_reader.read_line(&mut line).is_err(), "{line}");
        writeln!(theirs, r#"{{"outcome":"spoken"}}"#).unwrap();
        for _ in 0..200 {
            if told.lock().unwrap().len() == 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut told = told.lock().unwrap().clone();
        told.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            told,
            vec![
                (
                    "c_1".to_owned(),
                    json!({"ev": "done", "re": 1, "how": "dropped",
                        "why": format!("dropped: {STOPPED_BY_ASKER}")})
                ),
                (
                    "c_2".to_owned(),
                    json!({"ev": "done", "re": 2, "how": "finished"})
                ),
            ]
        );
        // Answered, neither is kept for a later stop.
        assert!(lamp.says.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `look` at `hand` follows it through the lease socket's hold; any
    /// other look taken, or its own client's `stop`, ends that; a refused
    /// look doesn't (Nine's P3 on #4375).
    #[test]
    fn a_look_at_the_hand_follows_it_until_another_look_or_a_stop() {
        let at_hand = op(r#"{"id":1,"op":"look","at":"hand"}"#);
        let mut lamp = Lamp::new(None, quiet());
        let error = lamp.act("c_1", 1, &at_hand, 0).unwrap_err();
        assert!(error.why.contains("lease socket"), "{}", error.why);
        let follow = crate::body_lease::Follower::default();
        let following = || follow.lock().unwrap().clone();
        let mut lamp = Lamp::new(None, quiet()).following(follow.clone());
        assert_eq!(
            lamp.act("c_1", 1, &at_hand, 0).unwrap(),
            json!({"to": "body", "follow": "hand"})
        );
        assert_eq!(following().as_deref(), Some("c_1"));
        // Refused looks leave it: one out of this release, and one with no
        // lease socket to take it.
        let face = op(r#"{"id":2,"op":"look","at":"face"}"#);
        assert!(lamp.act("c_1", 2, &face, 0).is_err());
        let ahead = op(r#"{"id":2,"op":"look","at":"ahead"}"#);
        assert!(lamp.act("c_1", 2, &ahead, 0).is_err());
        assert_eq!(following().as_deref(), Some("c_1"), "a refused look");
        let (looks, _looked) = tokio::sync::mpsc::unbounded_channel();
        let mut lamp = Lamp::new(None, quiet())
            .following(follow.clone())
            .looking(looks);
        lamp.act("c_1", 2, &at_hand, 0).unwrap();
        assert_eq!(
            lamp.act("c_1", 2, &ahead, 0).unwrap(),
            json!({"to": "body"})
        );
        assert_eq!(following(), None, "another look taken ends it");
        lamp.act("c_1", 3, &at_hand, 0).unwrap();
        lamp.stop("c_2", 0);
        assert_eq!(following().as_deref(), Some("c_1"), "another client's stop");
        lamp.stop("c_1", 0);
        assert_eq!(following(), None);
    }

    /// `look` goes to the door's hold of the body's lease, as a line the
    /// body reads, with who asked and the request it answers.
    #[test]
    fn a_look_goes_on_the_bodys_lease_as_its_line() {
        let (looks, mut looked) = tokio::sync::mpsc::unbounded_channel();
        let mut lamp = Lamp::new(None, quiet()).looking(looks);
        assert_eq!(
            lamp.act(
                "c_1",
                10,
                &op(r#"{"id":10,"op":"look","at":{"yaw":-10,"pitch":5}}"#),
                0
            )
            .unwrap(),
            json!({"to": "body"})
        );
        let look = looked.try_recv().unwrap();
        assert_eq!((look.client.as_str(), look.re), ("c_1", 10));
        assert_eq!(
            serde_json::from_str::<Value>(&look.line).unwrap(),
            json!({"look": {"yaw": -10.0, "pitch": 5.0}})
        );
        lamp.act("c_1", 11, &op(r#"{"id":11,"op":"look","at":"ahead"}"#), 0)
            .unwrap();
        assert_eq!(looked.try_recv().unwrap().line, r#"{"look":"ahead"}"#);
        // A face: the body's own line, for it to turn once toward the face
        // the eyes last showed (row 34); a name is out of this release.
        lamp.act("c_1", 12, &op(r#"{"id":12,"op":"look","at":"face"}"#), 0)
            .unwrap();
        assert_eq!(looked.try_recv().unwrap().line, r#"{"look":"face"}"#);
        let error = lamp
            .act("c_1", 13, &op(r#"{"id":13,"op":"look","at":"name"}"#), 0)
            .unwrap_err();
        assert_eq!(error.why, NOT_IN_THIS_RELEASE);
        assert!(looked.try_recv().is_err(), "nothing sent for a name");
    }

    /// `sound` is the lamp's own short hum: the voice's built-in cue on the
    /// say socket, with say's gates and outcome (in this release, #3504).
    #[test]
    fn a_sound_is_the_voices_own_hum_and_its_outcome_comes_as_done() {
        let dir = dir("sound");
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let told: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let sink = told.clone();
        let events: Events =
            Arc::new(move |client, event| sink.lock().unwrap().push((client.to_owned(), event)));
        let voice = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            let mut out = &stream;
            writeln!(out, r#"{{"event":"begun","at_us":5}}"#).unwrap();
            writeln!(out, r#"{{"outcome":"spoken"}}"#).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        });
        let mut lamp = Lamp::new(Some(path), events);
        assert_eq!(
            lamp.act("c_1", 14, &op(r#"{"id":14,"op":"sound","name":"hum"}"#), 0)
                .unwrap(),
            json!({"to": "voice"})
        );
        let asked = voice.join().unwrap();
        assert_eq!(
            asked,
            json!({"skill": "control", "cue": "hum", "expires_in_ms": 30000})
        );
        for _ in 0..200 {
            if !told.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            told.lock().unwrap()[0],
            (
                "c_1".to_owned(),
                json!({"ev": "done", "re": 14, "how": "finished"})
            )
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A computer's own clip, by name: its path in the clips folder sent to
    /// the voice as `clip`, never one of another computer's; one not kept,
    /// or on a lamp keeping none, is refused with why and nothing is sent.
    #[test]
    fn a_clip_is_sent_to_the_voice_by_its_path_in_the_computers_folder() {
        let dir = dir("clip");
        let clips = dir.join("sounds");
        std::fs::create_dir_all(clips.join("c_1")).unwrap();
        std::fs::write(clips.join("c_1").join("chime.wav"), b"RIFF").unwrap();
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let events: Events = Arc::new(|_, _| {});
        let voice = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            writeln!(&stream, r#"{{"outcome":"spoken"}}"#).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        });
        let mut none = Lamp::new(Some(path.clone()), events.clone());
        assert_eq!(
            none.act("c_1", 1, &op(r#"{"id":1,"op":"sound","name":"chime"}"#), 0)
                .unwrap_err()
                .why,
            crate::session::SOUNDS_OFF
        );
        let mut lamp = Lamp::new(Some(path), events).with_clips(clips.clone());
        assert!(
            lamp.act("c_2", 1, &op(r#"{"id":1,"op":"sound","name":"chime"}"#), 0)
                .unwrap_err()
                .why
                .starts_with("no clip named chime")
        );
        assert_eq!(
            lamp.act("c_1", 2, &op(r#"{"id":2,"op":"sound","name":"chime"}"#), 0)
                .unwrap(),
            json!({"to": "voice"})
        );
        assert_eq!(
            voice.join().unwrap(),
            json!({
                "skill": "control",
                "clip": clips.join("c_1").join("chime.wav"),
                "expires_in_ms": 30000,
            })
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `joints`' yaw and pitch go as the holder's look (the same degrees
    /// from home); a joint not named stays where `get` `body` says it is;
    /// roll and the arm go as the holder's pose, and one naming both sends
    /// both lines under one join.
    #[test]
    fn joints_yaw_and_pitch_go_as_the_holders_look() {
        let (looks, mut looked) = tokio::sync::mpsc::unbounded_channel();
        let watch = Arc::new(std::sync::Mutex::new(crate::watch::Watch::new()));
        let mut lamp = Lamp::new(None, quiet())
            .watching(watch.clone())
            .looking(looks);
        let joints = |frame: &str| op(frame);
        lamp.act(
            "c_1",
            12,
            &joints(r#"{"id":12,"op":"joints","lease":"l_1","targets":{"yaw":-10,"pitch":5},"within_ms":300}"#),
            0,
        )
        .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&looked.try_recv().unwrap().line).unwrap(),
            json!({"look": {"yaw": -10.0, "pitch": 5.0, "from": "home"}})
        );
        // Only yaw, before the body has said where it is: refused.
        let error = lamp
            .act(
                "c_1",
                13,
                &joints(
                    r#"{"id":13,"op":"joints","lease":"l_1","targets":{"yaw":4},"within_ms":300}"#,
                ),
                0,
            )
            .unwrap_err();
        assert!(error.why.contains("name both"), "{}", error.why);
        // Once it has: the pitch stays where it is.
        {
            let mut watch = watch.lock().unwrap();
            let limits = json!({"joints": [{"name": "head_pitch", "min": 1955, "max": 2015, "home": 2000}, {"name": "base_yaw", "min": 1975, "max": 2055, "home": 2015}], "speed": 50.0, "acceleration": 400.0, "heat_stop": 69, "stands": false});
            watch.take("body/limits", &limits, 0);
            let tau = std::f64::consts::TAU;
            let radians = |counts: f64| (counts - 2_048.0) * tau / 4_096.0;
            let joints = json!({"name": ["base_yaw", "head_pitch"], "position": [radians(2_015.0), radians(1_966.0)]});
            watch.take("body/joint_states", &joints, 0);
        }
        lamp.act(
            "c_1",
            14,
            &joints(r#"{"id":14,"op":"joints","lease":"l_1","targets":{"yaw":4},"within_ms":300}"#),
            0,
        )
        .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&looked.try_recv().unwrap().line).unwrap(),
            json!({"look": {"yaw": 4.0, "pitch": 3.0, "from": "home"}})
        );
        // Only the arm: one pose line, no look, no join.
        lamp.act(
            "c_1",
            15,
            &joints(r#"{"id":15,"op":"joints","lease":"l_1","targets":{"roll":3,"shoulder":10},"within_ms":300}"#),
            0,
        )
        .unwrap();
        let pose = looked.try_recv().unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&pose.line).unwrap(),
            json!({"pose": {"roll": 3.0, "shoulder": 10.0}})
        );
        assert!(pose.join.is_none() && looked.try_recv().is_err());
        // The head and the elbow: a look and a pose, sharing one join.
        lamp.act(
            "c_1",
            17,
            &joints(r#"{"id":17,"op":"joints","lease":"l_1","targets":{"yaw":2,"pitch":1,"elbow":-5},"within_ms":300}"#),
            0,
        )
        .unwrap();
        let (look, pose) = (looked.try_recv().unwrap(), looked.try_recv().unwrap());
        assert_eq!(
            serde_json::from_str::<Value>(&look.line).unwrap(),
            json!({"look": {"yaw": 2.0, "pitch": 1.0, "from": "home"}})
        );
        assert_eq!(
            serde_json::from_str::<Value>(&pose.line).unwrap(),
            json!({"pose": {"elbow": -5.0}})
        );
        assert!(
            look.join
                .is_some_and(|join| pose.join.is_some_and(|other| Arc::ptr_eq(&join, &other)))
        );
        // The body not heard for 15 s (stopped or restarted): the unnamed
        // pitch is refused, never sent from where the head was before.
        watch.lock().unwrap().lapse(crate::watch::READING_STALE_US);
        let error = lamp
            .act(
                "c_1",
                16,
                &joints(
                    r#"{"id":16,"op":"joints","lease":"l_1","targets":{"yaw":4},"within_ms":300}"#,
                ),
                0,
            )
            .unwrap_err();
        assert!(error.why.contains("name both"), "{}", error.why);
        assert!(looked.try_recv().is_err(), "nothing sent");
        // Both named still go.
        lamp.act(
            "c_1",
            17,
            &joints(r#"{"id":17,"op":"joints","lease":"l_1","targets":{"yaw":4,"pitch":2},"within_ms":300}"#),
            0,
        )
        .unwrap();
        assert!(looked.try_recv().is_ok());
    }

    #[test]
    fn what_is_not_routed_yet_says_what_it_waits_for() {
        let mut lamp = Lamp::new(None, quiet());
        for (frame, waits) in [
            (
                r#"{"id":1,"op":"look","at":"ahead"}"#,
                "lease socket is not on",
            ),
            (r#"{"id":1,"op":"look","at":"name"}"#, NOT_IN_THIS_RELEASE),
            (r#"{"id":1,"op":"play","name":"wave"}"#, "recorded moves"),
        ] {
            let error = lamp.act("c_1", 1, &op(frame), 0).unwrap_err();
            assert!(error.why.contains(waits), "{frame}: {}", error.why);
        }
        let error = lamp
            .act("c_1", 1, &op(r#"{"id":1,"op":"gesture","name":"nod"}"#), 0)
            .unwrap_err();
        assert!(error.why.contains("not reachable"), "{}", error.why);
        assert_eq!(
            outcome(BufReader::new(
                &b"{\"event\":\"begun\"}\n{\"outcome\":\"dropped\",\"why\":\"someone spoke\"}\n"[..]
            )),
            ("dropped", Some("dropped: someone spoke".to_owned()))
        );
        // The voice's words in the protocol's (the P2s on #3805).
        for (line, how, why) in [
            (r#"{"outcome":"spoken"}"#, "finished", None),
            (r#"{"outcome":"expired"}"#, "dropped", Some("expired")),
            (
                r#"{"outcome":"refused","why":"private"}"#,
                "dropped",
                Some("refused: private"),
            ),
            ("", "dropped", Some("the voice gave no outcome")),
            // A computer's turn ended by the person beginning to talk with
            // the lamp in its window: cut short, the person wins.
            (
                r#"{"outcome":"dropped","why":"the person is talking"}"#,
                "cut_short",
                Some("the person is talking"),
            ),
            // Its answer cut by its own computer's turn.end.
            (
                r#"{"outcome":"dropped","why":"ended by this computer"}"#,
                "cut_short",
                Some("ended by this computer"),
            ),
        ] {
            assert_eq!(
                outcome(BufReader::new(line.as_bytes())),
                (how, why.map(str::to_owned)),
                "{line}"
            );
        }
    }

    /// A voice that can't be reached is a `done` dropped, off the door's
    /// lock: the reply comes at once.
    #[test]
    fn a_say_the_voice_cannot_take_is_done_dropped() {
        let dir = dir("say-gone");
        let told: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let sink = told.clone();
        let events: Events =
            Arc::new(move |client, event| sink.lock().unwrap().push((client.to_owned(), event)));
        let mut lamp = Lamp::new(Some(dir.join("none.sock")), events);
        let said = lamp.act("c_1", 3, &op(r#"{"id":3,"op":"say","text":"Hi."}"#), 0);
        assert_eq!(said.unwrap(), json!({"to": "voice"}));
        for _ in 0..200 {
            if !told.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let (client, done) = told.lock().unwrap()[0].clone();
        assert_eq!(client, "c_1");
        assert_eq!(done["how"], "dropped");
        assert!(
            done["why"].as_str().unwrap().contains("did not take"),
            "{done}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Events kept as the door would send them, by client.
    type Told = Arc<Mutex<Vec<(String, Value)>>>;

    fn kept() -> (Events, Told) {
        let told: Told = Arc::default();
        let sink = told.clone();
        let events: Events =
            Arc::new(move |client, event| sink.lock().unwrap().push((client.to_owned(), event)));
        (events, told)
    }

    fn until_told(told: &Told, count: usize) {
        for _ in 0..300 {
            if told.lock().unwrap().len() >= count {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("told {:?}", told.lock().unwrap());
    }

    /// A connection to the fake voice and its one line read.
    fn accepted(listener: &std::os::unix::net::UnixListener) -> (UnixStream, Value) {
        let (stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        (stream, serde_json::from_str(&line).unwrap())
    }

    /// Nobody connected to the fake voice.
    fn untouched(listener: &std::os::unix::net::UnixListener) {
        listener.set_nonblocking(true).unwrap();
        assert_eq!(
            listener.accept().map(|_| ()).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        listener.set_nonblocking(false).unwrap();
    }

    fn say(stream: &UnixStream, line: &str) {
        let mut out = stream;
        writeln!(out, "{line}").unwrap();
    }

    fn now(reply: Result<Reply, Error>) -> Value {
        match reply.unwrap() {
            Reply::Now(with) => with,
            Reply::Later(_) => panic!("a reply now was wanted"),
        }
    }

    /// The part's wait, on a thread as the door runs it.
    fn later(reply: Result<Reply, Error>) -> std::thread::JoinHandle<Result<Value, Error>> {
        match reply.unwrap() {
            Reply::Later(run) => std::thread::spawn(run),
            Reply::Now(with) => panic!("a reply later was wanted, not {with}"),
        }
    }

    /// docs/control.md, "Turns and listening": a turn goes to the voice as
    /// its `turn` line, prompt as `text`; its id from `begun` is kept for its
    /// computer alone, so `turn.end` names it and another computer's end is
    /// refused without asking the voice; the outcome is the start's `done`.
    #[test]
    fn a_turn_is_asked_of_the_voice_and_only_its_computer_ends_it() {
        let dir = dir("turn");
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let (events, told) = kept();
        let mut lamp = Lamp::new(Some(path), events);
        let end = op(r#"{"id":4,"op":"turn.end"}"#);
        // No turn of its own: refused, the voice not asked.
        let refused = lamp.reply("c_1", 4, &end, 0).unwrap_err();
        assert_eq!(
            (refused.code, refused.why.as_str()),
            (ErrorCode::Busy, NOT_THIS_TURN)
        );
        let start = op(r#"{"id":3,"op":"turn.start","prompt":"Shall we go over today's list?"}"#);
        assert_eq!(
            lamp.act("c_1", 3, &start, 0).unwrap(),
            json!({"to": "voice"})
        );
        let (turn, line) = accepted(&listener);
        assert_eq!(
            line,
            json!({"skill": "control", "turn": "start", "text": "Shall we go over today's list?", "expires_in_ms": 30000})
        );
        // Asked and not begun: no id to end it by yet.
        let early = lamp.reply("c_1", 4, &end, 0).unwrap_err();
        assert_eq!(early.code, ErrorCode::Busy);
        assert_eq!(early.why, "this computer's turn has not begun yet");
        say(&turn, r#"{"event":"begun","at_us":5,"id":7}"#);
        for _ in 0..300 {
            if begun_id(&lamp, "c_1") == Some(7) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        // Another computer's end: refused, the voice not asked.
        let other = lamp.reply("c_2", 9, &end, 0).unwrap_err();
        assert_eq!(
            (other.code, other.why.as_str()),
            (ErrorCode::Busy, NOT_THIS_TURN)
        );
        untouched(&listener);
        let ending = later(lamp.reply("c_1", 4, &end, 0));
        let (asked, line) = accepted(&listener);
        assert_eq!(line, json!({"skill": "control", "turn": "end", "id": 7}));
        say(&asked, r#"{"outcome":"ended"}"#);
        assert_eq!(
            ending.join().unwrap().unwrap(),
            json!({"turn": "ended", "started": 3})
        );
        say(
            &turn,
            r#"{"outcome":"dropped","why":"ended by the computer"}"#,
        );
        until_told(&told, 1);
        assert_eq!(
            told.lock().unwrap()[0],
            (
                "c_1".to_owned(),
                json!({"ev": "done", "re": 3, "how": "dropped", "why": "dropped: ended by the computer"})
            )
        );
        // Ended by its end, the turn is no longer its to end.
        let after = lamp.reply("c_1", 5, &end, 0).unwrap_err();
        assert_eq!(after.why, NOT_THIS_TURN);
        // Without a prompt, no text; spoken is finished.
        lamp.act("c_1", 6, &op(r#"{"id":6,"op":"turn.start"}"#), 0)
            .unwrap();
        let (turn, line) = accepted(&listener);
        assert_eq!(
            line,
            json!({"skill": "control", "turn": "start", "expires_in_ms": 30000})
        );
        say(&turn, r#"{"event":"begun","at_us":5,"id":8}"#);
        say(&turn, r#"{"outcome":"spoken"}"#);
        until_told(&told, 2);
        assert_eq!(
            told.lock().unwrap()[1].1,
            json!({"ev": "done", "re": 6, "how": "finished"})
        );
        // A voice from before turns refuses the field: said so.
        lamp.act("c_1", 7, &op(r#"{"id":7,"op":"turn.start"}"#), 0)
            .unwrap();
        let (turn, _) = accepted(&listener);
        say(&turn, r#"{"outcome":"refused","why":"not a say request"}"#);
        until_told(&told, 3);
        assert_eq!(
            told.lock().unwrap()[2].1,
            json!({"ev": "done", "re": 7, "how": "dropped", "why": format!("refused: {NO_TURNS}")})
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn begun_id(lamp: &Lamp, client: &str) -> Option<u64> {
        lamp.voice
            .lock()
            .unwrap()
            .begun
            .get(client)
            .map(|begun| begun.id)
    }

    fn until_begun(lamp: &Lamp, client: &str, id: u64) {
        for _ in 0..300 {
            if begun_id(lamp, client) == Some(id) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{client}'s turn {id} never begun");
    }

    /// lamp-75c9, 3 Nov 19:27: a computer's next turn.start, sent while its
    /// earlier turn's conversation went on, names that turn as `after`; the
    /// voice refusing it kept no id, so the computer's turn.end was refused
    /// "not this computer's turn" with its conversation still going on. A
    /// start refused before its `begun` leaves the earlier id, which its
    /// outcome never clears; a start begun replaces it.
    #[test]
    fn a_later_start_names_the_earlier_turn_and_only_its_begun_replaces_it() {
        let dir = dir("turn-after");
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let (events, told) = kept();
        let mut lamp = Lamp::new(Some(path), events);
        let start = |re: u64| op(&format!(r#"{{"id":{re},"op":"turn.start"}}"#));
        // The first turn: no earlier one to name.
        lamp.act("c_1", 3, &start(3), 0).unwrap();
        let (first, line) = accepted(&listener);
        assert_eq!(
            line,
            json!({"skill": "control", "turn": "start", "expires_in_ms": 30000})
        );
        say(&first, r#"{"event":"begun","at_us":5,"id":7}"#);
        until_begun(&lamp, "c_1", 7);
        // Answered: its conversation may go on, so its id stays.
        say(&first, r#"{"outcome":"spoken"}"#);
        until_told(&told, 1);
        assert_eq!(begun_id(&lamp, "c_1"), Some(7));
        // The next start names it; another computer's names nothing.
        lamp.act("c_1", 4, &start(4), 0).unwrap();
        let (second, line) = accepted(&listener);
        assert_eq!(
            line,
            json!({"skill": "control", "turn": "start", "expires_in_ms": 30000, "after": 7})
        );
        lamp.act("c_2", 4, &start(4), 0).unwrap();
        let (other, line) = accepted(&listener);
        assert!(line.get("after").is_none(), "{line}");
        say(
            &other,
            r#"{"outcome":"refused","why":"a conversation is going on"}"#,
        );
        // Refused before its begun: the earlier id stays.
        say(
            &second,
            r#"{"outcome":"refused","why":"a conversation is going on"}"#,
        );
        until_told(&told, 3);
        assert_eq!(begun_id(&lamp, "c_1"), Some(7));
        // So its end still ends the earlier turn's conversation.
        let end = op(r#"{"id":5,"op":"turn.end"}"#);
        let ending = later(lamp.reply("c_1", 5, &end, 0));
        let (asked, line) = accepted(&listener);
        assert_eq!(line, json!({"skill": "control", "turn": "end", "id": 7}));
        say(&asked, r#"{"outcome":"ended"}"#);
        assert_eq!(
            ending.join().unwrap().unwrap(),
            json!({"turn": "ended", "started": 3})
        );
        // Used: forgotten.
        assert_eq!(begun_id(&lamp, "c_1"), None);
        // A start begun replaces the earlier id, whatever its outcome.
        lamp.act("c_1", 6, &start(6), 0).unwrap();
        let (third, _) = accepted(&listener);
        say(&third, r#"{"event":"begun","at_us":5,"id":9}"#);
        until_begun(&lamp, "c_1", 9);
        say(&third, r#"{"outcome":"spoken"}"#);
        until_told(&told, 4);
        lamp.act("c_1", 7, &start(7), 0).unwrap();
        let (fourth, line) = accepted(&listener);
        assert_eq!(line["after"], json!(9));
        say(&fourth, r#"{"event":"begun","at_us":6,"id":10}"#);
        until_begun(&lamp, "c_1", 10);
        // An end names the newest; the voice saying it is no turn of this
        // computer's forgets it too.
        let ending = later(lamp.reply("c_1", 8, &end, 0));
        let (asked, line) = accepted(&listener);
        assert_eq!(line, json!({"skill": "control", "turn": "end", "id": 10}));
        say(
            &asked,
            r#"{"outcome":"refused","why":"not this computer's turn"}"#,
        );
        let refused = ending.join().unwrap().unwrap_err();
        assert_eq!(
            (refused.code, refused.why.as_str()),
            (ErrorCode::Busy, NOT_THIS_TURN)
        );
        assert_eq!(begun_id(&lamp, "c_1"), None);
        say(&fourth, r#"{"outcome":"spoken"}"#);
        until_told(&told, 5);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The voice's refusals of an end or a mute, in the protocol's words.
    #[test]
    fn the_voices_refusals_are_the_protocols() {
        let refused = |why: &str| json!({"outcome": "refused", "why": why});
        let busy = refusal_of(&refused(NOT_THIS_TURN), NO_TURNS);
        assert_eq!(
            (busy.code, busy.why.as_str()),
            (ErrorCode::Busy, NOT_THIS_TURN)
        );
        let older = refusal_of(&refused("not a say request"), NO_TURNS);
        assert_eq!(
            (older.code, older.why.as_str()),
            (ErrorCode::Refused, NO_TURNS)
        );
        let older = refusal_of(&refused("not a say request"), NO_MUTE);
        assert_eq!(older.why, NO_MUTE);
        let muted = refusal_of(&refused("the lamp is muted"), NO_TURNS);
        assert_eq!(
            (muted.code, muted.why.as_str()),
            (ErrorCode::Refused, "the lamp is muted")
        );
        assert_eq!(
            refusal_of(&json!({"outcome": "expired"}), NO_TURNS).why,
            "expired"
        );
    }

    /// docs/control.md, "Turns and listening": a computer's mute is one say
    /// socket connection held for it, `listen: false` on it; `true` is said
    /// on that same connection and it closes; the computer gone closes it
    /// (a `stop` doesn't); a hand on the head lifting it is the computer's
    /// `done`; an older voice's refusal is said as that.
    #[test]
    fn a_computers_mute_is_one_held_connection_let_go_as_it_goes() {
        let dir = dir("mute");
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let (events, told) = kept();
        let mut lamp = Lamp::new(Some(path), events);
        let off = op(r#"{"id":5,"op":"listen.set","on":false}"#);
        let on = op(r#"{"id":6,"op":"listen.set","on":true}"#);
        let closed = |stream: &UnixStream| {
            let mut rest = String::new();
            BufReader::new(stream).read_line(&mut rest).unwrap() == 0
        };
        // Nothing held: said so, the voice not asked.
        assert_eq!(
            now(lamp.reply("c_1", 6, &on, 0)),
            json!({"mute": "nothing_held"})
        );
        untouched(&listener);
        let taking = later(lamp.reply("c_1", 5, &off, 0));
        let (held, line) = accepted(&listener);
        assert_eq!(line, json!({"skill": "control", "listen": false}));
        // While the voice takes it, another is busy.
        let busy = lamp.reply("c_1", 6, &on, 0).unwrap_err();
        assert_eq!(
            (busy.code, busy.why.as_str()),
            (ErrorCode::Busy, MUTE_BEING_TAKEN)
        );
        say(&held, r#"{"outcome":"muted"}"#);
        assert_eq!(taking.join().unwrap().unwrap(), json!({"mute": "held"}));
        // Again while held: nothing new.
        assert_eq!(now(lamp.reply("c_1", 7, &off, 0)), json!({"mute": "held"}));
        untouched(&listener);
        // Lifted on its own connection, which then closes.
        assert_eq!(now(lamp.reply("c_1", 6, &on, 0)), json!({"mute": "lifted"}));
        let mut line = String::new();
        BufReader::new(&held).read_line(&mut line).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap(),
            json!({"skill": "control", "listen": true})
        );
        assert!(closed(&held));

        // Held again; a stop leaves it, the computer gone closes it.
        let taking = later(lamp.reply("c_1", 8, &off, 0));
        let (held, _) = accepted(&listener);
        say(&held, r#"{"outcome":"muted"}"#);
        taking.join().unwrap().unwrap();
        lamp.stop("c_1", 0);
        held.set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        let mut nothing = String::new();
        assert!(BufReader::new(&held).read_line(&mut nothing).is_err());
        held.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        lamp.gone("c_1", 0);
        assert!(closed(&held));
        assert_eq!(
            now(lamp.reply("c_1", 6, &on, 0)),
            json!({"mute": "nothing_held"})
        );

        // Gone while the voice takes it: let go as soon as it's taken.
        let taking = later(lamp.reply("c_1", 9, &off, 0));
        let (held, _) = accepted(&listener);
        lamp.gone("c_1", 0);
        say(&held, r#"{"outcome":"muted"}"#);
        assert_eq!(taking.join().unwrap().unwrap_err().code, ErrorCode::Refused);
        assert!(closed(&held));

        // A hand on the head lifts it: the computer is told, it's forgotten.
        let taking = later(lamp.reply("c_1", 10, &off, 0));
        let (held, _) = accepted(&listener);
        say(&held, r#"{"outcome":"muted"}"#);
        taking.join().unwrap().unwrap();
        say(&held, r#"{"outcome":"lifted","why":"a hand on the head"}"#);
        drop(held);
        until_told(&told, 1);
        assert_eq!(
            told.lock().unwrap()[0],
            (
                "c_1".to_owned(),
                json!({"ev": "done", "re": 10, "how": "cut_short", "why": "a hand on the head"})
            )
        );
        assert_eq!(
            now(lamp.reply("c_1", 6, &on, 0)),
            json!({"mute": "nothing_held"})
        );

        // A voice from before a computer's mute.
        let taking = later(lamp.reply("c_1", 11, &off, 0));
        let (held, _) = accepted(&listener);
        say(&held, r#"{"outcome":"refused","why":"not a say request"}"#);
        let older = taking.join().unwrap().unwrap_err();
        assert_eq!(
            (older.code, older.why.as_str()),
            (ErrorCode::Refused, NO_MUTE)
        );
        assert_eq!(
            now(lamp.reply("c_1", 6, &on, 0)),
            json!({"mute": "nothing_held"})
        );
        assert_eq!(told.lock().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A mute held on a fresh connection to a fake voice.
    fn held_mute(
        dir: &std::path::Path,
    ) -> (Lamp, Told, std::os::unix::net::UnixListener, UnixStream) {
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let (events, told) = kept();
        let mut lamp = Lamp::new(Some(path), events);
        let off = op(r#"{"id":5,"op":"listen.set","on":false}"#);
        let taking = later(lamp.reply("c_1", 5, &off, 0));
        let (held, line) = accepted(&listener);
        assert_eq!(line, json!({"skill": "control", "listen": false}));
        say(&held, r#"{"outcome":"muted"}"#);
        assert_eq!(taking.join().unwrap().unwrap(), json!({"mute": "held"}));
        (lamp, told, listener, held)
    }

    #[test]
    fn a_dropped_connection_ends_the_mute() {
        let here = dir("mute-drop");
        let (_lamp, told, listener, held) = held_mute(&here);
        drop(held);
        until_told(&told, 1);
        assert_eq!(told.lock().unwrap()[0].1["how"], "cut_short");
        untouched(&listener);
        let _ = std::fs::remove_dir_all(&here);
    }

    #[test]
    fn a_hands_lift_ends_the_mute() {
        let here = dir("mute-hand");
        let (_lamp, told, listener, held) = held_mute(&here);
        say(&held, r#"{"outcome":"lifted","why":"a hand on the head"}"#);
        drop(held);
        until_told(&told, 1);
        assert_eq!(
            told.lock().unwrap()[0].1,
            json!({"ev": "done", "re": 5, "how": "cut_short", "why": "a hand on the head"})
        );
        std::thread::sleep(Duration::from_millis(400));
        untouched(&listener);
        let _ = std::fs::remove_dir_all(&here);
    }

    /// docs/control.md, "Turns and listening": a computer gone (its last
    /// connection, a revoke) with a `turn.start` still waiting for the
    /// voice has that start's connection shut at once, so the voice drops
    /// it and gives no cue; another computer's waiting start, and a begun
    /// turn of the computer's, are left as they were.
    #[test]
    fn a_waiting_turn_start_is_shut_when_its_computer_goes() {
        let dir = dir("turn-gone");
        let path = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let (events, _told) = kept();
        let mut lamp = Lamp::new(Some(path), events);
        let start = op(r#"{"id":3,"op":"turn.start"}"#);
        let open_for = |stream: &UnixStream, within: Duration| {
            stream.set_read_timeout(Some(within)).unwrap();
            let mut rest = String::new();
            let read = BufReader::new(stream).read_line(&mut rest);
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            read.is_err()
        };
        lamp.act("c_1", 3, &start, 0).unwrap();
        let (going, _) = accepted(&listener);
        lamp.act("c_2", 3, &start, 0).unwrap();
        let (staying, _) = accepted(&listener);
        // Let the door's threads keep both connections.
        std::thread::sleep(Duration::from_millis(50));
        let asked = std::time::Instant::now();
        lamp.gone("c_1", 0);
        let mut rest = String::new();
        assert_eq!(BufReader::new(&going).read_line(&mut rest).unwrap(), 0);
        assert!(
            asked.elapsed() < Duration::from_secs(1),
            "{:?}",
            asked.elapsed()
        );
        assert!(open_for(&staying, Duration::from_millis(200)));
        // Begun, c_2's turn is no longer waiting: its going leaves it.
        say(&staying, r#"{"event":"begun","at_us":5,"id":7}"#);
        for _ in 0..300 {
            if begun_id(&lamp, "c_2") == Some(7) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(begun_id(&lamp, "c_2"), Some(7));
        lamp.gone("c_2", 0);
        assert!(open_for(&staying, Duration::from_millis(200)));
        say(&staying, r#"{"outcome":"spoken"}"#);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
