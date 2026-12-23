//! What a look saw, in words (`eyes/saw`, contract 0.66; the PM's 13:07 on #12464).
//!
//! The stream (`pai-thought`) asks the body to look: down at a page, up at the ceiling, around
//! the room. It never sees a frame (`pai-thought.service` keeps `camera/image`'s folder out of
//! its reach), and the eyes' own reads give it face boxes alone. So here, in `pai-eyes saw`, run
//! by its own unit (`pai-eyes-saw.service`), never in the process that holds the camera: it has
//! the relay's key, and the camera's process does not (Reviewer 1 on #12612). It has no camera,
//! no device and no video group; it reads the eyes' frame file and the bus:
//!
//! 1. A look the body reports done (`robot/outcome`, the body's, `did`, for one of
//!    [`is_look`]'s moves) is waited on as a full look waits: until the head settles
//!    ([`pai_msgs::head_settle::Wanted`], read from `body/joint_states`).
//! 2. The first `camera/image` frame after that is the look's picture: the eyes' own frame,
//!    from their own file ([`crate::camera_image::PATH`]), whole and not too large.
//! 3. The vision model the voice's look uses (the second route's settings, as
//!    [`pai_mind::model::Settings::route`] reaches it) is asked for a few plain lines: what is
//!    there, and any words it can read.
//! 4. They are said on `eyes/saw` ([`pai_msgs::EyesSaw`]), for `pai-thought` alone.
//!
//! The camera's own permission is the only consent (the PM's ruling): the eyes have a frame
//! only while the slide is open and the lamp isn't muted, and a frame from before the look is
//! never taken. The words can be someone's writing, so the topic never leaves the lamp and the
//! journal says only how many bytes came and how long it took. One look is described at a time: a
//! look whose frame comes while another is being described is let go.
//!
//! It runs when the unit gives it the second route's settings and key as credentials
//! (`LoadCredential=second:` and `credential:`, [`SETTINGS`] and [`KEY`]); without them, or with
//! the blank fallbacks a lamp with no account gets, it says so once and ends, with success, so its
//! unit doesn't restart it.
use pai_msgs::head_settle::{self, Head, Wanted};
use pai_msgs::{Actor, EyesSaw, ImageRef, JointState, RobotOutcome, Went};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

/// The credential that holds the second route's settings (`/etc/pai/voice/second.json`).
pub const SETTINGS: &str = "second";
/// The credential that holds its key (the settings' `llm_credential_file`).
pub const KEY: &str = "credential";
/// The eyes' name on the bus as this part's subscriber and publisher.
pub const SOURCE: &str = "eyes";
/// The subscriber's name for `robot/outcome`.
const OUTCOMES: &str = "eyes_saw";
/// How often the head and the camera are read while a look waits.
const TICK: Duration = Duration::from_millis(40);
/// The most bytes of a frame sent: a full look's 1280 by 960 is well under it.
pub const FRAME_MOST: usize = 1 << 20;
/// A frame older than this when it is read is not the look's.
pub const FRAME_FRESH_MS: u64 = 1_000;
/// The most a description is waited for.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(20);
/// What the model is asked, with the picture.
pub const ASKED: &str = "You are the eyes of a small desk lamp that just turned to look. In two or three short, plain sentences, say what is in this picture, the way you'd tell a friend. If there are words written or printed on a page, a screen or a sign that you can read, copy them out exactly. Keep to what is there; leave out how anyone seems.";

/// Whether the body's move `what` (`robot/outcome`'s, `move.look_down`) turns the camera to
/// see something: a look, a glance, a peek or a scan of the room.
pub fn is_look(what: &str) -> bool {
    let Some(name) = what.strip_prefix("move.") else {
        return false;
    };
    name.starts_with("look") || name.starts_with("glance") || name == "peek" || name == "scanning"
}

/// A look waiting for its frame.
#[derive(Debug)]
pub struct Waiting {
    pub ask: String,
    pub what: String,
    wanted: Wanted,
}

impl Waiting {
    /// The look `outcome` asks for, if it is one, done by the body.
    pub fn of(outcome: &RobotOutcome, now_us: u64) -> Option<Self> {
        (matches!(outcome.who, Actor::Body)
            && matches!(outcome.outcome, Went::Did)
            && is_look(&outcome.what))
        .then(|| Self {
            ask: outcome.ask.clone(),
            what: outcome.what.clone(),
            wanted: Wanted::new(now_us),
        })
    }

    /// What the body says of the head now, with how many frames have come.
    pub fn body(&mut self, head: Head, now_us: u64, frames: u64) {
        self.wanted.body(head, now_us, frames);
    }

    /// Whether the newest frame, the `frames`th, is the look's.
    pub fn take(&self, frames: u64) -> bool {
        self.wanted.take(frames)
    }

    pub fn given_up(&self, now_us: u64) -> bool {
        self.wanted.given_up(now_us)
    }
}

/// A whole JPEG: its start and end of image, and no larger than [`FRAME_MOST`].
pub fn whole_jpeg(bytes: &[u8]) -> bool {
    bytes.len() >= 4
        && bytes.len() <= FRAME_MOST
        && bytes.starts_with(&[0xff, 0xd8])
        && bytes.ends_with(&[0xff, 0xd9])
}

/// The words as said: trimmed, on lines of their own, cut at a character to
/// [`EyesSaw::TEXT_MOST`] bytes. None when nothing is left.
pub fn words(answer: &str) -> Option<String> {
    let mut text = answer.trim().to_owned();
    if text.len() > EyesSaw::TEXT_MOST {
        let mut end = EyesSaw::TEXT_MOST;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    (!text.trim().is_empty()).then_some(text)
}

/// The request: the question and the picture as an image part.
pub fn ask_of(jpeg: &[u8]) -> pai_mind::model::Ask {
    use base64::Engine;
    let data = base64::engine::general_purpose::STANDARD.encode(jpeg);
    pai_mind::model::Ask {
        messages: vec![serde_json::json!({
            "role": "user",
            "content": [
                {"type": "text", "text": ASKED},
                {"type": "image_url", "image_url": {"url": format!("data:image/jpeg;base64,{data}")}},
            ],
        })],
        tools: Vec::new(),
    }
}

/// The vision model from the credentials in `dir`: the second route's settings, with its key
/// read from the credential beside them, not from the path the settings name (the eyes run as
/// `pai`, and `/etc/pai/voice` is root's).
pub fn model_in(dir: &Path) -> std::io::Result<pai_mind::model::ChatModel> {
    let mut settings = pai_mind::model::Settings::read(&dir.join(SETTINGS))?;
    settings.llm_credential_file = dir.join(KEY);
    let route = settings.route()?;
    pai_mind::model::ChatModel::new(route, &settings.key()?)
}

/// The command's name: `pai-eyes saw`, run by `pai-eyes-saw.service`.
pub const COMMAND: &str = "saw";

/// `pai-eyes saw`: runs until it fails, when the unit gives it its credentials; without them
/// it says so once and ends with success (nothing to describe with, so nothing to restart).
pub fn command() -> std::process::ExitCode {
    let Some(dir) = std::env::var_os("CREDENTIALS_DIRECTORY").map(PathBuf::from) else {
        eprintln!("pai-eyes saw: no credentials: a look's frame is never described (eyes/saw)");
        return std::process::ExitCode::SUCCESS;
    };
    if !dir.join(SETTINGS).exists() {
        eprintln!(
            "pai-eyes saw: no {SETTINGS} credential: a look's frame is never described (eyes/saw)"
        );
        return std::process::ExitCode::SUCCESS;
    }
    let model = match model_in(&dir) {
        Ok(model) => model,
        Err(error) => {
            eprintln!(
                "pai-eyes saw: no model to describe with ({}): a look's frame is never described",
                error.kind()
            );
            return std::process::ExitCode::SUCCESS;
        }
    };
    eprintln!(
        "pai-eyes saw: a look's frame is described on eyes/saw by {}",
        model.told()
    );
    match run(model) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-eyes saw: stopped: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// The head now, as the voice's look reads it: absent with no reading or an expired one,
/// moving when the reading is older than [`head_settle::FRESH_MS`] by the wall clock.
fn head_now(bus: &pai_bus::Bus) -> Head {
    bus.latest(JointState::TOPIC)
        .ok()
        .flatten()
        .filter(|message| !message.expired)
        .and_then(|message| {
            let joints = message.parse::<JointState>().ok()?;
            Some(head_settle::head_of(
                &joints,
                message.header.at_unix_ms,
                head_settle::unix_ms(),
                false,
            ))
        })
        .unwrap_or(Head::Absent)
}

/// The newest `camera/image` message.
fn newest_frame(bus: &pai_bus::Bus) -> Option<pai_bus::Message> {
    bus.latest(ImageRef::TOPIC).ok().flatten()
}

/// The frame `message` names, when it is the eyes' own, fresh and still whole in their file:
/// when it was captured, and its bytes.
fn own_frame(message: &pai_bus::Message) -> Option<(u64, Vec<u8>)> {
    if message.expired || message.header.source != SOURCE {
        return None;
    }
    let image = message.parse::<ImageRef>().ok()?;
    if image.check().is_err() || image.path != crate::camera_image::PATH {
        return None;
    }
    let captured_ms = (image.stamp * 1_000.0) as u64;
    if head_settle::unix_ms().saturating_sub(captured_ms) > FRAME_FRESH_MS {
        return None;
    }
    let bytes = std::fs::read(&image.path).ok()?;
    whole_jpeg(&bytes).then_some((captured_ms, bytes))
}

/// What a description came back as.
struct Described {
    ask: String,
    what: String,
    at_unix_ms: u64,
    answer: Result<String, String>,
    took_ms: u128,
}

fn run(model: pai_mind::model::ChatModel) -> std::io::Result<()> {
    let bus = pai_bus::Bus::from_environment()?;
    let mut outcomes = bus.subscribe_typed(RobotOutcome::TOPIC, OUTCOMES, RobotOutcome::TYPE)?;
    let mut out = bus.publisher_declared(EyesSaw::TOPIC, &EyesSaw::declaration(), SOURCE)?;
    // The one asking thread, with its own runtime: a frame in, its description out.
    let (frames_in, frames) = mpsc::channel::<(String, String, u64, Vec<u8>)>();
    let (said_in, said) = mpsc::channel::<Described>();
    std::thread::spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            eprintln!("pai-eyes: eyes/saw: no runtime");
            return;
        };
        while let Ok((ask, what, at_unix_ms, jpeg)) = frames.recv() {
            let began = std::time::Instant::now();
            let answer = runtime.block_on(describe(&model, &jpeg));
            let _ = said_in.send(Described {
                ask,
                what,
                at_unix_ms,
                answer,
                took_ms: began.elapsed().as_millis(),
            });
        }
    });
    let mut waiting: Option<Waiting> = None;
    let mut asking = false;
    let mut seen_seq: Option<u64> = None;
    let mut frames_seen: u64 = 0;
    loop {
        std::thread::sleep(TICK);
        let now_us = pai_ipc::monotonic_us();
        while let Ok(Some(message)) = outcomes.recv(Duration::ZERO) {
            if let Ok(outcome) = message.parse::<RobotOutcome>()
                && let Some(look) = Waiting::of(&outcome, now_us)
            {
                // The newest look is the one described.
                waiting = Some(look);
            }
        }
        while let Ok(done) = said.try_recv() {
            asking = false;
            match done.answer.as_deref().map(words) {
                Ok(Some(text)) => {
                    let saw = EyesSaw {
                        ask: done.ask,
                        what: done.what,
                        at_unix_ms: done.at_unix_ms,
                        text,
                    };
                    if saw.check().is_ok() {
                        let bytes = saw.text.len();
                        match out.publish_json(now_us, &saw) {
                            Ok(_) => eprintln!(
                                "pai-eyes: a look described: {bytes} bytes in {} ms",
                                done.took_ms
                            ),
                            Err(error) => eprintln!("pai-eyes: eyes/saw not said: {error}"),
                        }
                    }
                }
                Ok(None) => eprintln!("pai-eyes: a look described with no words"),
                Err(why) => eprintln!("pai-eyes: a look not described: {why}"),
            }
        }
        let Some(look) = waiting.as_mut() else {
            continue;
        };
        let newest = newest_frame(&bus);
        if let Some(message) = &newest
            && seen_seq != Some(message.header.seq)
        {
            seen_seq = Some(message.header.seq);
            frames_seen += 1;
        }
        look.body(head_now(&bus), now_us, frames_seen);
        // The frame's file is read only once it is the look's.
        if !asking
            && look.take(frames_seen)
            && let Some((at_unix_ms, jpeg)) = newest.as_ref().and_then(own_frame)
        {
            let look = waiting.take().expect("a look waits");
            if frames_in
                .send((look.ask, look.what, at_unix_ms, jpeg))
                .is_ok()
            {
                asking = true;
            }
            continue;
        }
        if look.given_up(now_us) && !asking {
            waiting = None;
        }
    }
}

/// The model's description of `jpeg`, or a short reason (never its words).
async fn describe(model: &pai_mind::model::ChatModel, jpeg: &[u8]) -> Result<String, String> {
    use pai_mind::model::{Model, Piece};
    let mut pieces = model.ask(ask_of(jpeg));
    let answer = async {
        let mut text = String::new();
        while let Some(piece) = pieces.recv().await {
            match piece {
                Piece::Text(more) => text.push_str(&more),
                Piece::Done => return Ok(text),
                Piece::Failed(why) => return Err(why),
                Piece::Calls(_) => {}
            }
        }
        Err("cut".to_owned())
    };
    tokio::time::timeout(ANSWER_WITHIN, answer)
        .await
        .unwrap_or_else(|_| Err("no whole answer in time".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(who: Actor, what: &str, went: Went) -> RobotOutcome {
        serde_json::from_value(serde_json::json!({
            "ask": "s1-1", "cause": "s1", "who": who, "what": what, "outcome": went,
            "at_us": 1, "took_ms": 1
        }))
        .unwrap()
    }

    #[test]
    fn a_look_is_a_body_move_that_turns_the_camera() {
        for what in [
            "move.look_at_face",
            "move.look_down",
            "move.look_up",
            "move.look_left",
            "move.glance",
            "move.peek",
            "move.scanning",
        ] {
            assert!(is_look(what), "{what}");
        }
        for what in [
            "move.nod",
            "move.lean",
            "move.excited",
            "light.warm",
            "look_down",
            "",
        ] {
            assert!(!is_look(what), "{what}");
        }
    }

    #[test]
    fn only_a_look_the_body_did_waits_for_its_frame() {
        assert!(Waiting::of(&outcome(Actor::Body, "move.look_down", Went::Did), 1).is_some());
        assert!(Waiting::of(&outcome(Actor::Body, "move.look_down", Went::Dropped), 1).is_none());
        assert!(Waiting::of(&outcome(Actor::Body, "move.nod", Went::Did), 1).is_none());
        assert!(Waiting::of(&outcome(Actor::Light, "move.look_down", Went::Did), 1).is_none());
    }

    #[test]
    fn the_frame_is_the_first_after_the_head_settles() {
        let mut look = Waiting::of(&outcome(Actor::Body, "move.look_up", Went::Did), 0).unwrap();
        // Still turning: no frame is the look's.
        look.body(Head::Moving, 10_000, 3);
        assert!(!look.take(4));
        // Stopped after turning: a pause inside the move until it has stayed put for
        // `STILL_FOR_US`, so not yet the look's frame.
        look.body(Head::Stopped([0.0; 3]), 600_000, 3);
        assert!(!look.take(4));
        // Still for that long, with three frames come: the fourth is the first after.
        look.body(
            Head::Stopped([0.0; 3]),
            600_000 + head_settle::STILL_FOR_US,
            3,
        );
        assert!(!look.take(3));
        assert!(look.take(4));
        assert!(!look.given_up(600_000));
        assert!(look.given_up(head_settle::GIVE_UP_US));
    }

    #[test]
    fn a_frame_is_whole_and_small() {
        assert!(whole_jpeg(&[0xff, 0xd8, 0, 0xff, 0xd9]));
        assert!(!whole_jpeg(&[0xff, 0xd8, 0, 0]));
        assert!(!whole_jpeg(&[0, 0xd8, 0, 0xff, 0xd9]));
        let mut big = vec![0xff, 0xd8];
        big.resize(FRAME_MOST, 0);
        big.extend([0xff, 0xd9]);
        assert!(!whole_jpeg(&big));
    }

    #[test]
    fn the_words_are_trimmed_and_cut_at_a_character() {
        assert_eq!(
            words("  a mug, a notebook  \n").as_deref(),
            Some("a mug, a notebook")
        );
        assert_eq!(words(" \n "), None);
        let long = "é".repeat(EyesSaw::TEXT_MOST);
        let cut = words(&long).unwrap();
        assert!(cut.len() <= EyesSaw::TEXT_MOST && cut.chars().all(|c| c == 'é'));
    }

    #[test]
    fn the_ask_carries_the_question_and_the_picture() {
        let ask = ask_of(&[0xff, 0xd8, 0xff, 0xd9]);
        let content = &ask.messages[0]["content"];
        assert_eq!(content[0]["text"], ASKED);
        assert_eq!(content[1]["type"], "image_url");
        assert_eq!(
            content[1]["image_url"]["url"],
            "data:image/jpeg;base64,/9j/2Q=="
        );
        assert!(ask.tools.is_empty());
    }
}
