//! `pai-thought replay FILE --waits FILE [--looks FILE] …`: a recorded hour taken through the stream's own `poll`, to count when a thought begins and by which
//! word (the PM on #13196, 30 December). No bus, no model, no picture, and no clock but the recording's. What each topic says is taken in as the program's
//! loop in `run` takes it.
use super::*;
use pai_bus::Header;
use pai_mind::model::{Ask, Piece};
use pai_msgs::GateStop;
use pai_thought::glimpse::Permit;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::AtomicU64;
use std::time::Instant;
use tokio::sync::mpsc;

const USAGE: &str = "usage: pai-thought replay FILE --waits FILE [--looks FILE] [--new-every N] [--whole-after-ms MS] [--wall MS] [--skills FILE]\n\
  FILE              one JSON a line, by time: {\"t\": topic, \"at\": ms, \"b\": body}\n\
  --waits           what each whole thought says it waits for, one line each, in turn and then from the first again\n\
  --looks           when a look was another picture, one `at` a line\n\
  --new-every       each Nth of those looks found something new (default 5)\n\
  --whole-after-ms  how long each thought takes (default 3000)\n\
  --wall            the wall clock at the first line, in ms since 1970, for hours like \"at 17:50\"; not needed where `at` is one\n\
  --skills          the names of skills it may pick, one a line: how often it asks whether one fits is counted, and each answer is \"none\"";

/// The record each thought comes back with, but for its line `waits for:`.
const RECORD: &str = "seeing: nothing\nlistening: nothing\nthe people: nothing\nthe mood: still\nawareness: nothing\nthought: nothing\nattending: nothing\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: nothing\nwaits for: ";

struct Given {
    file: PathBuf,
    waits: Vec<String>,
    looks: Vec<u64>,
    new_every: usize,
    whole_after_ms: u64,
    wall: Option<u64>,
    skills: Vec<String>,
}

fn given(mut args: impl Iterator<Item = String>) -> Result<Given, String> {
    let read =
        |file: String| std::fs::read_to_string(&file).map_err(|why| format!("{file}: {why}"));
    let (mut file, mut waits, mut looks, mut skills) = (None, None, Vec::new(), Vec::new());
    let (mut new_every, mut whole_after_ms, mut wall) = (5, 3_000, None);
    while let Some(arg) = args.next() {
        if !arg.starts_with("--") {
            file = Some(PathBuf::from(arg));
            continue;
        }
        let value = args.next().ok_or_else(|| format!("{arg} needs a value"))?;
        let number = || {
            value
                .parse::<u64>()
                .map_err(|_| format!("{arg} is a number"))
        };
        match arg.as_str() {
            "--waits" => {
                let lines = read(value)?;
                let lines = lines.lines().map(str::trim).filter(|line| !line.is_empty());
                let lines = lines.map(|line| line.strip_prefix("waits for:").unwrap_or(line));
                waits = Some(lines.map(|line| line.trim().to_owned()).collect::<Vec<_>>());
            }
            "--looks" => {
                for line in read(value)?.lines().filter(|line| !line.trim().is_empty()) {
                    let at = line
                        .trim()
                        .parse::<f64>()
                        .map_err(|_| "--looks has one `at` a line")?;
                    looks.push(at as u64);
                }
            }
            "--new-every" => new_every = number()?.max(1) as usize,
            "--whole-after-ms" => whole_after_ms = number()?,
            "--wall" => wall = Some(number()?),
            "--skills" => {
                let lines = read(value)?;
                let names = lines.lines().map(str::trim).filter(|line| !line.is_empty());
                skills = names.map(str::to_owned).collect();
            }
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    looks.sort_unstable();
    Ok(Given {
        file: file.ok_or("a recording is needed")?,
        waits: waits
            .filter(|waits| !waits.is_empty())
            .ok_or("--waits needs at least one line")?,
        looks,
        new_every,
        whole_after_ms,
        wall,
        skills,
    })
}

struct Line {
    topic: String,
    at_ms: u64,
    body: Value,
}

fn lines(text: &str) -> Result<Vec<Line>, String> {
    let mut lines = Vec::new();
    for (n, line) in text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
    {
        let mut one: Value =
            serde_json::from_str(line).map_err(|why| format!("line {}: {why}", n + 1))?;
        let topic = one["t"]
            .as_str()
            .ok_or_else(|| format!("line {}: no topic in t", n + 1))?
            .to_owned();
        let at_ms = one["at"]
            .as_f64()
            .ok_or_else(|| format!("line {}: no time in at", n + 1))? as u64;
        lines.push(Line {
            topic,
            at_ms,
            body: one["b"].take(),
        });
    }
    // One read a moment late is no error; what counts is when it was said.
    lines.sort_by_key(|line| line.at_ms);
    Ok(lines)
}

/// Answers each question after the same time of the recording.
#[derive(Default)]
struct Answers {
    now_us: AtomicU64,
    whole_after_us: u64,
    waits: Vec<String>,
    asked: Mutex<Asked>,
}

#[derive(Default)]
struct Asked {
    thoughts: usize,
    others: BTreeMap<String, u64>,
    /// Those let go before their answer.
    let_go: BTreeMap<String, u64>,
    out: Vec<(u64, mpsc::Sender<Piece>, String, String)>,
}

impl Model for Answers {
    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        let (tx, rx) = mpsc::channel(2);
        let mut asked = self.asked.lock().unwrap();
        let answer = if ask.what == "a thought" {
            let line = &self.waits[asked.thoughts % self.waits.len()];
            asked.thoughts += 1;
            format!("{RECORD}{line}\nactions: none\n")
        } else {
            let what = if ask.what.is_empty() {
                "another question"
            } else {
                ask.what
            };
            *asked.others.entry(what.to_owned()).or_default() += 1;
            // Of a skill it names none.
            "none".to_owned()
        };
        let due = self.now_us.load(Ordering::Relaxed) + self.whole_after_us;
        let what = ask.what.to_owned();
        asked.out.push((due, tx, answer, what));
        rx
    }
}

impl Answers {
    /// Gives what is due at `now_us`.
    fn turn(&self, now_us: u64) {
        self.now_us.store(now_us, Ordering::Relaxed);
        let mut asked = self.asked.lock().unwrap();
        let Asked { out, let_go, .. } = &mut *asked;
        out.retain(|(due, tx, answer, what)| {
            // Whoever asked may have let it go.
            if tx.is_closed() {
                *let_go.entry(what.clone()).or_default() += 1;
                return false;
            }
            if *due > now_us {
                return true;
            }
            let _ = tx.try_send(Piece::Text(answer.clone()));
            let _ = tx.try_send(Piece::Done);
            false
        });
    }
}

/// The mark in the ids of the recorded thinking's own asks (`run-step-action`), so that their ends are told as its own.
fn its_run(lines: &[Line]) -> String {
    let mut runs = BTreeMap::<String, usize>::new();
    for line in lines.iter().filter(|line| line.topic == ActProgress::TOPIC) {
        let id = line.body["id"].as_str().unwrap_or_default();
        let parts: Vec<_> = id.split('-').collect();
        let number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        if let [boot, wall, step, action] = parts[..]
            && boot.len() == 8
            && wall.len() == 13
            && [wall, step, action].into_iter().all(number)
        {
            *runs.entry(format!("{boot}-{wall}")).or_default() += 1;
        }
    }
    let most = runs.into_iter().max_by_key(|(_, n)| *n);
    most.map_or_else(|| "replay".to_owned(), |(run, _)| run)
}

#[derive(Debug, Default)]
struct Counted {
    /// When each thought began, by which word, and which kinds of what happened stood behind an "event".
    began: Vec<(u64, &'static str, Vec<String>)>,
    /// Those that began by a turn to it though nobody had arrived or become known since the last such.
    turned_again: Vec<u64>,
    whole: usize,
    cut: usize,
    failed: Vec<String>,
    others: BTreeMap<String, u64>,
    others_let_go: BTreeMap<String, u64>,
    took: BTreeMap<String, (u64, u64)>,
    from_ms: u64,
    to_ms: u64,
    /// Looks at which there was no `world/state` to go by.
    blind_ms: u64,
    run: String,
    clock: bool,
}

pub(super) fn main(args: impl Iterator<Item = String>) -> ExitCode {
    let counted = given(args)
        .map_err(|why| format!("{why}\n{USAGE}"))
        .and_then(|given| {
            let text = std::fs::read_to_string(&given.file)
                .map_err(|why| format!("{}: {why}", given.file.display()))?;
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let runtime = runtime.map_err(|why| why.to_string())?;
            runtime.block_on(replay(&lines(&text)?, &given))
        });
    match counted {
        Ok(counted) => {
            print(&counted);
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("pai-thought: replay: {why}");
            ExitCode::from(2)
        }
    }
}

fn print(counted: &Counted) {
    let mut by = BTreeMap::<&str, u64>::new();
    for (at_ms, word, kinds) in &counted.began {
        *by.entry(word).or_default() += 1;
        let mut line = json!({"at": at_ms, "by": word});
        if *word == "event" {
            line["events"] = json!(kinds);
        }
        if *word == "turned" {
            line["arrived_since_the_last"] = json!(!counted.turned_again.contains(at_ms));
        }
        println!("{line}");
    }
    let hours = (counted.to_ms - counted.from_ms) as f64 / 3_600_000.0;
    let an_hour = |n: f64| (n / hours.max(1e-9) * 10.0).round() / 10.0;
    let words: BTreeMap<_, _> = by
        .iter()
        .map(|(word, n)| (*word, json!({"n": n, "an_hour": an_hour(*n as f64)})))
        .collect();
    let took: BTreeMap<_, _> = (counted.took.iter())
        .map(|(topic, (read, not))| (topic, json!({"read": read, "unreadable": not})))
        .collect();
    let sum = json!({
        "minutes": (hours * 600.0).round() / 10.0,
        "thoughts": counted.began.len(),
        "an_hour": an_hour(counted.began.len() as f64),
        "by": words,
        "turned_with_nobody_arrived_since_the_last": counted.turned_again.len(),
        "whole": counted.whole,
        "let_go": counted.cut,
        "failed": counted.failed,
        "other_questions": counted.others,
        "other_questions_let_go": counted.others_let_go,
        "topics": took,
        "seconds_without_a_world": counted.blind_ms / 1_000,
        "its_own_asks_begin_with": counted.run,
        "knows_the_time_of_day": counted.clock,
    });
    println!("{sum}");
}

/// The recording's `b` as the message it was.
fn message(line: &Line, at_us: u64) -> Message {
    Message {
        header: Header {
            topic: line.topic.clone(),
            kind: pai_bus::Kind::Event,
            enc: pai_bus::JSON.to_owned(),
            type_name: None,
            source: "replay".to_owned(),
            boot: "0123456789abcdef".to_owned(),
            seq: 1,
            at_us,
            at_unix_ms: line.at_ms,
            expires_ms: None,
            clock: None,
        },
        payload: line.body.to_string().into_bytes(),
        gap: 0,
        publisher_restarted: false,
        expired: false,
    }
}

async fn replay(lines: &[Line], given: &Given) -> Result<Counted, String> {
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
        return Err("the recording has no line".to_owned());
    };
    // The facts name their times by the lamp's own clock: `at` is brought to that. Said late it is never early, so the least lag is the clocks' own.
    let lag = (lines.iter().filter(|line| line.topic == WorldState::TOPIC))
        .filter_map(|line| Some(line.at_ms as i64 - line.body["at_ms"].as_i64()?))
        .min()
        .ok_or("there is no world/state with its at_ms, so nothing to think about")?;
    let us = |at_ms: u64| (at_ms as i64 - lag).max(1) as u64 * 1_000;
    const A_WALL_CLOCK_MS: u64 = 1_000_000_000_000;
    let from_wall = given
        .wall
        .or((first.at_ms > A_WALL_CLOCK_MS).then_some(first.at_ms));
    let zone = pai_local_time::LocalTime::zone("system").ok();
    let run = its_run(lines);
    let model = Arc::new(Answers {
        whole_after_us: given.whole_after_ms * 1_000,
        waits: given.waits.clone(),
        ..Answers::default()
    });
    let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.to_owned())
        .marked(&run)
        .only_for_what_it_waits_for();
    let skills: Vec<_> = (given.skills.iter())
        .map(|name| pai_thought::fits::Skill {
            name: name.clone(),
            when: "One of its skills.".to_owned(),
            does: "One of its skills.".to_owned(),
            starts: Vec::new(),
            steps: Vec::new(),
            seen: Vec::new(),
            page: false,
            did_ms: None,
            did_parts: Vec::new(),
        })
        .collect();
    stream.may_pick(&skills, None);
    let mut counted = Counted {
        from_ms: first.at_ms,
        to_ms: last.at_ms,
        run: run.clone(),
        clock: zone.is_some() && from_wall.is_some(),
        ..Counted::default()
    };
    // The gate's word lasts by a clock that only goes on: the recording's, laid on this one.
    let zero = Instant::now();
    let bus_now = pai_bus::Now {
        unix_ms: 0,
        monotonic_us: 0,
        boot_id: None,
    };
    let has_gate = lines
        .iter()
        .any(|line| line.topic == pai_msgs::GateSenses::TOPIC);
    let mut permit = Permit::default();
    let mut eyes_were_open = false;
    let (mut world, mut online) = (None::<(u64, Value)>, None);
    let (mut act, mut works) = (None, None);
    let mut heard_lines = Lines::default();
    let mut kinds: Vec<String> = Vec::new();
    // At the first turn nobody has been told of yet.
    let mut arrived = true;
    let (mut at, mut looked) = (0, 0);
    let tick_ms = TICK.as_millis() as u64;
    let mut now_ms = first.at_ms;
    while now_ms <= last.at_ms {
        let now = us(now_ms);
        let instant = zero + Duration::from_millis(now_ms - first.at_ms);
        let mut fresh = Fresh::default();
        let from = at;
        while lines.get(at).is_some_and(|line| line.at_ms <= now_ms) {
            at += 1;
        }
        let came = &lines[from..at];
        // The facts first, as they are kept on their topic and looked up as the loop needs them.
        for line in came.iter().filter(|line| line.topic == WorldState::TOPIC) {
            world = Some((line.at_ms, line.body.clone()));
        }
        world = world.filter(|(at_ms, _)| now_ms - at_ms <= WorldState::LASTS.as_millis() as u64);
        let said: Vec<Message> = came
            .iter()
            .map(|line| message(line, us(line.at_ms)))
            .collect();
        for said in &said {
            let topic = said.header.topic.as_str();
            let mut read = true;
            match topic {
                WorldState::TOPIC => {}
                WorldEvent::TOPIC => match said
                    .parse::<WorldEvent>()
                    .ok()
                    .filter(|event| event.check().is_ok())
                {
                    Some(event) if event.kind != WorldEventKind::Outcome => {
                        arrived |=
                            matches!(event.kind, WorldEventKind::Arrived | WorldEventKind::Known);
                        if pai_thought::weigh::always(event.kind)
                            || event.kind == WorldEventKind::ConversationOver
                        {
                            kinds.push(named(&event.kind));
                        }
                        happened(&event, false, &mut fresh);
                    }
                    event => read = event.is_some(),
                },
                HearingLine::TOPIC => {
                    read = said
                        .parse::<HearingLine>()
                        .is_ok_and(|line| line.check().is_ok());
                    let of = world.as_ref().map(|(_, world)| world);
                    if let Some(Told {
                        id,
                        told,
                        heard,
                        care,
                        again,
                    }) = line_told(said, of, now)
                    {
                        match heard_lines.takes(&id, again, heard.is_some()) {
                            Takes::Line => {
                                fresh.worded |= heard.is_some();
                                fresh.heard.extend(heard);
                                fresh.lines.push(told);
                                fresh.line_ids.push(id);
                                fresh.care |= care;
                            }
                            Takes::Again => {
                                fresh.care |= care;
                                let words = heard.map(|heard| heard.text);
                                fresh.again.push(stream::Again {
                                    line: id,
                                    told,
                                    words,
                                });
                            }
                            Takes::Nothing => {}
                        }
                    }
                }
                CallVerdict::TOPIC => match said
                    .parse::<CallVerdict>()
                    .ok()
                    .filter(|one| one.check().is_ok())
                {
                    Some(verdict) => fresh.judged(verdict),
                    None => read = false,
                },
                MindDecision::TOPIC => match said
                    .parse::<MindDecision>()
                    .ok()
                    .filter(|one| one.check().is_ok())
                {
                    Some(decision) => {
                        fresh.model_answered |=
                            decision.model_answered() && decision.over.is_none();
                        if decision.cause == MindCause::Line {
                            let answered = match decision.model_answered() {
                                true => stream::Became::Answered,
                                false => stream::Became::Nothing,
                            };
                            let of = decision.also.iter().chain([&decision.cause_id]);
                            fresh
                                .answered
                                .extend(of.clone().map(|line| (line.clone(), answered)));
                            if !decision.also.is_empty() {
                                fresh.together.push(of.cloned().collect());
                            }
                        }
                    }
                    None => read = false,
                },
                ActRequest::TOPIC => {
                    read = said
                        .parse::<ActRequest>()
                        .is_ok_and(|act| act.check().is_ok());
                    if let Some(stop) = GateStop::read(said) {
                        fresh
                            .own
                            .push("a person stopped you, and all you were doing ended".to_owned());
                        fresh.stirred = true;
                        fresh.is_hushed(stop.said(), "they stopped you");
                        counted.cut += usize::from(stream.stopped().is_some());
                    }
                }
                ActProgress::TOPIC => match said
                    .parse::<ActProgress>()
                    .ok()
                    .filter(|act| act.check().is_ok())
                {
                    Some(act) => {
                        if let Some(outcome) = act.end() {
                            let heard = outcome.heard_when_cut();
                            fresh
                                .cut
                                .extend(heard.map(|heard| (outcome.ask.clone(), heard)));
                            outcome_told(&outcome, &run, now, &mut fresh);
                        } else if (act.status, act.kind) == (ActStatus::Started, ActSort::Speech) {
                            fresh.began.push(act.id);
                        }
                    }
                    None => read = false,
                },
                SaidLine::TOPIC => match said.parse::<SaidLine>() {
                    Ok(line) if !line.text.trim().is_empty() => {
                        let reply = line.source == pai_msgs::LineSource::Reply;
                        let at = if reply { said.header.at_us } else { now };
                        fresh.said.push(stream::Said::told(&line, at));
                    }
                    line => read = line.is_ok(),
                },
                Online::TOPIC => match said.parse::<Online>() {
                    Ok(said) => online = said.online,
                    Err(_) => read = false,
                },
                pai_msgs::ActNow::TOPIC => {
                    read = said.parse::<pai_msgs::ActNow>().is_ok();
                    act = Some(said.clone());
                }
                pai_msgs::TasksProgress::TOPIC => {
                    read = said.parse::<pai_msgs::TasksProgress>().is_ok();
                    works = Some(said.clone());
                }
                pai_msgs::GateSenses::TOPIC => {
                    read = said
                        .parse::<pai_msgs::GateSenses>()
                        .is_ok_and(|one| one.check().is_ok());
                    permit.said(said, &bus_now, instant);
                }
                _ => {
                    counted
                        .took
                        .entry(format!("{topic} (not one it reads)"))
                        .or_default()
                        .0 += 1;
                    continue;
                }
            }
            let took = counted.took.entry(topic.to_owned()).or_default();
            match read {
                true => took.0 += 1,
                false => took.1 += 1,
            }
        }
        while given.looks.get(looked).is_some_and(|at| *at <= now_ms) {
            looked += 1;
            if looked % given.new_every == 0 {
                (fresh.new, fresh.finds) = (true, true);
                fresh.looked.push((now, "something new here".to_owned()));
            }
        }
        let facts = world.as_ref().map(|(_, world)| world);
        counted.blind_ms += if facts.is_none() { tick_ms } else { 0 };
        let mut view = view_of(facts, online, (act.as_ref(), works.as_ref()), now);
        if has_gate {
            view.closed = !permit.open(instant);
            view.sent_to_sleep = permit.sent_to_sleep(instant);
            let look = permit.look(instant, view.now.eyes_shut.is_some());
            if eyes_were_open && look.lets_go {
                counted.cut += usize::from(stream.eyes_closed().is_some());
            }
            eyes_were_open = look.open;
        }
        if let (Some(zone), Some(from)) = (&zone, from_wall) {
            let wall = from + (now_ms - first.at_ms);
            view.wall_ms = Some(wall);
            view.time = stream::time_told(wall, zone);
            view.scheduled_call(zone);
            view.timers = stream::timers_told_since(&view.world, false, wall, now, 0);
            view.clock = stream::clock(wall, zone).map(|(minute, weekday, _)| (minute, weekday));
        }
        model.turn(now);
        settle().await;
        for out in stream.poll(now, &view, fresh) {
            match out {
                Out::Step(..) => counted.whole += 1,
                Out::Cut(_) => counted.cut += 1,
                Out::Refused(_, why) => counted.failed.push(why.to_string()),
                Out::Failed(_, why) => counted.failed.push(why),
                _ => {}
            }
        }
        for (word, _) in stream.take_news() {
            if word == "turned" && !std::mem::take(&mut arrived) {
                counted.turned_again.push(now_ms);
            }
            counted
                .began
                .push((now_ms, word, std::mem::take(&mut kinds)));
        }
        settle().await;
        now_ms += tick_ms;
    }
    let asked = model.asked.lock().unwrap();
    counted.others = asked.others.clone();
    counted.others_let_go = asked.let_go.clone();
    drop(asked);
    Ok(counted)
}

/// Lets the questions' own tasks have their turn.
async fn settle() {
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(at_s: u64, air: &str, facing: bool) -> Value {
        json!({"t": "world/state", "at": 1_798_000_000_000_u64 + at_s * 1_000, "b": {
            "at_ms": 500_000 + at_s * 1_000, "people_in_view": 1, "facing_lamp": u8::from(facing), "room": "quiet",
            "here": {"someone": true}, "air": {"feel": air},
            "people": [{"track": "t-1", "visit": {"id": "v-1"}, "facing": facing}]}})
    }

    fn event(at_s: u64, kind: &str) -> Value {
        json!({"t": "world/events", "at": 1_798_000_000_000_u64 + at_s * 1_000,
            "b": {"kind": kind, "at_us": (500_000 + at_s * 1_000) * 1_000, "ref": "t-2"}})
    }

    async fn count(of: Vec<Value>, waits: &[&str], looks: &[u64]) -> Counted {
        let text: Vec<_> = of.iter().map(Value::to_string).collect();
        let given = Given {
            file: PathBuf::new(),
            waits: waits.iter().map(|line| (*line).to_owned()).collect(),
            looks: looks
                .iter()
                .map(|at_s| 1_798_000_000_000 + at_s * 1_000)
                .collect(),
            new_every: 2,
            whole_after_ms: 3_000,
            wall: None,
            skills: vec!["sip-of-water".to_owned()],
        };
        replay(&lines(&text.join("\n")).unwrap(), &given)
            .await
            .unwrap()
    }

    fn began(counted: &Counted) -> Vec<(u64, &'static str)> {
        let first = counted.from_ms;
        (counted.began.iter())
            .map(|(at, word, _)| ((at - first) / 1_000, *word))
            .collect()
    }

    /// Ten minutes at a desk: what begins a thought, when, and by which word; and what begins none.
    #[tokio::test]
    async fn ten_minutes_begin_the_thoughts_they_should() {
        let mut of = Vec::new();
        for at_s in 0..600 {
            let air = if at_s < 200 { "fresh" } else { "stuffy" };
            of.push(world(
                at_s,
                air,
                (100..103).contains(&at_s) || (140..150).contains(&at_s),
            ));
        }
        of.extend([
            event(50, "arrived"),
            event(60, "face_came"),
            event(250, "near"),
        ]);
        let waits = [
            "the air",
            "nothing",
            "nothing",
            "nothing",
            "again in 4",
            "nothing",
        ];
        let counted = count(of, &waits, &[270, 300]).await;
        assert_eq!(
            began(&counted),
            [
                (0, "first"),
                (50, "event"),
                (100, "turned"),
                (200, "the air"),
                (300, "looked"),
                (543, "looks up")
            ]
        );
        assert_eq!(counted.began[1].2, ["arrived"]);
        assert_eq!(
            (counted.whole, counted.failed.len(), counted.cut),
            (6, 0, 0),
            "{counted:?}"
        );
        assert_eq!(counted.took[WorldEvent::TOPIC], (3, 0));
        assert_eq!(counted.blind_ms, 0);
    }

    /// A visit that began anew with nobody arrived is a turn by the program's own reckoning, and is told apart.
    #[tokio::test]
    async fn a_turn_in_a_new_visit_is_told_apart_where_nobody_arrived() {
        let mut of: Vec<_> = (0..200)
            .map(|at_s| world(at_s, "fresh", at_s % 50 == 20))
            .collect();
        for line in &mut of[60..110] {
            line["b"]["people"][0]["visit"]["id"] = json!("v-2");
        }
        for line in &mut of[110..] {
            line["b"]["people"][0]["visit"]["id"] = json!("v-3");
        }
        of.push(event(112, "arrived"));
        let counted = count(of, &["nothing"], &[]).await;
        assert_eq!(
            began(&counted),
            [
                (0, "first"),
                (20, "turned"),
                (70, "turned"),
                (112, "event"),
                (120, "turned")
            ]
        );
        assert_eq!(counted.turned_again, [counted.from_ms + 70_000]);
    }

    /// With the world gone nothing begins, and it is said for how long.
    #[tokio::test]
    async fn without_a_world_nothing_begins() {
        let of = (0..60)
            .filter(|at_s| !(10..40).contains(at_s))
            .map(|at_s| world(at_s, "fresh", false));
        let counted = count(
            of.chain([event(25, "arrived")]).collect(),
            &["nothing"],
            &[],
        )
        .await;
        assert_eq!(began(&counted), [(0, "first"), (40, "event")]);
        assert!(
            (26_000..29_000).contains(&counted.blind_ms),
            "{}",
            counted.blind_ms
        );
    }

    /// The recorded thinking told its asks by its start: their ends count as its own.
    #[test]
    fn its_run_is_read_from_its_own_asks() {
        let ask = |id: &str| Line {
            topic: "act/progress".into(),
            at_ms: 1,
            body: json!({ "id": id }),
        };
        let of = [
            ask("attention-3"),
            ask("d-1a2c6b71c5f.b8a-1"),
            ask("1a2b3c4d-1798000000000-17-0"),
        ];
        assert_eq!(its_run(&of), "1a2b3c4d-1798000000000");
        assert_eq!(its_run(&of[..2]), "replay");
    }
}
