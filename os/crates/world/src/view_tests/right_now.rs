//! The moments `os/tools/now-count` asks about, each played second by second into [`World`] as the
//! senses say it, so that a page holds what `pai-world` itself makes of it and nothing written by hand.
use super::*;

/// A moment as it goes: what the senses say again each second, until it is changed.
struct Moment {
    run: Replay,
    at: u64,
    /// Who is in view, by the eyes' id, how near, and memory's id for those the eyes know.
    faces: Vec<(&'static str, f32, Option<&'static str>)>,
    nobody_s: u32,
    /// Since when somebody has sat at the desk.
    sits: Option<u64>,
    stand: (&'static str, u32, u64),
    muted: bool,
    room: &'static str,
    /// The music's sureness.
    music: f32,
    light: Value,
    lines: u32,
}

const MINH: &str = "p-00000000000000a1";
const MIN: u64 = 60;
const AFTERNOON: u64 = 1_798_446_000_000;
const MORNING: u64 = 1_798_420_200_000;

impl Moment {
    fn new() -> Self {
        Self {
            run: Replay::new(),
            at: T0,
            faces: Vec::new(),
            nobody_s: 0,
            sits: None,
            stand: ("standing", 100, T0 - S),
            muted: false,
            room: "quiet",
            music: 0.0,
            light: json!({"on": true, "colour": "warm", "level": 2}),
            lines: 0,
        }
    }

    /// Lets `seconds` go by.
    fn wait(&mut self, seconds: u64) -> &mut Self {
        for _ in 0..seconds {
            self.at += S;
            let at = self.at;
            self.nobody_s = if self.faces.is_empty() {
                self.nobody_s + 1
            } else {
                0
            };
            let faces: Vec<_> = (self.faces.iter())
                .map(|(id, height, _)| face_json(id, *height, true, Some("no")))
                .collect();
            let known = self.faces.iter().filter_map(|(id, _, person)| {
                Some(crate::known::KnownFace {
                    face: (*id).to_owned(),
                    person: (*person)?.to_owned(),
                })
            });
            self.run.world.known_faces(known.collect());
            if self.faces.iter().any(|(_, _, person)| person.is_some()) {
                let level = json!({"level": "regular"});
                self.run.feed(Input::Familiar, "eyes", at, level);
            }
            let nobody_s = self.nobody_s;
            self.run.feed(
                Input::Presence,
                "eyes",
                at,
                json!({"someone": nobody_s < 20, "someone_now": nobody_s == 0, "nobody_s": nobody_s}),
            );
            self.run
                .feed(Input::Faces, "eyes", at, json!({ "faces": faces }));
            // As the eyes count a sitting: from who came first, a short look away forgiven.
            match nobody_s {
                0 => _ = self.sits.get_or_insert(at),
                120.. => self.sits = None,
                _ => {}
            }
            let sat = self.sits.map(|since| (at - since) / S);
            let desk = json!({"state": if sat.is_some() { "at_desk" } else { "away" },
                "for_s": 1, "sitting_s": sat.unwrap_or(0), "baseline": true});
            self.run.feed(Input::Desk, "eyes", at, desk);
            let (stand, share, since) = self.stand;
            self.run.feed(
                Input::Posture,
                "posture",
                at,
                json!({"stand": stand, "share": share, "moving": false, "at_us": at, "since_us": since,
                    "aim": {"yaw_rad": 0.0, "pitch_rad": 0.0}}),
            );
            self.run
                .feed(Input::Mute, "voice", at, json!({"muted": self.muted}));
            self.run
                .feed(Input::Room, "voice", at, json!({"state": self.room}));
            self.run.voice(at, "resting");
            let mut heard = sound(at, 0.0, pai_msgs::OwnVoiceEvidence::Clear);
            heard["scores"]["music"] = json!(self.music);
            if self.music > 0.6 {
                heard["styles"] = json!(["jazz", "classical", "rock", "hip_hop"]);
            }
            self.run.feed(Input::Sound, "ears", at, heard);
            let light = self.light.clone();
            self.run.feed(Input::LightShow, "light", at, json!({}));
            self.run.feed(Input::LightState, "ring", at, light.clone());
            self.run.feed(Input::LightDrawn, "ring", at, light);
            self.run.world.view(at, false);
            self.run.world.happened();
        }
        self
    }

    fn comes(&mut self, id: &'static str, near: f32, person: Option<&'static str>) -> &mut Self {
        self.faces.push((id, near, person));
        self
    }

    fn goes(&mut self, id: &str) -> &mut Self {
        self.faces.retain(|(face, _, _)| *face != id);
        self
    }

    /// Somebody in view says it, to the lamp or not: the line's id.
    fn says(&mut self, face: &str, words: &str, to_the_lamp: bool) -> String {
        self.lines += 1;
        let id = format!("l-{}", self.lines);
        // By its name, as the judge then asks nobody whom it was said to.
        let words = if to_the_lamp {
            format!("Hey Lamp, {words}")
        } else {
            words.to_owned()
        };
        let mut line = over(&id, Some(&words), self.at);
        line["who"] = json!(1);
        line["face"] = json!(face);
        line["faced"] = json!(true);
        self.run.feed(Input::HearingLine, "voice", self.at, line);
        self.run.feed(
            Input::Verdict,
            "call",
            self.at,
            verdict(&id, to_the_lamp, true, self.at),
        );
        id
    }

    fn answers(&mut self, line: &str, words: &str) -> &mut Self {
        let said = spoke(words, Some(line), &format!("a-{line}"), false);
        self.run.feed(Input::Line, "voice", self.at + S, said);
        self
    }

    /// An act of the lamp's that was over now.
    fn did(&mut self, what: &str, cause: &str, outcome: &str, by: Option<&str>) -> &mut Self {
        let mut end = told(
            "body",
            &format!("d-{}", self.at),
            Some(cause),
            what,
            outcome,
            self.at,
        );
        if let Some(by) = by {
            end["by"] = json!(by);
            end["why"] = json!("user_interrupted");
        }
        self.run.ended("body", self.at, end);
        self
    }

    fn sudden(&mut self) -> &mut Self {
        let heard = json!({"peak_db": -18.1, "floor_db": -52.7, "loud_ms": 60, "short": true, "ago_ms": 300});
        self.run.feed(Input::Sudden, "ears", self.at, heard);
        self
    }

    /// The page: the view as it is sent, and the clock it is told by.
    fn page(&mut self, name: &str) -> Value {
        assert_eq!(self.run.counts.unreadable, 0, "{name}");
        let happened = self.run.world.happened();
        let view = self.run.world.view(self.at, false);
        view.check().unwrap();
        let mut world = serde_json::to_value(&view).unwrap();
        world["happened"] = serde_json::to_value(happened).unwrap();
        // Twenty past three in the afternoon, or ten past eight in the morning, in Vietnam.
        let wall_ms = if name == "the morning" {
            MORNING
        } else {
            AFTERNOON
        };
        json!({"page": name, "now_us": self.at, "wall_ms": wall_ms, "world": world})
    }
}

/// Somebody at the desk for 40 minutes, alone with the lamp, which danced for them and then did
/// something by itself.
fn at_the_desk() -> Value {
    let mut now = Moment::new();
    now.comes("f1", 0.3, Some(MINH)).wait(5);
    now.goes("f1").wait(3 * 60 * MIN);
    now.comes("f2", 0.3, Some(MINH)).wait(28 * MIN);
    let line = now.says("f2", "the deck has to go out at five.", true);
    now.answers(&line, "At five. Got it.").wait(9 * MIN);
    let line = now.says("f2", "do a little dance for me.", true);
    now.answers(&line, "Here we go!").wait(6);
    now.did("act.dance", &line, "did", None).wait(84);
    now.did("act.curious", "t-1.40", "did", None).wait(90);
    now.page("at the desk")
}

/// Two in view: one for 20 minutes, one new for a minute, who said something to the first.
fn two_people() -> Value {
    let mut now = Moment::new();
    now.comes("f1", 0.3, Some(MINH)).wait(15 * MIN);
    let line = now.says("f1", "I'm taking the bus at six.", true);
    now.answers(&line, "Six it is.").wait(4 * MIN);
    now.comes("f2", 0.2, None).wait(40);
    now.says("f2", "Can you close the window? It's cold.", false);
    now.wait(20);
    now.page("two people")
}

/// Back after 25 minutes, in which somebody else looked in and something fell.
fn back_again() -> Value {
    let mut now = Moment::new();
    now.comes("f1", 0.3, Some(MINH)).wait(30 * MIN);
    now.goes("f1").wait(8 * MIN);
    now.comes("f2", 0.25, None).wait(MIN);
    now.says("f2", "Is nobody here?", false);
    now.wait(MIN);
    now.goes("f2").wait(3 * MIN);
    now.did("act.stretch", "t-1.61", "did", None).wait(2 * MIN);
    now.sudden().wait(10 * MIN);
    now.comes("f3", 0.3, Some(MINH)).wait(30);
    now.page("back again")
}

/// Something fell just now, and something before it.
fn a_noise() -> Value {
    let mut now = Moment::new();
    now.comes("f1", 0.3, Some(MINH)).wait(26 * MIN);
    now.sudden().wait(2 * MIN);
    let laugh = sound(now.at, 0.3, pai_msgs::OwnVoiceEvidence::Clear);
    now.run.feed(Input::Sound, "ears", now.at, laugh);
    now.wait(112);
    now.sudden().wait(8);
    now.page("a noise")
}

/// Music for ten minutes, two people talking, and the lamp swaying by itself.
fn music_on() -> Value {
    let mut now = Moment::new();
    now.comes("f1", 0.3, Some(MINH))
        .comes("f2", 0.25, None)
        .wait(20 * MIN);
    (now.music, now.room) = (0.9, "busy");
    now.wait(580);
    let sway = json!({"id": "d-t-1", "kind": "move", "status": "started", "what": "act.sway",
        "cause": "t-1.77", "at_us": now.at, "took_ms": 5});
    now.run.feed(Input::Progress, "act", now.at, sway);
    now.wait(20);
    now.page("music on")
}

/// Folded because it was asked to, its light somebody's own, its dance stopped, its head stroked.
fn asked_to() -> Value {
    let mut now = Moment::new();
    now.comes("f1", 0.3, Some(MINH)).wait(20 * MIN);
    let line = now.says("f1", "make your light blue.", true);
    now.light = json!({"on": true, "colour": "blue", "level": 3});
    now.answers(&line, "Blue it is.").wait(2);
    now.did("light.blue", &line, "did", None).wait(5 * MIN);
    let line = now.says("f1", "dance for me.", true);
    now.answers(&line, "Watch this!").wait(4);
    let stop = now.says("f1", "stop.", true);
    now.did("act.dance", &line, "cut", Some("person")).wait(MIN);
    let line = now.says("f1", "fold up, please.", true);
    now.answers(&line, "Okay, down I go.").wait(4);
    now.stand = ("folded", 0, now.at);
    now.did("move.fold", &line, "did", None).wait(2 * MIN);
    now.run.feed(
        Input::Touch,
        "controls",
        now.at,
        touch_event(TouchGesture::Stroke, true),
    );
    now.wait(45);
    assert!(stop.starts_with("l-"));
    now.page("asked to")
}

/// The first one in the morning, after a night with one sound in it.
fn the_morning() -> Value {
    let mut now = Moment::new();
    now.comes("f1", 0.3, Some(MINH)).wait(10 * MIN);
    now.stand = ("folded", 0, now.at);
    now.goes("f1").wait(5 * 60 * MIN);
    now.sudden().wait(4 * 60 * MIN);
    now.comes("f2", 0.3, Some(MINH)).wait(20);
    now.stand = ("standing", 100, now.at);
    now.wait(100);
    now.page("the morning")
}

/// Muted for a quarter of an hour, and heard again since.
fn was_muted() -> Value {
    let mut now = Moment::new();
    now.comes("f1", 0.3, Some(MINH)).wait(40 * MIN);
    now.muted = true;
    now.wait(15 * MIN);
    now.muted = false;
    now.wait(MIN);
    let line = now.says("f1", "you can listen again.", true);
    now.answers(&line, "I'm all ears.").wait(4 * MIN);
    now.page("was muted")
}

/// The room went dark three minutes ago (`eyes/light`, which `pai-world` doesn't read).
fn gone_dark() -> Value {
    let mut now = Moment::new();
    now.comes("f1", 0.3, Some(MINH)).wait(20 * MIN);
    now.page("gone dark")
}

/// It told somebody something, who has left since, and a move of its own failed.
fn it_said() -> Value {
    let mut now = Moment::new();
    now.comes("f1", 0.3, Some(MINH))
        .comes("f2", 0.25, None)
        .wait(15 * MIN);
    let line = now.says("f2", "when is the meeting?", true);
    now.answers(&line, "You told me it's at three.").wait(MIN);
    now.goes("f2").wait(MIN);
    let line = now.says("f1", "give me a wiggle.", true);
    now.answers(&line, "Like this!").wait(2);
    now.did("act.happy_wiggle", &line, "failed", None).wait(50);
    now.page("it said")
}

/// Not a check: adds the pages to `$NOW_PAGES`, one line of JSON each, for `pai-mind`'s
/// `the_requests_for_the_now_count`.
#[test]
#[ignore = "writes the pages os/tools/now-count asks about"]
fn the_pages_for_the_now_count() {
    use std::io::Write;
    let mut out =
        std::fs::File::create_new(std::env::var("NOW_PAGES").expect("a new file")).unwrap();
    for page in [
        at_the_desk(),
        two_people(),
        back_again(),
        a_noise(),
        music_on(),
        asked_to(),
        the_morning(),
        was_muted(),
        gone_dark(),
        it_said(),
    ] {
        writeln!(out, "{page}").unwrap();
    }
}
