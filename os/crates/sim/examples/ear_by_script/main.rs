//! `cargo run -p pai-sim --example ear_by_script -- PROGRAMS SCRIPT.ear…`: what people say, as the ear tells it, to the real `pai-mind`, `pai-speak` and
//! `pai-world` (from the folder PROGRAMS, all three built) on a bus of their own. The virtual lamp's scenes hear a line whole; here it grows word by word,
//! stops and goes on, and something in it can sound like the lamp's name. The models are scripted. Nothing is heard, played or kept, and no network is used.
//!
//! Build the three by a command of their own: with `--example` cargo builds none of them, and old ones would be played.
//!
//! A script is a line for each step; `#` begins a remark:
//! - `model WORD LINE`: asked whom a line that has LINE in it was said to, the model says WORD (`lamp`, `person`, `nobody` …); the first that fits.
//!   Else it says `nobody`. To every other question it says no, to whether they have finished `done`, and to the lamp's own turn a short sentence;
//! - `finished WORD TEXT`: asked whether they have finished, with TEXT in the words, the model says WORD (`middle`, `done` …); the first that fits.
//!   Asked again in the silence behind a `middle`, it says to wait;
//! - `another TEXT`: asked whether they have finished, with TEXT in the words, the model says that somebody else has spoken on;
//! - `unsure`: the model takes the words for the middle of a sentence, in silence too, and doesn't come off it where it is told that it said so; asked afresh
//!   behind a sound without a word it says `done`;
//! - `line NAME`: somebody begins to speak; the line is open until `over`;
//! - `sounds SCORE`: something in it sounds so much like the lamp's name; `sounds SCORE greeted`, `sounds SCORE not-greeted`: and the ear can tell whether
//!   it was a greeting with the name; `sounds SCORE rising`: more is to come of it, and `sounded SCORE [greeted|not-greeted]` is its last word, 0 where it
//!   was turned down;
//! - `words TEXT`: its words so far, as they talk on; `grows MS TEXT`: the same, a word each so many ms;
//! - `pause TEXT`: they stop, with these words so far; `on`: they speak again; `over [TEXT]`: the line ends, without TEXT no word was in it;
//!   `unread`: it ends, and nobody could read it; `first TEXT`: it ends with these words, and a better reading is on its way; `better [TEXT]`: that has
//!   come, without TEXT it found no word;
//! - `says MS TEXT`: they speak on for so long and have then said TEXT more, and pause; `quiet MS`: they are silent for so long. Here the ear goes by what
//!   the mind says of the pause, as the real one does: where it says that they have finished, or that nobody waits for them, the line is over once they
//!   have been silent for 0.4 s, and what they say next is a line of its own;
//! - `beside MS TEXT`: whoever called has said TEXT so far, and for so long others speak on whom nobody can make out. The ear asks whose these words are, and
//!   again a second later, as long as nobody says that they are a whole call: then the line is over with them. It asks nothing while an answer is still out,
//!   as the real one does. An `over` behind it counts only if the line is open still;
//! - `called TEXT`, `broken TEXT`, `whole TEXT`: asked whose the words of a line with TEXT in it are, the model says that TEXT is the caller's: a call and no
//!   more, a request that isn't finished, or one that is. The first that fits; `later TEXT`: not finished when it is asked first, and whole at the next asking,
//!   with not a word more;
//! - `empty`: from here on the eyes say that they have seen the room empty for ten minutes; `sure N`: from here on the ear is N of 100 sure that a
//!   person speaks, told with each pause and each line's end. A model that goes by it has the whole phrase for its LINE;
//! - `asleep`: somebody had put the lamp to sleep before the play; the real `pai-gate` runs as well (from PROGRAMS too), and opens its ears by a `sounds`
//!   of 0.6 or more. `pai-gate` has to be built with `--features pai-bus/sim-paths` then, or it takes nothing the mind says. Said before the line, as the gate opens them for what is said from then on. The real ear tells no words then without "lamp" in them;
//! - `wait MS`;
//! - `expect answered yes|no`: the mind wants to answer; whether a word is heard isn't shown, as the voice has nothing to speak with here; `expect answers N`: it wants to just so
//!   often; `expect answered-in MS`: each time within so many ms of the pause before; `expect talk-open MS`: `world/state` had a talk open for no longer than that; `expect somebody yes|no`: `world/state` had
//!   somebody there at any time; `expect busy yes|no`: it had the room busy; `expect awake yes|no`: `gate/senses` had it awake at any
//!   time; `expect awake-in MS`: so many ms behind the first words with "lamp" in them; `expect name-read yes|no`: a
//!   `call/verdict` said of an open line that the name was read in it; `expect called yes|no`: the last
//!   `call/verdict` took a line for the lamp's; `expect finished MS`: behind the last pause the
//!   voice was told within so many ms that they have finished; `expect own-done MS`: behind the first word that others follow, it was said within so many ms that whoever
//!   asked was done at a pause before that; `expect judged MS`: behind the last
//!   pause it was said within so many ms that they have finished, or that nobody can tell; `expect asked N`: the models were asked no more than so often whom it was for and
//!   whether they have finished; `expect whose N`: they were asked no more than so often whose the words of a line were; `expect ended-with TEXT`: a
//!   `beside` ended the line, with these words.
//!
//! The bars in the scripts beside this file are those of the build they came with (30 Dec 2026): on an older one some are missed, and rightly.
//!
//! What the real ear tells and this doesn't, so what can't be shown here (Hearing on #13122, 29 Dec): that the
//! words of a pause are there 0.2 to 0.4 s behind it, so `finished` is the mind's part alone; how far it has listened (`hearing/heard`). How
//! sure it is of a person is there only with `sure`. No word of the lamp's sounds either.
//!
//! It prints what was told and when, never fewer lines for a failure, and ends with 1 if an `expect` isn't met. Then the play's folder stays, with
//! what the programs wrote.
use pai_bus::sim_units::{TABLE_FILE, Table};
use pai_bus::{Bus, Publisher, Subscriber, monotonic_us};
use pai_model_standin::{Script, Standin};
use pai_msgs::{
    CallPause, CallVerdict, ControlsState, GateSenses, HearingHeard, HearingLine, HearingTurn,
    MindDecision, NameHeard, VoiceState,
};
use serde_json::{Value, json};
use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// What each question begins with or has in it, in the mind's own texts.
const WHOM: &str = "Decide who it was said to";
const FINISHED: &str = "done, middle or another";
/// The least quiet behind which `pai-hear` ends a line that nobody waits for.
const ENDS: Duration = Duration::from_millis(400);
/// As `pai-hear` says `hearing/turn` again while a line is open.
const AGAIN: Duration = Duration::from_millis(100);
const STILL: &str = "wait, ask or done";
const WHOSE: &str = "Work out which words belong to the person calling you there";
const ONLY_CALLED: &str = "say nothing more to you than that call";
/// How soon the ear asks again whose the same words are, beside others who speak on.
const REPORTS: Duration = Duration::from_secs(1);

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The folder of one play, gone with it, unless it was missed.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        if self.0.join("missed").exists() {
            println!("        what the programs wrote: {}", self.0.display());
        } else {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

struct Ear {
    lines: Publisher,
    turns: Publisher,
    names: Publisher,
    listens: Vec<(&'static str, Subscriber)>,
    /// When, on which topic, what.
    told: Vec<(u64, &'static str, Value)>,
    line: String,
    began_us: u64,
    /// When they were heard last in it.
    spoke_us: u64,
    /// How the open line stands, as it was told last: the ear says so again every 100 ms, and who hears nothing takes the line for over.
    open: Option<(Value, Instant)>,
    /// With `says`: the words of the line so far, and how many lines have come of this one.
    said: String,
    parts: usize,
    /// With `beside`: the words the line was over with, as they were said to be a whole call.
    ended: Option<String>,
    /// With `empty`: the eyes say so each second, and since when they last did.
    room: Publisher,
    room_at: Option<Instant>,
    empty: Option<Instant>,
    /// With `sure`: how sure the ear is of a person, told with every pause and every end of a line from here on.
    sure: Option<u8>,
    /// When "lamp" stood in the words of a line first.
    read_us: Option<u64>,
    /// Asleep, a sound like the name came and no line since: the ear has still to say whose it was, and has listened no further than that.
    sounded_us: Option<u64>,
    /// With `asleep`: the slide is open, and how far the ear has listened, as a sleeping lamp's gate needs to know.
    asleep: Option<(Publisher, Publisher, Option<Instant>)>,
}

/// An error if one of the programs has ended.
fn all_run(running: &mut [Running]) -> std::io::Result<()> {
    for one in running {
        if let Some(how) = one.0.try_wait()? {
            return Err(std::io::Error::other(format!(
                "a program ended before the play did: {how}"
            )));
        }
    }
    Ok(())
}

impl Ear {
    fn on(bus: &Bus) -> std::io::Result<Self> {
        let topics = [
            ("world", "world/state", "pai_msgs/WorldState"),
            ("verdict", CallVerdict::TOPIC, CallVerdict::TYPE),
            ("pause", CallPause::TOPIC, CallPause::TYPE),
            ("voice", VoiceState::TOPIC, VoiceState::TYPE),
            ("decision", MindDecision::TOPIC, MindDecision::TYPE),
        ];
        let mut listens = Vec::new();
        for (name, topic, of) in topics {
            listens.push((name, bus.subscribe_typed(topic, "ear_by_script", of)?));
        }
        Ok(Self {
            lines: bus.publisher_declared(
                HearingLine::TOPIC,
                &HearingLine::declaration(),
                "hear",
            )?,
            turns: bus.publisher_declared(
                HearingTurn::TOPIC,
                &HearingTurn::declaration(),
                "hear",
            )?,
            names: bus.publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")?,
            listens,
            told: Vec::new(),
            line: String::new(),
            began_us: 0,
            spoke_us: 0,
            open: None,
            said: String::new(),
            parts: 0,
            ended: None,
            room: bus.publisher_declared(
                pai_msgs::RoomPresence::TOPIC,
                &pai_msgs::RoomPresence::declaration(),
                "eyes",
            )?,
            room_at: None,
            empty: None,
            sure: None,
            read_us: None,
            sounded_us: None,
            asleep: None,
        })
    }

    /// The lamp sleeps: from here on its gate has a slide and an ear to go by, and what it says is told.
    fn sleeps(&mut self, bus: &Bus) -> std::io::Result<()> {
        let slide = bus.publisher_declared(
            ControlsState::TOPIC,
            &ControlsState::declaration(),
            "controls",
        )?;
        let heard =
            bus.publisher_declared(HearingHeard::TOPIC, &HearingHeard::declaration(), "hear")?;
        self.asleep = Some((slide, heard, None));
        let senses = bus.subscribe_typed(GateSenses::TOPIC, "ear_by_script", GateSenses::TYPE)?;
        self.listens.push(("gate", senses));
        Ok(())
    }

    /// Said ten times a second, as `pai-hear` does.
    fn says_how_far(&mut self) -> std::io::Result<()> {
        let open = self
            .open
            .is_some()
            .then(|| (self.line.clone(), self.began_us));
        let Some((slide, heard, told)) = &mut self.asleep else {
            return Ok(());
        };
        if told.is_some_and(|told| told.elapsed() < AGAIN) {
            return Ok(());
        }
        *told = Some(Instant::now());
        let now_us = monotonic_us();
        if open.is_some() {
            self.sounded_us = None;
        }
        let until_us = self.sounded_us.unwrap_or(now_us);
        let stamp = json!({"clock_id": "boot", "at_us": now_us, "sequence": 1});
        let state = json!({"stamp": stamp, "session_id": "controls", "enabled": true, "ready": true, "buttons": [], "head_active": false,
            "base_ready": true, "base_tier": "none", "event_sequence": 0, "rejected_inputs": 0, "no_privacy_slide": false,
            "privacy": {"stamp": stamp, "reader_session_id": "reader", "muted": false}});
        slide.publish_json(now_us, &state)?;
        let line = open.map(|(id, start_us)| json!({"id": id, "start_us": start_us}));
        heard.publish_json(now_us, &json!({"until_us": until_us, "line": line}))?;
        Ok(())
    }

    fn wait(&mut self, time: Duration) -> std::io::Result<()> {
        let end = Instant::now() + time;
        loop {
            self.says_how_far()?;
            if let Some(since) = self.empty
                && self
                    .room_at
                    .is_none_or(|at| at.elapsed() >= Duration::from_millis(900))
            {
                let nobody = json!({"someone": false, "someone_now": false, "nobody_s": 600 + since.elapsed().as_secs(), "seen_empty": true});
                self.room.publish_json(monotonic_us(), &nobody)?;
                self.room_at = Some(Instant::now());
            }
            for (name, topic) in &mut self.listens {
                while let Some(message) = topic.recv(Duration::ZERO)? {
                    if let Ok(said) = message.parse::<Value>() {
                        self.told.push((monotonic_us(), name, said));
                    }
                }
            }
            if Instant::now() >= end {
                return Ok(());
            }
            if let Some((turn, told)) = &mut self.open
                && told.elapsed() >= AGAIN
            {
                self.turns.publish_json(monotonic_us(), turn)?;
                *told = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn turn(&mut self, state: &str, words: Option<bool>) -> std::io::Result<()> {
        let now_us = monotonic_us();
        // Behind a pause they go on, since then: that is what ends the pause.
        let paused = (self.open.as_ref()).is_some_and(|(turn, _)| turn["state"] != "speaking");
        let state = if state == "speaking" && paused {
            if self
                .open
                .as_ref()
                .is_some_and(|(turn, _)| turn["state"] == "resumed")
            {
                return Ok(());
            }
            "resumed"
        } else {
            state
        };
        let mut turn = json!({"line": self.line, "state": state, "since_us": now_us});
        if state == "speaking" {
            turn["since_us"] = self.began_us.into();
        }
        if let Some(words) = words {
            turn["words"] = words.into();
        }
        self.turns.publish_json(now_us, &turn)?;
        self.open = (state != "ended").then(|| (turn, Instant::now()));
        Ok(())
    }

    fn line(
        &mut self,
        over: bool,
        words: Option<&str>,
        until_us: Option<u64>,
    ) -> std::io::Result<()> {
        self.told_as(over, words, until_us, json!({}))
    }

    /// The same, with what else `with` says of it.
    fn told_as(
        &mut self,
        over: bool,
        words: Option<&str>,
        until_us: Option<u64>,
        with: Value,
    ) -> std::io::Result<()> {
        let mut line = json!({"line": self.line, "final": over, "called": {"open": false},
            "start_us": self.began_us, "opened": "person"});
        if let Some(words) = words {
            line["words"] = words.into();
            if pai_msgs::address::has_name(words) {
                self.read_us.get_or_insert(monotonic_us());
            }
        }
        if let Some(until_us) = until_us {
            line["until_us"] = until_us.into();
        }
        if over {
            let for_ms = (self.spoke_us - self.began_us) / 1_000;
            line["sound"] = json!({"for_ms": for_ms, "heard_by": "nova"});
        }
        if let Some(sure) = self.sure.filter(|_| over || until_us.is_some()) {
            line["person_sure"] = sure.into();
        }
        for (what, says) in with.as_object().into_iter().flatten() {
            line[what] = says.clone();
        }
        self.lines.publish_json(monotonic_us(), &line)?;
        Ok(())
    }

    /// The caller has said `text`, and others speak on for `long`: whose words these are is asked once a second, never while an answer is still out.
    fn beside(&mut self, long: Duration, text: &str) -> std::io::Result<()> {
        let name = text
            .split_whitespace()
            .position(pai_msgs::address::has_name)
            .expect("beside MS TEXT, with the lamp's name in it");
        let until_us = monotonic_us();
        self.spoke_us = until_us;
        self.told.push((until_us, "they pause", Value::Null));
        let end = Instant::now() + long;
        while Instant::now() < end {
            let (asked, before) = (Instant::now(), self.told.len());
            let with = json!({"since_name": true, "name_in_line": {"word": name}});
            self.told_as(false, Some(text), Some(until_us), with)?;
            let mut whole = None;
            while Instant::now() < end && (whole.is_none() || asked.elapsed() < REPORTS) {
                self.wait(Duration::from_millis(20))?;
                let answer = self.told[before..].iter().find(|(_, what, said)| {
                    *what == "pause" && said["until_us"].as_u64() == Some(until_us)
                });
                whole = answer
                    .map(|(_, _, said)| said["finished"] == "yes" && said["theirs"].is_array());
                if whole == Some(true) {
                    self.turn("ended", Some(true))?;
                    self.line(true, Some(text), None)?;
                    self.told
                        .push((monotonic_us(), "the line is over", Value::Null));
                    self.ended = Some(text.to_owned());
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    /// Does the step `verb`; false where there is no such.
    fn step(&mut self, verb: &str, rest: &str) -> std::io::Result<bool> {
        let ms = |text: &str| Duration::from_millis(text.parse().expect("a number of ms"));
        match verb {
            "line" => {
                (self.line, self.began_us) = (rest.to_owned(), monotonic_us());
                (self.open, self.spoke_us) = (None, self.began_us);
                (self.said, self.parts, self.ended) = (String::new(), 0, None);
                self.turn("speaking", None)?;
            }
            "on" => self.turn("speaking", None)?,
            "sounds" | "sounded" => {
                let now_us = monotonic_us();
                let (score, greeted) = rest.split_once(' ').unwrap_or((rest, ""));
                let score: f32 = score.parse().expect("a score");
                if verb == "sounds" {
                    self.sounded_us = Some(now_us);
                }
                let first_us = self.sounded_us.expect("`sounds` before `sounded`");
                let ago_ms = (now_us - first_us) / 1_000;
                let mut heard = json!({"score": score, "ago_ms": ago_ms, "hearing": first_us});
                match greeted {
                    "" => {}
                    "rising" => heard["rising"] = true.into(),
                    "greeted" => heard["greeted"] = true.into(),
                    "not-greeted" => heard["greeted"] = false.into(),
                    other => return Err(std::io::Error::other(format!("sounds SCORE {other}?"))),
                }
                self.names.publish_json(now_us, &heard)?;
            }
            "words" => {
                self.spoke_us = monotonic_us();
                self.line(false, Some(rest), None)?;
            }
            "grows" => {
                let (every, text) = rest.split_once(' ').expect("grows MS TEXT");
                let ends = text
                    .match_indices(' ')
                    .map(|(at, _)| at)
                    .chain([text.len()]);
                for end in Vec::from_iter(ends) {
                    self.turn("speaking", None)?;
                    self.spoke_us = monotonic_us();
                    self.line(false, Some(&text[..end]), None)?;
                    self.wait(ms(every))?;
                }
            }
            "pause" => {
                let now_us = monotonic_us();
                self.spoke_us = now_us;
                self.turn("pausing", None)?;
                self.line(false, Some(rest), Some(now_us))?;
                self.told.push((now_us, "they pause", Value::Null));
            }
            "beside" => {
                let (long, text) = rest.split_once(' ').expect("beside MS TEXT");
                if self.ended.is_none() {
                    self.beside(ms(long), text)?;
                }
            }
            "over" if self.ended.is_some() => (),
            "over" => {
                let words = Some(rest).filter(|rest| !rest.is_empty());
                self.turn("ended", Some(words.is_some()))?;
                self.line(true, words, None)?;
            }
            "unread" => {
                self.turn("ended", None)?;
                self.told_as(true, None, None, json!({"words_unknown": true}))?;
            }
            "first" => {
                self.turn("ended", Some(true))?;
                self.told_as(true, Some(rest), None, json!({"again": "coming"}))?;
            }
            "better" => {
                let words = Some(rest).filter(|rest| !rest.is_empty());
                let again = if words.is_some() { "better" } else { "none" };
                self.told_as(true, words, None, json!({"again": again}))?;
            }
            "says" => {
                let (long, text) = rest.split_once(' ').expect("says MS TEXT");
                if self.said.is_empty() && self.parts > 0 {
                    let name = self.line.split('-').next().unwrap_or_default();
                    (self.line, self.began_us) = (format!("{name}-{}", self.parts), monotonic_us());
                    self.open = None;
                }
                self.turn("speaking", None)?;
                self.wait(ms(long))?;
                let words = [&*self.said, text].join(" ").trim().to_owned();
                self.step("pause", &words)?;
                self.said = words;
            }
            "quiet" => {
                let (since, until) = (Instant::now(), Instant::now() + ms(rest));
                let paused_us = self
                    .told
                    .iter()
                    .rev()
                    .find(|(_, what, _)| *what == "they pause")
                    .map(|(at, ..)| *at);
                while Instant::now() < until {
                    self.wait(Duration::from_millis(20))?;
                    let last = (self.told.iter().rev()).find(|(_, what, said)| {
                        *what == "pause" && said["until_us"].as_u64() == paused_us
                    });
                    let over = last.is_some_and(|(_, _, said)| {
                        said["finished"] == "yes" || said["finished"] == "not_known"
                    });
                    if over && !self.said.is_empty() && since.elapsed() >= ENDS {
                        let words = std::mem::take(&mut self.said);
                        self.step("over", &words)?;
                        self.told
                            .push((monotonic_us(), "the line is over", Value::Null));
                        self.parts += 1;
                    }
                }
            }
            "wait" => self.wait(ms(rest))?,
            "empty" => self.empty = Some(Instant::now()),
            "asleep" => (),
            "sure" => self.sure = rest.parse().ok(),
            _ => return Ok(false),
        }
        // Each step is read before the next one is told.
        self.wait(Duration::from_millis(40))?;
        Ok(true)
    }
}

/// The scripted model of a play: `whom`, a word and what the line has in it. `theirs`: what the caller's words are (`called`, `broken`, `whole` or `later`) and
/// which. `unsure`: not certain at first that they have finished.
fn model(
    whom: &[(String, String)],
    finished: &[(String, String)],
    others: &[&str],
    theirs: &[(&str, &str)],
    unsure: bool,
) -> std::io::Result<Standin> {
    let mut turns = Vec::new();
    for (word, line) in whom {
        turns.push(
            json!({"again": true, "first": WHOM, "holds": [line], "first_ms": 350, "say": word}),
        );
    }
    turns.push(json!({"again": true, "first": WHOM, "first_ms": 350, "say": "nobody"}));
    for (what, words) in theirs {
        if *what == "later" {
            // Once, by a caller that stayed for it.
            let said = json!({"theirs": words, "finished": false}).to_string();
            turns.push(json!({"whole": true, "first": WHOSE, "holds": [words], "first_ms": 350, "say": said}));
        }
        let finished = matches!(*what, "whole" | "later");
        let said = json!({"theirs": words, "finished": finished}).to_string();
        turns.push(
            json!({"again": true, "first": WHOSE, "holds": [words], "first_ms": 350, "say": said}),
        );
        let only = if *what == "called" { "yes" } else { "no" };
        turns.push(json!({"again": true, "first": ONLY_CALLED, "holds": [words], "first_ms": 350, "say": only}));
    }
    for (word, words) in finished {
        turns.push(json!({"again": true, "first": FINISHED, "holds": [words], "first_ms": 350, "say": word}));
        if word == "middle" {
            // Asked again in the silence, it says to wait on.
            turns.push(json!({"again": true, "first": STILL, "holds": [words], "first_ms": 350, "say": "wait"}));
        }
    }
    for words in others {
        turns.push(json!({"again": true, "first": FINISHED, "holds": [words], "first_ms": 350, "say": "another"}));
    }
    if unsure {
        turns.push(json!({"again": true, "first": FINISHED, "holds": ["Then no word more"], "first_ms": 350, "say": "done"}));
        turns.push(json!({"again": true, "first": FINISHED, "first_ms": 350, "say": "middle"}));
        turns.push(json!({"again": true, "first": STILL, "first_ms": 350, "say": "wait"}));
    }
    turns.push(json!({"again": true, "first": FINISHED, "first_ms": 350, "say": "done"}));
    turns.push(json!({"again": true, "first": "Answer", "holds": ["yes", "no"], "first_ms": 200, "say": "no"}));
    turns.push(json!({"again": true, "first_ms": 300, "say": "Here you are."}));
    let script = Script::parse(&json!({"model": "scripted", "turns": turns}).to_string());
    Standin::start(script.map_err(std::io::Error::other)?)
}

fn put(path: &Path, text: &str) -> std::io::Result<()> {
    fs::write(path, text)?;
    fs::set_permissions(path, Permissions::from_mode(0o600))
}

/// Plays `script`; whether every `expect` was met.
fn play(programs: &Path, script: &Path) -> std::io::Result<bool> {
    let text = fs::read_to_string(script)?;
    let steps = Vec::from_iter(
        (text.lines().map(str::trim))
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| {
                line.split_once(' ')
                    .map_or((line, ""), |(verb, rest)| (verb, rest.trim()))
            }),
    );
    if !steps.iter().any(|(verb, _)| *verb == "expect") {
        return Err(std::io::Error::other(
            "a script that expects nothing shows nothing",
        ));
    }
    let of = |verb: &str| {
        Vec::from_iter(
            steps
                .iter()
                .filter(|(is, _)| *is == verb)
                .map(|(_, rest)| *rest),
        )
    };
    let whom = Vec::from_iter(of("model").iter().map(|rest| {
        let (word, line) = rest.split_once(' ').expect("model WORD LINE");
        (word.to_owned(), line.to_owned())
    }));
    let finished = Vec::from_iter(of("finished").iter().map(|rest| {
        let (word, words) = rest.split_once(' ').expect("finished WORD TEXT");
        (word.to_owned(), words.to_owned())
    }));
    // Short: a socket's whole path has a hundred bytes.
    let root = Folder(PathBuf::from(format!(
        "/tmp/ear{}-{}",
        std::process::id(),
        monotonic_us() % 1_000_000
    )));
    let at = |name: &str| root.0.join(name);
    fs::create_dir_all(at("own"))?;
    fs::set_permissions(&root.0, Permissions::from_mode(0o700))?;
    // Until all is met: whichever way out is taken, what the programs wrote stays.
    fs::write(at("missed"), "")?;
    let theirs = Vec::from_iter(
        (steps.iter().copied())
            .filter(|(verb, _)| matches!(*verb, "called" | "broken" | "whole" | "later")),
    );
    let model = model(
        &whom,
        &finished,
        &of("another"),
        &theirs,
        !of("unsure").is_empty(),
    )?;
    put(&at("key"), model.token())?;
    let settings = json!({"llm_base_url": model.base_url(), "llm_model": "scripted", "llm_credential_file": at("key")});
    put(&at("talk.json"), &settings.to_string())?;
    // The judge's own model is the scripted one too. Without this line it is the robot's, at its real address, and gives no answer here.
    put(
        &at("models"),
        &format!("pai-thought scripted {}\n", model.base_url()),
    )?;
    let bus = Bus::new(at("bus"))?;
    let mut ear = Ear::on(&bus)?;
    let door = std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .to_string();
    let run = |name: &str, more: &[&std::ffi::OsStr]| -> std::io::Result<Running> {
        let child = Command::new(programs.join(name))
            .env_clear()
            .arg("--bus-root")
            .arg(at("bus"))
            .args(more)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(File::create(at(&format!("{name}.log")))?)
            .spawn()?;
        Ok(Running(child))
    };
    let (talk, own, none) = (at("talk.json"), at("own"), at("none.json"));
    let models = at("models");
    let asleep = steps.iter().any(|(verb, _)| *verb == "asleep");
    let mut running = vec![
        run("pai-world", &["--zone".as_ref(), "UTC".as_ref()])?,
        run("pai-speak", &["--config".as_ref(), none.as_ref()])?,
        run(
            "pai-mind",
            &[
                "--listen".as_ref(),
                door.as_ref(),
                "--second-config".as_ref(),
                talk.as_ref(),
                "--models".as_ref(),
                models.as_ref(),
                "--own-keys".as_ref(),
                own.as_ref(),
                "--judge".as_ref(),
                "talk".as_ref(),
            ],
        )?,
    ];
    if asleep {
        fs::create_dir_all(at("gate"))?;
        let kept = json!({"version": 1, "muted": true, "sleep": true, "muted_by": "sleep", "by": "said", "at_ms": 1});
        put(&at("gate/mute.json"), &kept.to_string())?;
        // The gate takes a verdict from the mind's own unit alone. A Mac's kernel names no sender, so it goes by the virtual lamp's table.
        let mind = running.last().map_or(0, |mind| mind.0.id());
        let mut units = Table::at(at("bus").join(TABLE_FILE))?;
        units.started(mind, "pai-mind.service", "pai")?;
        running.push(run(
            "pai-gate",
            &["--state-dir".as_ref(), at("gate").as_ref()],
        )?);
        ear.sleeps(&bus)?;
    }
    // A play that begins before all three are there shows that nothing happens, and looks well.
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        ear.wait(Duration::from_millis(50))?;
        let says = |topic: &str| ear.told.iter().any(|(_, of, _)| *of == topic);
        let judges = fs::read_to_string(at("pai-mind.log"))?.contains("call/verdict said once");
        let sleeps =
            |(_, of, said): &(u64, &str, Value)| *of == "gate" && said["why"] == "put_to_sleep";
        if judges && says("world") && says("voice") && (!asleep || ear.told.iter().any(sleeps)) {
            break;
        }
        all_run(&mut running)?;
        if Instant::now() > end {
            return Err(std::io::Error::other(
                "the three programs weren't all there within a minute",
            ));
        }
    }
    ear.wait(Duration::from_millis(700))?;
    ear.told
        .retain(|(_, topic, _)| *topic == "world" || *topic == "gate");
    let began_us = monotonic_us();
    for (verb, rest) in &steps {
        if !matches!(
            *verb,
            "model"
                | "finished"
                | "another"
                | "unsure"
                | "called"
                | "broken"
                | "whole"
                | "later"
                | "expect"
        ) && !ear.step(verb, rest)?
        {
            return Err(std::io::Error::other(format!("no such step: {verb}")));
        }
    }
    let ended_us = monotonic_us();
    // One that fell on the way would have done all that is expected not to happen.
    all_run(&mut running)?;
    let s = |at_us: u64| at_us.saturating_sub(began_us) as f64 / 1e6;
    let (mut open_us, mut open_since) = (0, None);
    let (mut paused_us, mut finished_us, mut answered) = (None, None, false);
    let (mut called, mut was_open) = (None, false);
    let (mut senses, mut woke_us) = (None, None);
    let name_read = ear
        .told
        .iter()
        .any(|(_, _, said)| said["name_read"] == true);
    let (mut somebody, mut busy, mut ever_here, mut ever_busy) = (false, false, false, false);
    // How many answers it wanted to give, and how long after the pause before it the slowest came.
    let (mut answers, mut slowest_ms, mut last_pause_us) = (0, None, None);
    // When it was first said that others follow, and of which pause; how long after that the asker was said to be done; and how long behind the last
    // pause it was judged.
    let (mut others_us, mut own_done_ms, mut judged_ms) = (None, None, None);
    for (at_us, topic, said) in &ear.told {
        if *topic == "pause" {
            let of = said["until_us"].as_u64();
            let before = of.is_some_and(|of| others_us.is_some_and(|(_, theirs)| of < theirs));
            if said["others_follow"] == true && others_us.is_none() {
                others_us = of.map(|of| (*at_us, of));
            } else if said["finished"] == "yes" && before && own_done_ms.is_none() {
                own_done_ms = others_us.map(|(since, _)| (*at_us - since) / 1_000);
            }
            if of == paused_us && (said["finished"] == "yes" || said["finished"] == "not_known") {
                judged_ms = judged_ms.or(paused_us.map(|paused| (*at_us - paused) / 1_000));
            }
        }
        match *topic {
            "gate" => {
                let now = (
                    said["open"] == true,
                    said["why"].as_str().unwrap_or("awake").to_owned(),
                );
                if senses.as_ref() != Some(&now) {
                    println!("  {:6.2}  its ears: {}", s(*at_us), now.1);
                    if now == (true, "awake".to_owned()) {
                        woke_us = woke_us.or(Some(*at_us));
                    }
                    senses = Some(now);
                }
                continue;
            }
            "world" => {
                let open = said["conversation_open"] == true;
                if (said["here"]["someone"] == true, said["room"] == "busy") != (somebody, busy) {
                    somebody = said["here"]["someone"] == true;
                    busy = said["room"] == "busy";
                    println!(
                        "  {:6.2}  the world: somebody here {somebody}, busy {busy}",
                        s(*at_us)
                    );
                }
                (ever_here, ever_busy) = (ever_here || somebody, ever_busy || busy);
                if was_open != open {
                    println!(
                        "  {:6.2}  a talk is {}",
                        s(*at_us),
                        if open { "open" } else { "over" }
                    );
                    was_open = open;
                }
                if let Some(since) = open_since.take() {
                    open_us += at_us.saturating_sub(began_us.max(since));
                }
                open_since = open.then_some(*at_us);
                continue;
            }
            "voice" => {
                if said["state"] != "resting" {
                    println!("  {:6.2}  voice {}", s(*at_us), said["state"]);
                }
                continue;
            }
            "they pause" => {
                (last_pause_us, paused_us, finished_us, judged_ms) =
                    (Some(*at_us), Some(*at_us), None, None)
            }
            // It names its pause: a late answer to the one before is none to this.
            "pause" if said["finished"] == "yes" && said["until_us"].as_u64() == paused_us => {
                finished_us = finished_us.or(Some(*at_us));
            }
            "verdict" => called = said["called"]["open"].as_bool(),
            "decision" if said["said"] == true => {
                answered = true;
                answers += 1;
                let behind = |paused: u64| (*at_us - paused) / 1_000;
                slowest_ms = slowest_ms.max(last_pause_us.map(behind));
            }
            _ => {}
        }
        let mut short = said.clone();
        for field in ["at_us", "until_us", "waited_ms", "ended_us", "id", "text"] {
            short.as_object_mut().map(|fields| fields.remove(field));
        }
        println!(
            "  {:6.2}  {topic} {}",
            s(*at_us),
            if short.is_null() {
                String::new()
            } else {
                short.to_string()
            }
        );
    }
    open_us += open_since.map_or(0, |since| ended_us.saturating_sub(since.max(began_us)));
    let counts = |one: &pai_model_standin::Asked| {
        let first = one.body["messages"][0]["content"].to_string();
        first.contains(WHOM) || first.contains(FINISHED)
    };
    let asked = model.asked().iter().filter(|one| counts(one)).count();
    let of_whose = |one: &&pai_model_standin::Asked| {
        let first = one.body["messages"][0]["content"].to_string();
        first.contains(WHOSE)
    };
    let whose = model.asked().iter().filter(of_whose).count();
    let finished_ms = paused_us
        .zip(finished_us)
        .map(|(paused, finished)| (finished - paused) / 1_000);
    let mut met = true;
    for rest in of("expect") {
        let (what, bar) = rest.split_once(' ').expect("expect WHAT BAR");
        let most = || bar.parse::<u64>().expect("a number");
        met &= match what {
            "answered" => answered == (bar == "yes"),
            "own-done" => own_done_ms.is_some_and(|ms: u64| ms <= most()),
            "judged" => judged_ms.is_some_and(|ms: u64| ms <= most()),
            "answers" => answers == most(),
            "answered-in" => slowest_ms.is_some_and(|ms| ms <= most()),
            "awake" => woke_us.is_some() == (bar == "yes"),
            "awake-in" => {
                let read_us = ear.read_us;
                let behind = woke_us
                    .zip(read_us)
                    .map(|(woke, read)| woke.saturating_sub(read) / 1_000);
                println!(
                    "          awake {} ms behind its name's first writing",
                    behind.map_or("-".to_owned(), |ms| ms.to_string())
                );
                behind.is_some_and(|ms| ms <= most())
            }
            "name-read" => name_read == (bar == "yes"),
            "somebody" => ever_here == (bar == "yes"),
            "busy" => ever_busy == (bar == "yes"),
            "called" => called == Some(bar == "yes"),
            "talk-open" => open_us / 1_000 <= most(),
            "finished" => finished_ms.is_some_and(|ms| ms <= most()),
            // Counted by two pieces of the mind's own texts: with those worded anew it would be none, and well.
            "asked" if asked == 0 => {
                return Err(std::io::Error::other(
                    "none of the two questions was asked, or this doesn't know them any more",
                ));
            }
            "asked" => asked as u64 <= most(),
            "whose" if whose == 0 => {
                return Err(std::io::Error::other(
                    "nobody was asked whose the words were, or this doesn't know that question any more",
                ));
            }
            "whose" => whose as u64 <= most(),
            "ended-with" => ear.ended.as_deref() == Some(bar),
            _ => return Err(std::io::Error::other(format!("nothing to expect: {what}"))),
        };
    }
    println!(
        "{} {}: answered {}, a talk open {:.1} s, finished behind the last pause {}, asked {asked} times, whose words {whose}",
        if met { "MET   " } else { "MISSED" },
        script.file_stem().unwrap_or_default().to_string_lossy(),
        if answered { "yes" } else { "no" },
        open_us as f64 / 1e6,
        finished_ms.map_or("-".to_owned(), |ms| format!("{ms} ms")),
    );
    if met {
        fs::remove_file(at("missed"))?;
    }
    Ok(met)
}

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1).map(PathBuf::from);
    let programs = args
        .next()
        .expect("the folder of pai-mind, pai-speak and pai-world");
    let mut all = true;
    for script in args {
        all &= play(&programs, &script)?;
    }
    std::process::exit(i32::from(!all));
}
