//! The arm calibrated from the app (#13226, `docs/setup.md`, "The arm calibrated from the app").
//!
//! One of the changes after setup that `pai-cloud` asks of root's helper (`pai-setup change`): its line says which way,
//! `{"arm": "quick" | "calibrate"}`. The body's own tool does it (`pai-body-measure calibrate`), and each step it says is
//! handed on to the app; by hand it is said aloud too, as both hands are on the lamp then. In order:
//! 1. lamp-update's lock, kept to the end: no update and no restart from the app starts the body meanwhile;
//! 2. the body stops, and folds as it does;
//! 3. the tool runs as the body's user, the app's `finish` and `cancel` going straight to it. That the app is gone is
//!    neither: the arm may be in somebody's hands;
//! 4. the body starts again, but never while the arm may be in somebody's hands: with a wrong zero an arm held upright can
//!    read as folded, and the body would swing it from there. So by hand [`LOOSE`] is there before the tool begins, and keeps
//!    where the arm lay from before its joints let go. `pai-body.service` doesn't start while it is there, whoever asks:
//!    this, the updater, or the servo port that comes back. A calibration that sees the arm lie there again lets go of it,
//!    and a lamp started anew has none;
//! 5. after a zero was set, the last step says whether the arm is up.
//!
//! The order is here, the effects behind [`Host`], so a test stops, moves and starts nothing.
use serde_json::{Value, json};
use std::{io, time::Duration};

mod lamp;
mod lines;
pub use lamp::Lamp;

/// There while the arm may be in somebody's hands: `SHOULDER,ELBOW`, where it lay before, and `0,0` until that is known, where
/// no arm lies. `pai-body.service` names it.
pub const LOOSE: &str = "/run/pai-setup-change/arm-loose";

/// The arm is up once the body has run this long without asking for a hand, and has this long for it: a fold and a wake
/// take it up to 109 s.
const UP_FOR: Duration = Duration::from_secs(8);
const START_MOST: Duration = Duration::from_secs(150);
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// Before the arm starts, whoever stands there has heard it, and the last words are said before this ends: each waited for
/// at most this long.
const SAID_WITHIN: Duration = Duration::from_secs(9);

const NOT_STOPPED: &str = "the lamp's arm program did not stop.";
const NOT_BEGUN: &str = "the lamp's calibration did not begin.";
const ENDED: &str = "the calibration ended by itself.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The arm stays folded.
    Quick,
    /// A person moves every joint.
    ByHand,
}

impl Way {
    /// The one `line` asks for, and nothing else in it.
    pub fn of(line: &str) -> Option<Self> {
        let asked: Value = serde_json::from_str(line.trim()).ok()?;
        [("quick", Self::Quick), ("calibrate", Self::ByHand)]
            .into_iter()
            .find(|(way, _)| asked == json!({ "arm": way }))
            .map(|(_, way)| way)
    }
}

/// How the body fares after its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    Starting,
    Up,
    /// It asks for a hand to set it straight.
    Asks,
    Failed,
}

/// What a calibration does outside its own order. The lamp's is [`Lamp`]; a test's records each call.
pub trait Host {
    fn now(&self) -> Duration;
    fn sleep(&mut self, pause: Duration);
    /// Holds lamp-update's lock from here on, or says why it can't be had: an update installs.
    fn hold_updates(&mut self) -> Result<(), String>;
    fn stop_body(&mut self) -> io::Result<()>;
    fn start_body(&mut self) -> io::Result<()>;
    fn body(&mut self) -> Body;
    /// Where the arm lay, shoulder and elbow, when it was given into somebody's hands ([`LOOSE`]).
    fn lay(&self) -> Option<[u16; 2]>;
    /// Keeps that, or lets go of it.
    fn keep_lay(&mut self, lay: Option<[u16; 2]>) -> io::Result<()>;
    /// The body's tool begins, on an arm that may have been given away before where it lay at `lay`.
    fn begin(&mut self, way: Way, lay: Option<[u16; 2]>) -> io::Result<()>;
    /// Its next line; `None` once it is over.
    fn line(&mut self) -> Option<String>;
    /// Its exit code, once it is over.
    fn ended(&mut self) -> Option<i32>;
    /// One line to the app. Nobody may be there any more.
    fn tell(&mut self, line: &Value);
    /// Said aloud as soon as what it says now is over, in place of anything that still waits. Not waited for.
    fn say(&mut self, words: String);
    /// Waits until all of it is said, at most `within`.
    fn said(&mut self, within: Duration);
    /// The lamp's language, one code.
    fn language(&self) -> String;
}

fn refused(why: &str, loose: bool) -> Value {
    json!({"event": "refused", "why": why, "loose": loose})
}

/// One calibration: every step told, up to the one that ends it.
pub fn run(way: Way, enabled: bool, host: &mut impl Host) {
    if !enabled {
        return host.tell(&refused(crate::change::OFF, false));
    }
    if let Err(why) = host.hold_updates() {
        return host.tell(&refused(&why, host.lay().is_some()));
    }
    // Whether the arm may be in somebody's hands: a calibration before this one was cut short, or it is given away now.
    let lay = host.lay();
    let mut loose = lay.is_some();
    let begun = match host.stop_body() {
        Ok(()) => hold_back(way, lay, host)
            .and_then(|()| host.begin(way, lay))
            .map_err(|error| (NOT_BEGUN, error)),
        Err(error) => Err((NOT_STOPPED, error)),
    };
    if let Err((why, error)) = begun {
        eprintln!("pai-setup: arm: {why} {error}");
        host.tell(&refused(why, loose));
        return back(host, loose);
    }
    let language = match way {
        Way::Quick => None,
        Way::ByHand => Some(host.language()),
    };
    let mut over = false;
    while let Some(line) = host.line() {
        let Ok(step) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match step["event"].as_str() {
            // Said before the joints let go, for this alone. Where the arm lay the first time stands.
            Some("lets_go") => {
                loose = true;
                if lay.is_none() {
                    let arm = serde_json::from_value(step["arm"].clone()).unwrap_or_default();
                    if let Err(error) = host.keep_lay(Some(arm)) {
                        // The body is held back all the same. A later quick run finds no arm that lies at 0,0.
                        eprintln!("pai-setup: arm: where it lies is not kept: {error}");
                    }
                }
                continue;
            }
            Some("loose") => loose = true,
            Some("nothing_to_do") => (loose, over) = (false, true),
            Some("refused") => (loose, over) = (step["loose"] != false, true),
            // The zero is set: it lies folded.
            Some("set") => loose = false,
            Some(_) => {}
            None => continue,
        }
        host.tell(&step);
        let words = language.as_deref().and_then(|code| lines::of(&step, code));
        if let Some(words) = words {
            host.say(words);
        }
    }
    let code = host.ended();
    if code == Some(0) && !loose {
        return up(host, language.as_deref());
    }
    if !over {
        eprintln!("pai-setup: arm: its tool ended with {code:?}, and no last step");
        host.tell(&refused(ENDED, loose));
    }
    back(host, loose);
    if language.is_some() {
        host.said(SAID_WITHIN);
    }
}

/// By hand the body is held back before the tool begins: whoever takes the arm as it gives way is quicker than any word of
/// it. Where that can't be kept, no joint is let go.
fn hold_back(way: Way, lay: Option<[u16; 2]>, host: &mut impl Host) -> io::Result<()> {
    match (way, lay) {
        (Way::ByHand, None) => host.keep_lay(Some([0, 0])),
        _ => Ok(()),
    }
}

/// The body back as it was, or held back.
fn back(host: &mut impl Host, loose: bool) {
    if loose {
        eprintln!("pai-setup: arm: the arm is loose: the body stays off");
    } else {
        start(host);
    }
}

/// The arm lies folded, in nobody's hands: the body starts.
fn start(host: &mut impl Host) {
    if let Err(error) = host.keep_lay(None) {
        eprintln!("pai-setup: arm: {LOOSE} stays, and holds the body back: {error}");
    }
    if let Err(error) = host.start_body() {
        eprintln!("pai-setup: arm: the body did not start: {error}");
    }
}

/// A zero was set: the arm lies folded with the hands off, and reads right. The body starts, and is waited for.
fn up(host: &mut impl Host, language: Option<&str>) {
    if let Some(code) = language {
        host.say(lines::line(lines::RIGHT, code));
        host.said(SAID_WITHIN);
    }
    host.tell(&json!({"event": "starting"}));
    start(host);
    let until = host.now() + START_MOST;
    let mut since = None;
    let failed = loop {
        host.sleep(LOOK_EVERY);
        let now = host.now();
        match host.body() {
            Body::Up if now - *since.get_or_insert(now) >= UP_FOR => break None,
            Body::Up => {}
            Body::Starting => since = None,
            Body::Asks => break Some("it asks for a hand"),
            Body::Failed => break Some("failed"),
        }
        if now >= until {
            break Some("it takes too long");
        }
    };
    let last = match failed {
        None => json!({"event": "up"}),
        // To the app the zero is set all the same.
        Some(why) => refused(
            &format!("The number is set, but the arm did not start ({why})."),
            false,
        ),
    };
    host.tell(&last);
    if let Some(code) = language {
        let words = if failed.is_none() {
            lines::UP
        } else {
            lines::NOT_UP
        };
        host.say(lines::line(words, code));
        host.said(SAID_WITHIN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A lamp of paper: what its tool says, how it ends and how the body fares, a second a look, and all that was done.
    #[derive(Default)]
    struct Paper {
        now: Duration,
        updating: bool,
        stuck: bool,
        no_tool: bool,
        /// Nothing can be kept on it.
        full: bool,
        lines: VecDeque<&'static str>,
        code: Option<i32>,
        body: VecDeque<Body>,
        lay: Option<[u16; 2]>,
        language: &'static str,
        did: Vec<String>,
    }

    impl Host for Paper {
        fn now(&self) -> Duration {
            self.now
        }
        fn sleep(&mut self, pause: Duration) {
            self.now += pause;
        }
        fn hold_updates(&mut self) -> Result<(), String> {
            match self.updating {
                true => Err("an update installs".into()),
                false => Ok(()),
            }
        }
        fn stop_body(&mut self) -> io::Result<()> {
            self.did.push("stop".into());
            match self.stuck {
                true => Err(io::Error::other("stuck")),
                false => Ok(()),
            }
        }
        fn start_body(&mut self) -> io::Result<()> {
            self.did.push("start".into());
            Ok(())
        }
        fn body(&mut self) -> Body {
            match self.body.len() {
                0 | 1 => *self.body.front().unwrap_or(&Body::Up),
                _ => self.body.pop_front().unwrap(),
            }
        }
        fn lay(&self) -> Option<[u16; 2]> {
            self.lay
        }
        fn keep_lay(&mut self, lay: Option<[u16; 2]>) -> io::Result<()> {
            if self.full && lay.is_some() {
                return Err(io::ErrorKind::StorageFull.into());
            }
            if self.lay != lay {
                self.did.push(match lay {
                    Some(lay) => format!("held back, {lay:?}"),
                    None => "let go".into(),
                });
            }
            self.lay = lay;
            Ok(())
        }
        fn begin(&mut self, way: Way, lay: Option<[u16; 2]>) -> io::Result<()> {
            if self.no_tool {
                return Err(io::ErrorKind::NotFound.into());
            }
            let after = lay.map(|lay| format!(" after {lay:?}"));
            self.did
                .push(format!("{way:?}{}", after.unwrap_or_default()));
            Ok(())
        }
        fn line(&mut self) -> Option<String> {
            self.lines.pop_front().map(str::to_owned)
        }
        fn ended(&mut self) -> Option<i32> {
            self.code
        }
        fn tell(&mut self, line: &Value) {
            let why = line["why"].as_str().map(|why| format!(" {why}"));
            let event = line["event"].as_str().unwrap();
            self.did
                .push(format!("> {event}{}", why.unwrap_or_default()));
        }
        fn say(&mut self, words: String) {
            self.did.push(format!("\"{words}\""));
        }
        fn said(&mut self, _: Duration) {
            self.did.push("(said)".into());
        }
        fn language(&self) -> String {
            self.language.into()
        }
    }

    const LETS_GO: &str = r#"{"event":"lets_go","arm":[1057,2049]}"#;
    const GIVEN: &str = r#"{"event":"loose"}"#;
    const SET: &str = r#"{"event":"set","joint":"shoulder","was":1057,"now":2067}"#;

    fn ran(way: Way, mut lamp: Paper) -> Vec<String> {
        run(way, true, &mut lamp);
        lamp.did
    }

    /// Its line says which way, and nothing else.
    #[test]
    fn its_line_names_the_way() {
        assert_eq!(Way::of(r#"{"arm":"quick"}"#), Some(Way::Quick));
        assert_eq!(Way::of("{\"arm\": \"calibrate\"}\n"), Some(Way::ByHand));
        for line in [
            "",
            "quick",
            r#"{"arm":"all"}"#,
            r#"{"way":"quick"}"#,
            r#"{"arm":"quick","person_name":"Lan"}"#,
        ] {
            assert_eq!(Way::of(line), None, "{line}");
        }
    }

    /// The quick way says nothing aloud. A zero set, the body starts and is waited for until it has stood on its own for
    /// eight seconds.
    #[test]
    fn a_set_zero_starts_the_body_and_waits_for_it() {
        let lamp = |body: &[Body]| Paper {
            lines: [SET, r#"{"event":"numbers","text":"For support: "}"#].into(),
            code: Some(0),
            body: body.iter().copied().collect(),
            ..Paper::default()
        };
        let before = ["stop", "Quick", "> set", "> numbers", "> starting", "start"];
        let up = ran(Way::Quick, lamp(&[Body::Starting, Body::Up]));
        assert_eq!(up, [&before[..], &["> up"]].concat());
        for (body, why) in [
            (
                &[Body::Starting, Body::Up, Body::Asks][..],
                "it asks for a hand",
            ),
            (&[Body::Starting, Body::Failed], "failed"),
            (&[Body::Starting], "it takes too long"),
            (&[Body::Up, Body::Starting], "it takes too long"),
        ] {
            let said = ran(Way::Quick, lamp(body));
            assert_eq!(said[..before.len()], before);
            let last = format!("> refused The number is set, but the arm did not start ({why}).");
            assert_eq!(said[before.len()..], [last]);
        }
    }

    /// By hand every step is said too, in the lamp's language, and the arm starts only once whoever stands there has
    /// heard it.
    #[test]
    fn by_hand_each_step_is_said() {
        let said = ran(
            Way::ByHand,
            Paper {
                lines: [
                    LETS_GO,
                    GIVEN,
                    r#"{"event":"done","joint":"elbow","left":["head"]}"#,
                    "no step of ours",
                    r#"{"event":"done","joint":"head","left":[]}"#,
                    r#"{"event":"all_done"}"#,
                    SET,
                ]
                .into(),
                code: Some(0),
                language: "da\n",
                ..Paper::default()
            },
        );
        // Held back before the tool begins, and let go of before the body starts.
        let held = ["held back, [0, 0]", "ByHand", "held back, [1057, 2049]"];
        assert_eq!(said[0..5], [&["stop"], &held[..], &["> loose"]].concat());
        assert!(said[5].starts_with("\"Min arm er løs nu."), "{said:?}");
        assert_eq!(said[6], "> done");
        assert_eq!(said[7], "\"Færdig med albuen. Mangler endnu: hovedet.\"");
        assert_eq!(said[8..10], ["> done", "> all_done"]);
        assert_eq!(said[11], "> set");
        assert!(said[12].starts_with("\"Min arm passer igen."));
        let starts = ["(said)", "> starting", "let go", "start", "> up"];
        assert_eq!(said[13..18], starts);
        assert!(said[18].starts_with("\"Færdig."));
        assert_eq!(said[19..], ["(said)"]);
    }

    /// Nothing changed, the body starts again. With the arm in somebody's hands it never does, whoever asks: where it lay is
    /// kept until a calibration has seen it lie there again.
    #[test]
    fn the_body_never_starts_under_a_loose_arm() {
        const CANCELLED: &str = r#"{"event":"refused","why":"cancelled.","loose":true}"#;
        const NOTHING: &str = r#"{"event":"nothing_to_do"}"#;
        const MOVES: &str = r#"{"event":"refused","why":"it moves.","loose":false}"#;
        const HELD: &str = r#"{"event":"refused","why":"it is up.","loose":true}"#;
        let own_end = format!("> refused {ENDED}");
        let there = Some([1_057, 2_049]);
        for (way, before, lines, code, starts, last) in [
            (
                Way::Quick,
                None,
                vec![NOTHING],
                Some(10),
                true,
                "> nothing_to_do",
            ),
            (
                Way::Quick,
                None,
                vec![MOVES],
                Some(2),
                true,
                "> refused it moves.",
            ),
            (Way::Quick, None, vec![], None, true, &own_end),
            (
                Way::ByHand,
                None,
                vec![LETS_GO, GIVEN, NOTHING],
                Some(10),
                true,
                "> nothing_to_do",
            ),
            // Taken before the word.
            (
                Way::ByHand,
                None,
                vec![LETS_GO, HELD],
                Some(2),
                false,
                "> refused it is up.",
            ),
            (
                Way::ByHand,
                None,
                vec![MOVES],
                Some(2),
                true,
                "> refused it moves.",
            ),
            (
                Way::ByHand,
                None,
                vec![LETS_GO, GIVEN, CANCELLED],
                Some(2),
                false,
                "> refused cancelled.",
            ),
            (
                Way::ByHand,
                None,
                vec![LETS_GO, GIVEN],
                None,
                false,
                &own_end,
            ),
            // After one cut short: only once the tool has seen it lie there.
            (
                Way::Quick,
                there,
                vec![HELD],
                Some(2),
                false,
                "> refused it is up.",
            ),
            (Way::Quick, there, vec![], None, false, &own_end),
            (
                Way::Quick,
                there,
                vec![MOVES],
                Some(2),
                true,
                "> refused it moves.",
            ),
            (
                Way::Quick,
                there,
                vec![NOTHING],
                Some(10),
                true,
                "> nothing_to_do",
            ),
            (
                Way::ByHand,
                there,
                vec![CANCELLED],
                Some(2),
                false,
                "> refused cancelled.",
            ),
            (
                Way::ByHand,
                there,
                vec![LETS_GO, GIVEN, CANCELLED],
                Some(2),
                false,
                "> refused cancelled.",
            ),
        ] {
            let mut lamp = Paper {
                lines: lines.iter().copied().collect(),
                code,
                lay: before,
                ..Paper::default()
            };
            run(way, true, &mut lamp);
            let did = &lamp.did;
            let started = did.iter().filter(|step| *step == "start").count();
            assert_eq!(started, usize::from(starts), "{lines:?} {code:?}: {did:?}");
            assert_eq!(lamp.lay.is_none(), starts, "{did:?}");
            // By hand the last words are said before this ends, the body started without waiting for them.
            assert_eq!(
                did.last().unwrap() == "(said)",
                way == Way::ByHand,
                "{did:?}"
            );
            let told: Vec<_> = did.iter().filter(|step| step.starts_with('>')).collect();
            assert_eq!(told.last().unwrap().as_str(), last, "{did:?}");
            assert_eq!(told.iter().filter(|step| **step == last).count(), 1);
        }
    }

    /// Where the arm lay the first time stands: a second calibration by hand may begin with it held up.
    #[test]
    fn where_it_lay_first_is_kept() {
        let mut lamp = Paper {
            lines: [r#"{"event":"lets_go","arm":[2100,2900]}"#].into(),
            lay: Some([1_057, 2_049]),
            ..Paper::default()
        };
        run(Way::ByHand, true, &mut lamp);
        assert_eq!(lamp.lay, Some([1_057, 2_049]));
        assert_eq!(lamp.did[1], "ByHand after [1057, 2049]");
    }

    /// The helper's unit as this needs it, and the body's: whoever starts it, it stays off while the arm is loose.
    #[test]
    fn the_units_have_what_it_needs() {
        let helper = include_str!("../../../deploy/product/pai-setup-change@.service");
        let writes = |path: &str| {
            let lines = helper
                .lines()
                .filter(|line| line.starts_with("ReadWritePaths="));
            lines
                .flat_map(|line| line["ReadWritePaths=".len()..].split(' '))
                .any(|given| given.trim_start_matches('-') == path)
        };
        for path in [
            "/run/pai-bus",
            "/run/pai-locks",
            "/run/pai-setup-change",
            "/var/lib/lampos-update",
        ] {
            assert!(writes(path), "{path}");
        }
        let speaks = pai_msgs::ActAskReply::PARTS.contains(&"pai-setup-change@.service");
        assert!(speaks);
        let body = include_str!("../../../deploy/product/pai-body.service");
        assert!(body.contains(&format!("\nConditionPathExists=!{LOOSE}\n")));
        assert!(LOOSE.starts_with("/run/pai-setup-change/"));
    }

    /// Refused before anything moves: the changes off, an update at work. A body that doesn't stop, or a tool that isn't
    /// there, leaves the lamp as it was.
    #[test]
    fn what_cannot_begin_changes_nothing() {
        let mut off = Paper::default();
        run(Way::Quick, false, &mut off);
        assert_eq!(off.did, [format!("> refused {}", crate::change::OFF)]);
        let updating = Paper {
            updating: true,
            ..Paper::default()
        };
        assert_eq!(ran(Way::ByHand, updating), ["> refused an update installs"]);
        let stuck = Paper {
            stuck: true,
            ..Paper::default()
        };
        let said = format!("> refused {NOT_STOPPED}");
        assert_eq!(ran(Way::ByHand, stuck), ["stop", said.as_str(), "start"]);
        let no_tool = Paper {
            no_tool: true,
            ..Paper::default()
        };
        let said = format!("> refused {NOT_BEGUN}");
        assert_eq!(ran(Way::Quick, no_tool), ["stop", said.as_str(), "start"]);
        // By hand no joint is let go where the body can't be held back.
        let full = Paper {
            full: true,
            ..Paper::default()
        };
        assert_eq!(ran(Way::ByHand, full), ["stop", said.as_str(), "start"]);
        let no_tool = Paper {
            no_tool: true,
            ..Paper::default()
        };
        let did = ["stop", "held back, [0, 0]", &said, "let go", "start"];
        assert_eq!(ran(Way::ByHand, no_tool), did);
        // Nor does it start a body that was held back before.
        let held = Paper {
            stuck: true,
            lay: Some([1_057, 2_049]),
            ..Paper::default()
        };
        let said = format!("> refused {NOT_STOPPED}");
        assert_eq!(ran(Way::Quick, held), ["stop", said.as_str()]);
    }
}
