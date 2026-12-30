//! The cases of when it asks its model (`os/tools/brain-counts/when-to-ask/when_to_ask.py`, #13196, 30 December), played to the stream itself: each fact comes as this
//! program is told it, a thought takes four seconds and a small look one. What a case wants is the case's own. Not every fact there has a message: which cases are left
//! out, and why, stands in [`left_out`].
use super::*;
use crate::waits::On;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

const CASES: &str = include_str!("cases.json");
/// The first thought, as it starts, is out of the way by then.
const FROM_S: f64 = 20.0;
const TAKES_US: u64 = 4_000_000;

#[derive(Clone, Deserialize)]
struct Fact {
    id: String,
    at: f64,
    what: String,
    kind: String,
    known: Option<f64>,
    of: String,
    waits_for: String,
    due: Option<f64>,
    sways: bool,
    small: bool,
    talks: bool,
    meant: bool,
    talk_over: bool,
    puts_right: String,
    later_of: String,
    more: bool,
    half_of: String,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    by: String,
    facts: Vec<Fact>,
    lasts: f64,
    acts: BTreeMap<String, f64>,
    due: Vec<Value>,
    most: usize,
    cut: Vec<usize>,
    away: Vec<f64>,
    unsure: BTreeMap<String, usize>,
    says: BTreeMap<String, Vec<Fact>>,
    lost: BTreeMap<String, usize>,
    anew: Option<f64>,
    does: BTreeMap<String, Value>,
}

/// Why a case can't be played here.
fn left_out(case: &Case) -> Option<&'static str> {
    let has = |of: &dyn Fn(&Fact) -> bool| case.facts.iter().any(of);
    if case.anew.is_some() || has(&|fact| fact.id == "gap") {
        return Some("a start anew: a scene's");
    }
    if !case.lost.is_empty() {
        return Some("a text that lacks what it was to hold: no way to make one here");
    }
    if !case.unsure.is_empty()
        || case
            .says
            .values()
            .flatten()
            .any(|fact| fact.kind == "place")
        || has(&|fact| fact.kind == "worded")
    {
        return Some("the look's own, or its own words: tests/found_before.rs");
    }
    if case.facts.iter().all(|fact| fact.kind == "seen")
        || has(&|fact| fact.small && fact.kind == "seen")
        || has(&|fact| fact.what.contains("a spot"))
    {
        return Some("held against pictures: tests/found_before.rs, another.rs");
    }
    if has(&|fact| !fact.half_of.is_empty() && fact.kind == "tone")
        || has(&|fact| fact.id == "silence" || fact.kind == "no answer")
    {
        return Some("a line's own questions: `pai-mind`'s");
    }
    if has(&|fact| fact.waits_for == "air") {
        return Some("a skill's wait: piece 2");
    }
    if has(&|fact| fact.kind == "quiet" && !fact.talk_over) {
        return Some("what it kept: `door-kept`, `door-phone`");
    }
    None
}

type Asked = (u64, String, tokio::sync::mpsc::Sender<Piece>);

/// A model that answers when it's told to.
#[derive(Default)]
struct Held(Mutex<Vec<Asked>>);

impl Model for Held {
    fn ask(&self, ask: pai_mind::model::Ask) -> tokio::sync::mpsc::Receiver<Piece> {
        let (tx, rx) = tokio::sync::mpsc::channel(4);
        let words = serde_json::to_string(ask.messages.last().unwrap()).unwrap();
        let whole = ask.what == "a thought";
        self.0.lock().unwrap().push((u64::from(whole), words, tx));
        rx
    }
}

/// `hand`: whether one lies there, since when that is so, and its number.
fn desk((hand, since_us, contact): (bool, u64, u64)) -> View {
    let gesture = if hand { "touch" } else { "tap" };
    let touch = json!({"stamp": {"clock_id": "c", "at_us": 1, "sequence": 1}, "session_id": "s", "reader_session_id": "r", "enabled": true, "source": "head", "name": "head",
        "contact_id": contact, "gesture": gesture, "when_speaking": "stop", "when_quiet": "notice", "when_asleep": null, "began_us": 1, "observed_us": 1, "released_us": null,
        "active_mask": 1, "active_names": ["head"], "position": null, "toward_pad": null, "distance": 0.0, "speed": 0.0});
    let world = json!({"room": "quiet", "here": {"someone": true}, "air": {"feel": "fresh"}, "signals": {"head": {"hand": hand, "since_us": since_us}, "touch": touch},
        "people": [{"track": "t-1", "visit": {"id": "v-1"}, "facing": false}]});
    View {
        now: pai_mind::now::Now::of(&world),
        world,
        ..awake()
    }
}

/// What `pai-thought` is told of a fact (`main.rs`, `happened` and beside it).
fn told(fact: &Fact, at_us: u64) -> Fresh {
    let event = |name: &str| format!("{name} ({})", fact.id);
    let mut fresh = Fresh::default();
    let begins = |fresh: &mut Fresh, name: &str| {
        fresh.events.push(event(name));
        (fresh.begins, fresh.stirred, fresh.to_look_at) = (true, true, true);
    };
    match fact.kind.as_str() {
        "comes" => begins(&mut fresh, "arrived"),
        "goes" => begins(&mut fresh, "left"),
        "danger" => begins(&mut fresh, "sudden_sound"),
        "touch" if fact.half_of.is_empty() && !fact.later_of.is_empty() => {
            fresh.own.push(event("petted"))
        }
        "touch" if !fact.half_of.is_empty() => {}
        "touch" => {
            fresh.own.push(event("touch"));
            fresh.touched = Some(at_us);
        }
        "talk" => {
            fresh = judged(at_us, &fact.id);
            fresh.said_to = vec![(format!("line-{at_us}"), pai_msgs::SaidTo::Person)];
        }
        // One the talk answers, and one it doesn't: a line for it, and that the talk is over once it has been answered.
        "words" | "voice" | "reading" => {
            let line = by_name(&fact.id);
            fresh = Fresh {
                called: line.called,
                named: line.named,
                ..heard_words(&fact.id, &fact.id)
            };
            if fact.kind == "words" && !fact.talks {
                begins(&mut fresh, "conversation_over");
            }
        }
        "quiet" if fact.talk_over => begins(&mut fresh, "conversation_over"),
        "own" | "timer" | "unanswered" => fresh.did.push(crate::stream::Did {
            at_us,
            ask: "run-1-0".into(),
            what: fact.id.clone(),
            went: if fact.meant {
                "did, your ask".into()
            } else {
                "cut, your ask".into()
            },
        }),
        "seen" => {
            fresh.finds = true;
            fresh.looked = vec![(at_us, format!("new: {}", fact.id))];
        }
        "who" => {
            fresh.own.push(event("known"));
            fresh.begins = true;
        }
        "near" | "sound" => fresh.own.push(event("near")),
        _ => fresh.own.push(event(&fact.kind)),
    }
    fresh
}

/// The line `waits for:` of a wait, by the program's own names.
fn line(waits: &[Fact]) -> String {
    let mut parts = Vec::new();
    for wait in waits {
        match (wait.due, wait.waits_for.as_str()) {
            (Some(due), "") => parts.push(format!(
                "again in {}",
                ((due - wait.at) / 60.0).round().max(1.0)
            )),
            (Some(due), "who") => parts.push(format!(
                "at {:02}:{:02} whether {}",
                10 + (due / 3600.0) as u32,
                (due / 60.0) as u32 % 60,
                wait.id
            )),
            (_, "who") => parts.push(On::Another.name().into()),
            (_, of) => parts.push(of.into()),
        }
    }
    parts.join("; ")
}

/// Merges what comes in one look.
fn both(mut one: Fresh, mut other: Fresh) -> Fresh {
    one.events.append(&mut other.events);
    one.own.append(&mut other.own);
    one.did.append(&mut other.did);
    one.looked.append(&mut other.looked);
    one.lines.append(&mut other.lines);
    one.line_ids.append(&mut other.line_ids);
    one.heard.append(&mut other.heard);
    one.called.append(&mut other.called);
    one.said_to.append(&mut other.said_to);
    one.named.append(&mut other.named);
    one.came.append(&mut other.came);
    one.begins |= other.begins;
    one.stirred |= other.stirred;
    one.finds |= other.finds;
    one.touched = one.touched.max(other.touched);
    one.worded |= other.worded;
    one.to_look_at |= other.to_look_at;
    one
}

/// What is wrong with it, in words, and how many thoughts it asked for.
async fn played(case: &Case) -> (Vec<String>, usize) {
    let model = std::sync::Arc::new(Held::default());
    let as_model: std::sync::Arc<dyn Model> = model.clone();
    let mut stream = Stream::new(as_model, "opening".into())
        .marked("run")
        .only_for_what_it_waits_for();
    let at = |s: f64| ((s + FROM_S) * 1e6) as u64;
    let mut facts: Vec<Fact> = case.facts.clone();
    facts.sort_by(|a, b| a.known.unwrap_or(a.at).total_cmp(&b.known.unwrap_or(b.at)));
    let mut facts = std::collections::VecDeque::from(facts);
    let (mut thoughts, mut running, mut hand, mut seen) =
        (Vec::new(), None::<(u64, usize)>, (false, 0, 0), 0);
    // What a person asked for is noted by the talk, and stands in the list of what waits: here its first thought says it.
    let wishes: Vec<Fact> = case
        .facts
        .iter()
        .filter(|fact| fact.due.is_some() && fact.waits_for == "who")
        .cloned()
        .collect();
    let ends: Option<f64> = case
        .facts
        .iter()
        .find(|fact| fact.id == "back")
        .map(|fact| fact.at);
    let mut now_us = 0;
    while now_us <= at(case.lasts) {
        let mut fresh = Fresh::default();
        while facts
            .front()
            .is_some_and(|fact| at(fact.known.unwrap_or(fact.at)) <= now_us)
        {
            let fact = facts.pop_front().unwrap();
            if fact.kind == "touch" {
                let lies = fact.more || hand.0 && fact.half_of.is_empty();
                // A tap is off a moment later, by the pads.
                hand = (
                    lies,
                    now_us + u64::from(!lies),
                    hand.2 + u64::from(fact.later_of.is_empty()),
                );
            }
            fresh = both(fresh, told(&fact, now_us));
        }
        let mut view = desk(hand);
        let minute = 10 * 60 + (now_us.saturating_sub(at(0.0)) / 60_000_000) as u16;
        view.clock = Some((minute, 2));
        stream.poll(now_us, &view, fresh);
        let_pass(2).await;
        stream.poll(now_us + 1, &view, Fresh::default());
        let_pass(2).await;
        let asked: Vec<(u64, String)> = model
            .0
            .lock()
            .unwrap()
            .iter()
            .skip(seen)
            .map(|(whole, words, _)| (*whole, words.clone()))
            .collect();
        for (n, (whole, words)) in asked.into_iter().enumerate() {
            if whole == 1 {
                if let Some((_, before)) = running.replace((now_us + TAKES_US, seen + n)) {
                    let _ = before;
                }
                thoughts.push((now_us, words, false));
            } else {
                let tx = model.0.lock().unwrap()[seen + n].2.clone();
                let _ = tx.try_send(Piece::Text("no".into()));
                let _ = tx.try_send(Piece::Done);
            }
        }
        seen = model.0.lock().unwrap().len();
        if let Some((_, n)) = running.filter(|(until, _)| *until <= now_us) {
            let nth = thoughts
                .iter()
                .filter(|(began, ..)| *began >= at(0.0))
                .count();
            let began = thoughts.last().unwrap().0;
            let away =
                case.away.len() == 2 && (at(case.away[0])..at(case.away[1])).contains(&began);
            let fails = away || nth > 0 && case.cut.contains(&(nth - 1));
            let tx = model.0.lock().unwrap()[n].2.clone();
            if fails {
                let _ = tx.try_send(Piece::Failed("status 503".into()));
            } else {
                let mut says = case
                    .says
                    .get(&nth.saturating_sub(1).to_string())
                    .filter(|_| nth > 0)
                    .cloned()
                    .unwrap_or_default();
                if nth == 1 {
                    says.extend(wishes.clone());
                }
                let mut line = line(&says);
                if ends.is_some_and(|back| now_us > at(back)) {
                    line = "nothing".into();
                }
                let waits = if line.is_empty() {
                    "nothing".into()
                } else {
                    line
                };
                let _ = tx.try_send(Piece::Text(
                    RECORD.replace("actions:", &format!("waits for: {waits}\nactions:")),
                ));
                let _ = tx.try_send(Piece::Done);
                thoughts.last_mut().unwrap().2 = true;
            }
            running = None;
        }
        now_us += 250_000;
    }
    let thoughts: Vec<_> = thoughts
        .into_iter()
        .filter(|(began, ..)| *began >= at(0.0))
        .collect();
    let mut wrong = Vec::new();
    for (id, most) in &case.acts {
        let fact = case.facts.iter().find(|fact| fact.id == *id).unwrap();
        let known = at(fact.known.unwrap_or(fact.at));
        let first = thoughts.iter().find(|(began, words, whole)| {
            *whole
                && *began >= known
                && words.contains(if fact.kind == "own" {
                    "cut"
                } else {
                    id.as_str()
                })
        });
        match first {
            None => wrong.push(format!("no thought of {id}")),
            Some((began, ..)) if (*began - known) as f64 > (most + 0.5) * 1e6 => {
                wrong.push(format!(
                    "thought of {id} after {:.1} s, at most {most}",
                    (*began - known) as f64 / 1e6
                ));
            }
            _ => {}
        }
    }
    for due in &case.due {
        let (from, to) = (
            at(due[0].as_f64().unwrap()),
            at(due[1].as_f64().unwrap()) + 1_000_000,
        );
        if !thoughts
            .iter()
            .any(|(began, _, whole)| *whole && (from..=to).contains(began))
        {
            wrong.push(format!("no thought from {} to {} s", due[0], due[1]));
        }
    }
    if thoughts.len() > case.most {
        let when: Vec<String> = thoughts
            .iter()
            .map(|(began, ..)| format!("{:.0}", (*began - at(0.0)) as f64 / 1e6))
            .collect();
        wrong.push(format!(
            "{} thoughts, at most {}: at {}",
            thoughts.len(),
            case.most,
            when.join(" ")
        ));
    }
    let _ = (&case.does, &case.by);
    (wrong, thoughts.len())
}

/// By hand, as it takes a minute and more: `cargo test -p pai-thought --lib the_cases_of -- --ignored --nocapture`. `cases.json` is what `when_to_ask.py --json` prints.
#[tokio::test]
#[ignore = "takes over a minute: played by hand for each new head of the door"]
async fn the_cases_of_when_it_asks_its_model() {
    let cases: Vec<Case> = serde_json::from_str(CASES).unwrap();
    let (mut right, mut n) = (0, 0);
    for case in &cases {
        if let Some(why) = left_out(case) {
            println!("LEFT OUT {} ({why})", case.name);
            continue;
        }
        let (wrong, thoughts) = played(case).await;
        n += 1;
        right += usize::from(wrong.is_empty());
        println!(
            "{} {} | {thoughts} | {}",
            if wrong.is_empty() { "RIGHT" } else { "WRONG" },
            case.name,
            wrong.join("; ")
        );
    }
    println!("CASES {right} of {n} right, {} left out", cases.len() - n);
}
