//! `pai-thought replay FILE --waits FILE [--looks FILE] …`: a recorded hour taken through the stream's own `poll`, to count when a thought begins and by which
//! word (the PM on #13196, 30 December). No bus, no model, no picture, and no clock but the recording's. What each topic says is taken in as the program's
//! loop in `run` takes it.
use super::*;
use pai_bus::Header;
use pai_mind::model::{Ask, Piece};
use pai_msgs::{CallVerdict, GateStop};
use pai_thought::glimpse::Permit;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::AtomicU64;
use std::time::Instant;
use tokio::sync::mpsc;

const USAGE: &str = "usage: pai-thought replay FILE --waits FILE [--looks FILE] [--new-every N | --found FILE] [--whole-after-ms MS] [--wall MS] [--skills FILE [--tries did|dropped] [--skill-ms MS]] [--record FOLDER]\n\
  FILE              one JSON a line, by time: {\"t\": topic, \"at\": ms, \"b\": body}\n\
  --waits           what each whole thought says it waits for, one line each, in turn and then from the first again. With the clock in front, `at line`, each thought says what the newest of that day had said that had begun by the time this one is whole\n\
  --looks           when a look was another picture, one a line: `at`, how many ms its answer took (0), and `alone` where it had no older picture of that place beside it\n\
  --new-every       each Nth of those looks found something new (default 5)\n\
  --found           instead of each Nth: what a look would truly find, one line each: `at thing|who|them words`; `them`, of somebody there already, counts as a thing does, and so does one that doesn't say. A thing is new here where its words begin with the look's own \"new\": \"thing new, a cup\"; any other is gathered. [near] at a line's end: the look has somebody at its own desk. The first of --looks\n\
                    from then on tells it, once it's answered; one `alone` tells `them` only, and begins a thought as it's asked, which sees the thing or somebody for itself, as the next look is held against that\n\
                    picture, where they are already. Without --looks it's told at that moment; how long each took to its thought stands in the last line\n\
  --whole-after-ms  how long each thought takes (default 3000)\n\
  --wall            the wall clock at the first line, in ms since 1970, for hours like \"at 17:50\"; not needed where `at` is one\n\
  --skills          the names of skills it may pick, one a line: how often it asks whether one fits is counted, and each answer is \"none\". Behind a name `kind=air.feel` for each of its kinds and the fact that tells of it. A line that begins with a clock is a pick of that day, `at name [did|cut|failed|dropped [why]]`: what is asked within 30 s of one that is still to come about is answered with it, where the skill is on offer, and its run ends as it did then\n\
  --tries           how a wish that was kept ends when it is tried again, which no recording says: did (default) or dropped, as others are talking\n\
  --skill-ms        how long the question whether a skill fits takes (as --whole-after-ms): what comes meanwhile may throw it away or have it asked anew\n\
  --record          a folder with no `day.*` in it yet: what it asks and is answered goes there as the lamp's own record has it, at the recording's times. People's words stand in it";

/// The record each thought comes back with, but for its line `waits for:`.
const RECORD: &str = "seeing: nothing\nlistening: nothing\nthe people: nothing\nthe mood: still\nawareness: nothing\nthought: nothing\nattending: nothing\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: nothing\nwaits for: ";

struct Given {
    file: PathBuf,
    waits: Waits,
    looks: Vec<Look>,
    new_every: usize,
    /// What a look would truly find, by time: in place of `new_every`.
    found: Option<Vec<(u64, String)>>,
    whole_after_ms: u64,
    wall: Option<u64>,
    skills: Vec<OnOffer>,
    picks: Vec<Picked>,
    tries: Went,
    skill_ms: Option<u64>,
    record: Option<PathBuf>,
}

/// What the thoughts say they wait for.
#[derive(Clone, Debug, PartialEq)]
enum Waits {
    InTurn(Vec<String>),
    /// By the clock, the oldest first.
    At(Vec<(u64, String)>),
}

impl Default for Waits {
    fn default() -> Self {
        Self::InTurn(Vec::new())
    }
}

impl Waits {
    /// The lines of `--waits`: all with a clock, or none.
    fn read(text: &str) -> Result<Self, String> {
        let said = |line: &str| {
            let line = line.trim();
            line.strip_prefix("waits for:")
                .unwrap_or(line)
                .trim()
                .to_owned()
        };
        let lines: Vec<&str> = (text.lines().map(str::trim))
            .filter(|line| !line.is_empty())
            .collect();
        let timed = lines.iter().map(|line| {
            let (at, what) = line.split_once(char::is_whitespace)?;
            Some((at.parse::<f64>().ok()? as u64, said(what)))
        });
        let mut timed: Vec<_> = timed.collect();
        if lines.is_empty() {
            return Err("--waits needs at least one line".to_owned());
        }
        if timed.iter().all(Option::is_none) {
            return Ok(Self::InTurn(lines.into_iter().map(said).collect()));
        }
        if timed.iter().any(Option::is_none) {
            return Err("--waits has the clock in front of each line, or of none".to_owned());
        }
        let mut at: Vec<_> = timed.drain(..).flatten().collect();
        at.sort_by_key(|(at_ms, _)| *at_ms);
        Ok(Self::At(at))
    }

    /// What the `n`th thought says, which is whole at `whole_ms`.
    fn of(&self, n: usize, whole_ms: u64) -> &str {
        match self {
            Self::InTurn(lines) => &lines[n % lines.len()],
            Self::At(lines) => {
                let by = lines.partition_point(|(at_ms, _)| *at_ms <= whole_ms);
                &lines[by.saturating_sub(1)].1
            }
        }
    }
}

/// A skill it may pick, and which fact tells of each of its kinds.
#[derive(Clone, Debug, Default, PartialEq)]
struct OnOffer {
    name: String,
    kinds: Vec<(String, String)>,
}

/// A skill that was picked on the recorded day, and how its run ended.
#[derive(Clone, Debug, PartialEq)]
struct Picked {
    at_ms: u64,
    name: String,
    went: Went,
    why: Option<String>,
}

/// How far a question may lie from a pick of that day and still be answered with it: the thinking before one took up to 51 s, mostly under 20.
const ONE_PICK_MS: u64 = 30_000;
/// What the program calls the question whether a skill fits.
const A_SKILL: &str = "whether a skill fits";
/// How long a run takes to say how it ended.
const A_RUN_MS: u64 = 1_000;

/// The lines of `--skills`. A name that was only picked is on offer too.
fn skills_of(text: &str) -> Result<(Vec<OnOffer>, Vec<Picked>), String> {
    let (mut skills, mut picks) = (Vec::<OnOffer>::new(), Vec::new());
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let mut words = line.split_whitespace();
        let first = words.next().unwrap_or_default();
        let Ok(at_ms) = first.parse::<f64>() else {
            let kinds = words.map(|word| {
                let (kind, fact) = word.split_once('=')?;
                Some((kind.to_owned(), fact.to_owned()))
            });
            let kinds = kinds.collect::<Option<_>>();
            skills.push(OnOffer {
                name: first.to_owned(),
                kinds: kinds.ok_or("--skills has `name [kind=fact]…` or `at name [end [why]]`")?,
            });
            continue;
        };
        let name = words.next().ok_or("--skills: a pick names its skill")?;
        picks.push(Picked {
            at_ms: at_ms as u64,
            name: name.to_owned(),
            went: went(words.next().unwrap_or("dropped"))?,
            why: words.next().map(str::to_owned),
        });
    }
    for pick in &picks {
        if !skills.iter().any(|skill| skill.name == pick.name) {
            skills.push(OnOffer {
                name: pick.name.clone(),
                kinds: Vec::new(),
            });
        }
    }
    picks.sort_by_key(|pick| pick.at_ms);
    Ok((skills, picks))
}

fn went(word: &str) -> Result<Went, String> {
    match word {
        "did" | "done" => Ok(Went::Did),
        "cut" => Ok(Went::Cut),
        "failed" => Ok(Went::Failed),
        "dropped" => Ok(Went::Dropped),
        other => Err(format!(
            "a run ends did, cut, failed or dropped, not {other}"
        )),
    }
}

/// The end of the run `ask`, as `pai-skills` says it.
fn its_end(
    ask: &str,
    name: &str,
    went: Went,
    why: Option<&str>,
    now_us: u64,
) -> Option<RobotOutcome> {
    let why = why.or(match went {
        Went::Dropped => Some(pai_mind::moment::quiet::OTHERS_TALK),
        Went::Failed => Some("failed"),
        _ => None,
    });
    let end = json!({"ask": ask, "who": Actor::Skills, "what": name, "outcome": went, "why": why, "at_us": now_us + A_RUN_MS * 1_000, "took_ms": A_RUN_MS});
    serde_json::from_value(end).ok()
}

impl Given {
    fn found_ms(&self, of: usize) -> u64 {
        (self.found.as_ref()).map_or(0, |found| found[of].0)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Look {
    at_ms: u64,
    /// How long its answer took.
    took_ms: u64,
    /// It had no older picture of the same place beside it, so it can't say what is different.
    alone: bool,
}

impl Look {
    fn read(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        let at_ms = words.next()?.parse::<f64>().ok()? as u64;
        let (mut took_ms, mut alone) = (0, false);
        for word in words {
            match word {
                "alone" => alone = true,
                ms => took_ms = ms.parse::<f64>().ok()? as u64,
            }
        }
        Some(Self {
            at_ms,
            took_ms,
            alone,
        })
    }
}

fn given(mut args: impl Iterator<Item = String>) -> Result<Given, String> {
    let read =
        |file: String| std::fs::read_to_string(&file).map_err(|why| format!("{file}: {why}"));
    let (mut file, mut waits, mut looks) = (None, None, Vec::new());
    let (mut skills, mut picks, mut tries) = (Vec::new(), Vec::new(), Went::Did);
    let mut skill_ms = None;
    let (mut new_every, mut whole_after_ms, mut wall) = (5, 3_000, None);
    let mut found = None::<Vec<(u64, String)>>;
    let mut record = None;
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
            "--waits" => waits = Some(Waits::read(&read(value)?)?),
            "--looks" => {
                for line in read(value)?.lines().filter(|line| !line.trim().is_empty()) {
                    looks.push(Look::read(line).ok_or("--looks has `at [ms] [alone]` a line")?);
                }
            }
            "--found" => {
                let mut of = Vec::new();
                for line in read(value)?.lines().map(str::trim) {
                    if line.is_empty() {
                        continue;
                    }
                    let (at, what) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
                    let at = at
                        .parse::<f64>()
                        .map_err(|_| "--found has one `at` a line, and what it is behind it")?;
                    of.push((at as u64, what.trim().to_owned()));
                }
                of.sort();
                found = Some(of);
            }
            "--new-every" => new_every = number()?.max(1) as usize,
            "--whole-after-ms" => whole_after_ms = number()?,
            "--wall" => wall = Some(number()?),
            "--record" => record = Some(PathBuf::from(value)),
            "--skills" => {
                (skills, picks) = skills_of(&read(value)?)?;
            }
            "--tries" => tries = went(&value)?,
            "--skill-ms" => skill_ms = Some(number()?),
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    looks.sort_by_key(|look: &Look| look.at_ms);
    Ok(Given {
        file: file.ok_or("a recording is needed")?,
        waits: waits.ok_or("--waits needs at least one line")?,
        looks,
        new_every,
        found,
        whole_after_ms,
        wall,
        skills,
        picks,
        tries,
        skill_ms,
        record,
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

/// The rows of the day's record, written as memory writes them, but unpacked and at the recording's own times.
struct Written {
    file: std::fs::File,
    rows: std::sync::mpsc::Receiver<pai_msgs::memory_record::Row>,
    had: std::collections::BTreeSet<String>,
}

impl Written {
    fn open(
        folder: &std::path::Path,
        at_ms: u64,
        rows: std::sync::mpsc::Receiver<pai_msgs::memory_record::Row>,
    ) -> Result<Self, String> {
        use std::os::unix::fs::OpenOptionsExt as _;
        let told = |why: std::io::Error| format!("{}: {why}", folder.display());
        std::fs::create_dir_all(folder).map_err(told)?;
        for one in std::fs::read_dir(folder).map_err(told)? {
            if (one.map_err(told)?.file_name().to_string_lossy()).starts_with("day.") {
                return Err(format!("{}: there is a record in it", folder.display()));
            }
        }
        let file = (std::fs::OpenOptions::new().write(true).create_new(true))
            .mode(0o600)
            .open(folder.join(format!("day.{at_ms:013}.jsonl")))
            .map_err(told)?;
        Ok(Self {
            file,
            rows,
            had: std::collections::BTreeSet::new(),
        })
    }

    /// Those that came since, at `at_ms`.
    fn turn(&mut self, at_ms: u64) -> Result<(), String> {
        use std::io::Write as _;
        let mut text = String::new();
        for row in self.rows.try_iter() {
            for part in &row.parts {
                if self.had.insert(part.is.clone()) {
                    let line =
                        json!({"what": "part", "by": "stream", "is": part.is, "text": part.text});
                    text += &format!("{line}\n");
                }
            }
            let mut line = json!({"id": row.id, "what": row.what, "by": "stream", "at_ms": at_ms, "at_us": row.at_us, "facts": row.facts});
            match row.withheld {
                Some(why) => line["withheld"] = json!(why),
                None => line["words"] = json!(row.words),
            }
            text += &format!("{line}\n");
        }
        (self.file.write_all(text.as_bytes())).map_err(|why| format!("the record: {why}"))
    }
}

/// Answers each question after the same time of the recording.
#[derive(Default)]
struct Answers {
    now_us: AtomicU64,
    whole_after_us: u64,
    /// The same of the question whether a skill fits.
    skill_us: u64,
    waits: Waits,
    asked: Mutex<Asked>,
    /// The picks of that day that are still to come about, by the replay's own clock.
    picks: Mutex<Vec<Picked>>,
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
            let whole_us = self.now_us.load(Ordering::Relaxed) + self.whole_after_us;
            let line = self.waits.of(asked.thoughts, whole_us / 1_000);
            asked.thoughts += 1;
            format!("{RECORD}{line}\nactions: none\n")
        } else {
            let what = if ask.what.is_empty() {
                "another question"
            } else {
                ask.what
            };
            *asked.others.entry(what.to_owned()).or_default() += 1;
            self.of_a_skill(&ask)
        };
        let takes_us = match ask.what {
            A_SKILL => self.skill_us,
            _ => self.whole_after_us,
        };
        let due = self.now_us.load(Ordering::Relaxed) + takes_us;
        let what = ask.what.to_owned();
        asked.out.push((due, tx, answer, what));
        rx
    }
}

impl Answers {
    /// Whether a skill fits: the pick of that day nearest to now, or none. Asked which of its kinds, the first that is offered.
    fn of_a_skill(&self, ask: &Ask) -> String {
        const WHICH: &str = "It comes in these kinds: ";
        let told = ask.messages.first().and_then(|one| one["content"].as_str());
        let told = told.unwrap_or_default();
        if let Some((_, kinds)) = told.split_once(WHICH) {
            let end = kinds.find([',', '.']).unwrap_or(kinds.len());
            return kinds[..end].to_owned();
        }
        let now_ms = self.now_us.load(Ordering::Relaxed) / 1_000;
        let picks = self.picks.lock().unwrap();
        let near = (picks.iter())
            .filter(|pick| pick.at_ms.abs_diff(now_ms) <= ONE_PICK_MS)
            .min_by_key(|pick| pick.at_ms.abs_diff(now_ms));
        near.map_or_else(|| "none".to_owned(), |pick| pick.name.clone())
    }

    /// The pick of that day that has come about now, with how it ended.
    fn came_about(&self, name: &str, asked_ms: u64) -> Option<Picked> {
        let mut picks = self.picks.lock().unwrap();
        let near = (picks.iter().enumerate())
            .filter(|(_, pick)| pick.name == name)
            .min_by_key(|(_, pick)| pick.at_ms.abs_diff(asked_ms));
        let at = near.map(|(at, _)| at)?;
        Some(picks.remove(at))
    }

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
    /// Looks with a world, and at how many of them it said what the lamp does, whether it is online, and how its arm stands.
    with_a_world: u64,
    /// Of the finds about somebody there: that they look at it, that they smile or laugh, and any other word, which begins none.
    faces: [u64; 3],
    now_by_the_world: [u64; 3],
    /// When each thought began, by which word, and which kinds of what happened stood behind an "event".
    began: Vec<(u64, &'static str, Vec<String>)>,
    /// Those that began by a turn to it though nobody had arrived or become known since the last such.
    turned_again: Vec<u64>,
    whole: usize,
    cut: usize,
    failed: Vec<String>,
    others: BTreeMap<String, u64>,
    others_let_go: BTreeMap<String, u64>,
    /// Each skill that was picked, and each wish that was tried again, with how its run ended.
    picked: Vec<Value>,
    /// Those of that day that came about here no more.
    not_picked: usize,
    took: BTreeMap<String, (u64, u64)>,
    /// What looks found where nobody has been since the older picture, and who came or went by a look alone: told with the next thought, and begin none.
    finds_nobody_there: usize,
    finds_by_the_look_alone: usize,
    /// Things that a look found, and of them the ones that weren't there before by its own word: only these begin a thought.
    things: u64,
    things_new_here: u64,
    /// The looks that were asked once more for who came by them.
    finds_asked_twice: usize,
    /// Of `--found`: when it was, when a look told it, and when the next thought began.
    found: Vec<Found>,
    from_ms: u64,
    to_ms: u64,
    /// Lines with words, and of those the ones judged as not for the lamp, by whom they were for: when, and once each.
    worded: std::collections::BTreeSet<String>,
    not_for_it: BTreeMap<String, (u64, String)>,
    /// When a face that had turned to it asked for a look.
    turned_looks: Vec<u64>,
    /// Of those, with somebody near it turned to it.
    turned_near: u64,
    looks_alone: Alone,
    own_head: OwnHead,
    /// The thoughts that began by such a look.
    by_a_place: Alone,
    /// Of those, the ones less than [`BEHIND_MS`] behind another thought: the program begins none where that one was shown the same place, and here none is shown any.
    place_after_another: u64,
    /// How long a question takes.
    a_question_ms: u64,
    /// Looks at which there was no `world/state` to go by.
    blind_ms: u64,
    run: String,
    clock: bool,
}

/// The looks with no older picture of the place beside them, of `--looks`: what went before each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Alone {
    n: u64,
    /// Within [`BEHIND_MS`] of a move of the body, and of one the recorded thinking had asked for.
    behind_a_move: u64,
    behind_its_own: u64,
    nobody_there: u64,
    /// The most of them while nobody was there without a break: so many places at most does a lamp alone go through.
    most_with_nobody: u64,
    with_nobody_now: u64,
}

/// How long an act of its own had the head without a break, and how many looks met a new place meanwhile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct OwnHead {
    now: Option<(String, u64, u64)>,
    acts: u64,
    longest_ms: u64,
    places_in_the_longest: u64,
    most_places: u64,
}

impl OwnHead {
    fn meets(&mut self) {
        if let Some((.., places)) = &mut self.now {
            *places += 1;
        }
    }

    fn is(&mut self, ask: Option<&str>, now_ms: u64) {
        if let Some((_, from_ms, places)) = &self.now {
            let (for_ms, places) = (now_ms.saturating_sub(*from_ms), *places);
            if for_ms >= self.longest_ms {
                (self.longest_ms, self.places_in_the_longest) = (for_ms, places);
            }
            self.most_places = self.most_places.max(places);
        }
        if self.now.as_ref().map(|(ask, ..)| ask.as_str()) != ask {
            self.acts += u64::from(ask.is_some());
            self.now = ask.map(|ask| (ask.to_owned(), now_ms, 0));
        }
    }
}

/// A look follows a move that began or ended so shortly before it: the smallest time between two looks.
const BEHIND_MS: u64 = 10_000;

impl Alone {
    fn saw(&mut self, now_ms: u64, moved_ms: Option<u64>, own_ms: Option<u64>, somebody: bool) {
        let behind = |at: Option<u64>| at.is_some_and(|at| now_ms.saturating_sub(at) <= BEHIND_MS);
        self.n += 1;
        self.behind_a_move += u64::from(behind(moved_ms));
        self.behind_its_own += u64::from(behind(own_ms));
        self.nobody_there += u64::from(!somebody);
        self.with_nobody_now += u64::from(!somebody);
        self.most_with_nobody = self.most_with_nobody.max(self.with_nobody_now);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Found {
    at_ms: u64,
    /// `new`, a thing that wasn't here before; `thing`, any other; `who`, seen twice and no sense knows of them; `passes`, whom the eyes know too or who isn't borne out; and `them`.
    kind: &'static str,
    looked_ms: Option<u64>,
    thought_ms: Option<u64>,
    /// The first look from then on had no older picture beside it, and no later one can say it: the thought which that one begins sees it, or none does.
    lost: bool,
}

/// How long until the thought that is told of each, the middle one and nine in ten; `None` where none came any more.
fn found_told(found: &[Found]) -> Value {
    let after = |one: &Found, until: Option<u64>| {
        until.map(|until| (until.saturating_sub(one.at_ms)) as f64 / 1_000.0)
    };
    let mut waited: Vec<_> = found
        .iter()
        .map(|one| after(one, one.thought_ms).unwrap_or(f64::INFINITY))
        .collect();
    waited.sort_by(f64::total_cmp);
    let of = |tenths: usize| {
        let nth = (waited.len() * tenths).div_ceil(10).max(1) - 1;
        waited.get(nth).filter(|s| s.is_finite())
    };
    json!({
        "n": found.len(),
        "no_look_told_it": found.iter().filter(|one| one.looked_ms.is_none()).count(),
        "of_them_in_a_place_it_did_not_know": found.iter().filter(|one| one.lost).count(),
        "no_thought_behind_it": found.iter().filter(|one| one.thought_ms.is_none()).count(),
        "a_thought_within_5_s": waited.iter().filter(|s| **s <= 5.0).count(),
        "to_the_thought_s": {"half": of(5), "nine_in_ten": of(9)},
        "each": found.iter().map(|one| json!({"at": one.at_ms, "kind": one.kind, "look_s": after(one, one.looked_ms), "thought_s": after(one, one.thought_ms)})).collect::<Vec<_>>(),
    })
}

/// The worded lines that were judged as said to somebody else or to nobody, an hour, and how many questions those that somebody said would be if each asked one: none is
/// asked while another is under way, so those that come meanwhile share the next.
fn lines_not_for_it(counted: &Counted, an_hour: impl Fn(f64) -> f64) -> Value {
    let lines = (counted.not_for_it.iter()).filter(|(line, _)| counted.worded.contains(*line));
    let mut to = BTreeMap::<&str, u64>::new();
    let mut said = Vec::new();
    for (_, (at_ms, whom)) in lines {
        *to.entry(whom).or_default() += 1;
        // Its own voice, a radio and a sound nobody made say nothing a skill is for.
        if !["own", "radio", "nobody"].contains(&whom.as_str()) {
            said.push(*at_ms);
        }
    }
    let n: u64 = to.values().sum();
    said.sort_unstable();
    let (mut questions, mut last) = (0_u64, None::<u64>);
    for at_ms in said {
        // One that hasn't begun yet when this line is judged has it in it.
        if last.is_none_or(|began| at_ms > began) {
            questions += 1;
            last = Some(last.map_or(at_ms, |began| at_ms.max(began + counted.a_question_ms)));
        }
    }
    json!({"n": n, "an_hour": an_hour(n as f64), "to": to, "questions_an_hour_if_each_asked_one": an_hour(questions as f64)})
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
            // Whoever joins has no event of that name: the stream makes it out.
            let joined = ["joined".to_owned()];
            line["events"] = json!(if kinds.is_empty() {
                &joined[..]
            } else {
                &kinds[..]
            });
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
    let mut sum = json!({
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
        "skills_picked": {
            "n": counted.picked.iter().filter(|one| one["again"] == false).count(),
            "tried_again": counted.picked.iter().filter(|one| one["again"] == true).count(),
            "of_that_day_no_more": counted.not_picked,
            "each": counted.picked,
        },
        "topics": took,
        "seconds_without_a_world": counted.blind_ms / 1_000,
        "its_own_asks_begin_with": counted.run,
        "knows_the_time_of_day": counted.clock,
    });
    let looks = counted.turned_looks.len();
    sum["looks_for_a_face_that_turned"] = json!({"n": looks, "an_hour": an_hour(looks as f64), "somebody_near_an_hour": an_hour(counted.turned_near as f64)});
    for (name, alone) in [
        ("looks_with_no_older_picture", counted.looks_alone),
        ("thoughts_by_a_place", counted.by_a_place),
    ] {
        sum[name] = json!({"n": alone.n, "an_hour": an_hour(alone.n as f64),
            "within_10_s_of_a_move": alone.behind_a_move, "of_these_the_thinkings_own": alone.behind_its_own,
            "with_nobody_there": alone.nobody_there, "most_in_one_absence": alone.most_with_nobody});
    }
    let of_all = |much: u64| 100 * much / counted.with_a_world.max(1);
    let [acts, online, arm] = counted.now_by_the_world.map(of_all);
    sum["the_world_says_of_100_looks"] =
        json!({"what_it_does": acts, "online": online, "its_arm": arm});
    let own = &counted.own_head;
    sum["its_own_acts_with_the_head"] = json!({"n": own.acts, "longest_s": own.longest_ms / 1_000,
        "new_places_in_the_longest": own.places_in_the_longest, "most_new_places_in_one": own.most_places});
    sum["lines_not_for_it"] = lines_not_for_it(counted, an_hour);
    sum["thoughts_by_a_place"]["within_10_s_of_another_thought"] =
        json!(counted.place_after_another);
    sum["finds_that_begin_none"] = json!({
        "nobody_was_there": counted.finds_nobody_there,
        "came_or_went_by_the_look_alone": counted.finds_by_the_look_alone,
    });
    let [looks, glad, other] = counted.faces;
    sum["of_who_is_there"] =
        json!({"look_at_it": looks, "smile_or_laugh": glad, "another_word": other});
    sum["things_found"] = json!({"n": counted.things, "of_them_new_here": counted.things_new_here});
    sum["looks_asked_twice"] = json!(counted.finds_asked_twice);
    if !counted.found.is_empty() {
        sum["found"] = found_told(&counted.found);
    }
    println!("{sum}");
}

/// Whether an act turns it to somebody.
fn is_at_somebody(what: &str) -> bool {
    Some(what) == pai_mind::acts::looks("person") || ["look", "look_at_face"].contains(&what)
}

/// The act of its own that has the head, and since when: this head's thinking doesn't go by it, so it's only counted.
fn own_head(act: &pai_msgs::ActNow) -> Option<(String, u64)> {
    use pai_msgs::ActFrom::{Skill, Thought};
    let held = act.head.now.as_ref()?;
    let at_somebody = held.what.as_deref().is_some_and(is_at_somebody);
    let own = matches!(held.from, Thought | Skill) && held.asked_by.is_none() && !at_somebody;
    own.then(|| (held.id.clone(), held.since_us))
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

/// One thing the world's list tells goes among what is new, just as the program's loop takes it.
fn by_the_world(
    (at_us, told): (u64, FromList),
    world: &Value,
    (run, now): (&str, u64),
    (heard_lines, sign_in): (&mut Lines, &mut TaskSignIn),
    fresh: &mut Fresh,
) {
    match told {
        FromList::Line(line) => {
            if let Some(line) = line_told(*line, Some(world), at_us) {
                let takes = heard_lines.takes(&line.id, line.again, line.heard.is_some());
                line_taken(line, &takes, fresh);
            }
        }
        FromList::Judged(verdict) => fresh.judged(*verdict),
        FromList::Became(line, became) => {
            fresh.model_answered |= became.by_model;
            let answered = match became.answered {
                true => stream::Became::Answered,
                false => stream::Became::Nothing,
            };
            fresh.answered.push((line, answered));
            if !became.together.is_empty() && !fresh.together.contains(&became.together) {
                fresh.together.push(became.together);
            }
        }
        FromList::Said(mut line, withheld) if !line.text.trim().is_empty() => {
            if withheld == Some(pai_msgs::memory_record::Withheld::SignIn) {
                line.text = pai_mind::sign_in::UNTOLD.to_owned();
                line.ask = None;
            }
            fresh.said.push(stream::Said::told(&line, at_us));
        }
        FromList::Said(..) => {}
        FromList::Ended(outcome) if !outcome.ask.starts_with(&format!("{run}-")) => {
            let heard = outcome.heard_when_cut();
            (fresh.cut).extend(heard.map(|heard| (outcome.ask.clone(), heard)));
            outcome_told(&outcome, run, now, fresh);
        }
        FromList::Ended(_) => {}
        FromList::SignIn(now) => {
            let told = sign_in_told(sign_in, &now);
            fresh.stirred |= told.is_some();
            fresh.own.extend(told);
            *sign_in = now;
        }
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
        skill_us: given.skill_ms.unwrap_or(given.whole_after_ms) * 1_000,
        waits: match given.waits.clone() {
            Waits::At(lines) => {
                let mine = |(at_ms, said)| (us(at_ms) / 1_000, said);
                Waits::At(lines.into_iter().map(mine).collect())
            }
            in_turn => in_turn,
        },
        picks: Mutex::new(
            (given.picks.iter().cloned())
                .map(|pick| Picked {
                    at_ms: us(pick.at_ms) / 1_000,
                    ..pick
                })
                .collect(),
        ),
        ..Answers::default()
    });
    let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.to_owned())
        .marked(&run)
        .only_for_what_it_waits_for();
    let mut written = None;
    if let Some(folder) = &given.record {
        let (record, rows) = DayRecord::handing();
        let at_ms = from_wall.unwrap_or(first.at_ms);
        written = Some(Written::open(folder, at_ms, rows)?);
        stream = stream.recorded(record, "replay");
    }
    let skills: Vec<_> = (given.skills.iter())
        .map(|skill| pai_thought::fits::Skill {
            name: skill.name.clone(),
            when: "One of its skills.".to_owned(),
            does: "One of its skills.".to_owned(),
            starts: Vec::new(),
            steps: skill.kinds.iter().map(|(kind, _)| kind.clone()).collect(),
            seen: skill.kinds.clone(),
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
        a_question_ms: given.whole_after_ms,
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
    let mut world = None::<(u64, Value)>;
    // Who had last turned to it, as the program keeps it for the question how somebody seems.
    let mut who_turned = stream::Turned::new();
    let mut arm_moves = pai_thought::turning::ArmMoves::default();
    // A line, whom it was for, what became of it, the lamp's words and what others did come from the world's list, as in the program's loop.
    let mut from_world = pai_thought::told::FromTheWorld::from(None);
    let mut sign_in = TaskSignIn::default();
    let own_run = format!("{run}-");
    let mut heard_lines = Lines::default();
    let mut kinds: Vec<String> = Vec::new();
    // At the first turn nobody has been told of yet.
    let mut arrived = true;
    let mut at = 0;
    let (mut tells, found) = tells(given, first.at_ms);
    counted.found = found;
    // It says when a face that has turned to it asks for a look; it is shown no picture here.
    let mut describer = pai_thought::describe::Describer::new(model.clone());
    let mut sights =
        std::collections::VecDeque::<(u64, Option<pai_thought::describe::Sight>)>::new();
    let mut sighted = 0;
    let (mut told, mut looked) = (0, 0);
    // When the body last began or ended a move, and one the recorded thinking had asked for.
    let (mut moved_ms, mut own_ms) = (None, None);
    let mut answers = Vec::<u64>::new();
    // How the runs under way will have ended, and when.
    let mut ends = Vec::<(u64, RobotOutcome)>::new();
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
                    if let Ok(line) = said.parse::<HearingLine>()
                        && line
                            .words
                            .as_deref()
                            .is_some_and(|words| !words.trim().is_empty())
                    {
                        counted.worded.insert(line.line);
                    }
                }
                CallVerdict::TOPIC => match said
                    .parse::<CallVerdict>()
                    .ok()
                    .filter(|one| one.check().is_ok())
                {
                    Some(verdict) => {
                        if verdict.settled && verdict.to_the_lamp() == Some(false) {
                            let to = verdict.said_to.and_then(|to| serde_json::to_value(to).ok());
                            let to = to.map_or_else(
                                || "not said".to_owned(),
                                |to| to.as_str().map_or_else(|| to.to_string(), str::to_owned),
                            );
                            (counted.not_for_it)
                                .entry(verdict.line.clone())
                                .or_insert((now_ms, to));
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
                        if act.kind == ActSort::Move && act.status != ActStatus::Waits {
                            moved_ms = Some(now_ms);
                            if act.id.starts_with(&run) {
                                own_ms = Some(now_ms);
                            }
                        }
                        // How its own asks began and ended is the answer to it; what anybody else did is in the world's list.
                        if !act.id.starts_with(&own_run) {
                        } else if let Some(outcome) = act.end() {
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
                // Both come from the world.
                pai_msgs::Online::TOPIC => read = said.parse::<pai_msgs::Online>().is_ok(),
                pai_msgs::ActNow::TOPIC => read = said.parse::<pai_msgs::ActNow>().is_ok(),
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
        if let Some((_, facts)) = &world {
            let now_turned = stream::turned_to_it(facts);
            if !now_turned.is_empty() {
                who_turned = now_turned;
            }
        }
        while let Some(tell) = tells.get(told).filter(|tell| tell.at_ms <= now_ms) {
            // Who came by a look alone is asked of once more, and the whole answer waits for it. What `--found` holds is real, so the second says it as well.
            let (looked_ms, since_ms) = (tell.looked_ms, tell.since_ms);
            let of_it = |one: &Tell| one.looked_ms == looked_ms && !one.what.starts_with("them");
            let came = |one: &Tell| of_it(one) && !one.twice && says_came(&one.what);
            let older_ms = looked_ms.saturating_sub(since_ms);
            let sight = sights.iter().find(|(at_ms, _)| *at_ms == older_ms);
            let sight = sight.and_then(|(_, sight)| sight.as_ref());
            let borne_out = describer.anybody_since(us(older_ms))
                && sight.is_none_or(|sight| describer.bears_out_by(sight, "came"));
            if since_ms > 0 && !borne_out && tells[told..].iter().any(came) {
                counted.finds_asked_twice += 1;
                for one in tells[told..].iter_mut().filter(|one| of_it(one)) {
                    one.at_ms = now_ms + one.at_ms.saturating_sub(looked_ms);
                    one.twice = true;
                }
                tells[told..].sort_by_key(|tell| tell.at_ms);
                continue;
            }
            match tell.what.strip_prefix("them") {
                // How somebody seems is a question of its own.
                Some(words) => {
                    let new =
                        pai_thought::face::New::given_back(words.trim(), who_turned.clone(), now);
                    let of = match (new.glance, new.begins) {
                        (true, _) => 0,
                        (false, true) => 1,
                        (false, false) => 2,
                    };
                    counted.faces[of] += 1;
                    fresh.noticed(&new);
                }
                None if tell.what == A_PLACE => {}
                None => {
                    // The older picture is the look before, wherever that looked: on the lamp it may be older, and then this holds back less.
                    let older_ms = tell.looked_ms.saturating_sub(tell.since_ms);
                    let mut new = finds(&tell.what, now, tell.since_ms * 1_000);
                    // Without the looks' own times nobody knows how old it is.
                    if tell.since_ms > 0 {
                        new.anybody = describer.anybody_since(us(older_ms));
                        let sight = sights.iter().find(|(at_ms, _)| *at_ms == older_ms);
                        let sight = sight.and_then(|(_, sight)| sight.as_ref());
                        new.others =
                            sight.is_none_or(|sight| describer.bears_out_by(sight, &new.what));
                    }
                    // Its older picture is the look before, whatever that found.
                    new.known = new.others || new.who && !says_came(&tell.what);
                    new.twice = tell.twice && says_came(&tell.what);
                    let begins = new.twice || new.anybody && (new.first || new.who && new.others);
                    counted.finds_nobody_there += usize::from(!new.anybody && !begins);
                    counted.finds_by_the_look_alone +=
                        usize::from(new.anybody && new.who && !begins);
                    if let Some(of) = tell.of.filter(|_| new.who) {
                        // As [`Fresh::saw`] parts them: whom no sense knows of, seen twice, begins one; of all others the next is told.
                        counted.found[of].kind = if new.twice && !new.others {
                            "who"
                        } else {
                            "passes"
                        };
                    }
                    counted.things += u64::from(new.thing);
                    counted.things_new_here += u64::from(new.first);
                    fresh.saw(&new);
                }
            }
            told += 1;
        }
        let facts = world.as_ref().map(|(_, world)| world);
        let somebody = facts.is_some_and(|world| world["here"]["someone"] == true);
        if somebody {
            counted.looks_alone.with_nobody_now = 0;
            counted.by_a_place.with_nobody_now = 0;
        }
        while let Some(look) = (given.looks.get(looked)).filter(|look| look.at_ms <= now_ms) {
            if look.alone {
                (counted.looks_alone).saw(now_ms, moved_ms, own_ms, somebody);
                counted.own_head.meets();
                fresh.meets(now, None);
                answers.push(now_ms + look.took_ms);
            }
            looked += 1;
        }
        // The thoughts of a replay are shown no picture, so each of these is told what the look saw as well.
        for at_ms in answers.extract_if(.., |at_ms| *at_ms <= now_ms) {
            fresh.met(at_ms * 1_000, None, "what is there");
        }
        counted.blind_ms += if facts.is_none() { tick_ms } else { 0 };
        let (mut view, _) = view_of(facts);
        // What the lamp does, whether it's online and whether its arm moves the program takes from the world alone: a recording whose world says none of it shows a lamp at rest.
        if let Some(facts) = facts {
            let by_it = [
                now_by::acts(facts).is_some(),
                now_by::online(facts).is_some(),
                now_by::arm(facts).is_some(),
            ];
            counted.with_a_world += 1;
            for (much, says) in counted.now_by_the_world.iter_mut().zip(by_it) {
                *much += u64::from(says);
            }
            let made_us = world.as_ref().map_or(now, |(at_ms, _)| us(*at_ms));
            for (at_us, moved) in arm_moves.told("recording", made_us, now_by::arm(facts)) {
                fresh.body_says(at_us, moved);
            }
        }
        for (at_us, told) in from_world.takes(&view.world, now, 0) {
            by_the_world(
                (at_us, told),
                &view.world,
                (&run, now),
                (&mut heard_lines, &mut sign_in),
                &mut fresh,
            );
        }
        let own = facts.and_then(now_by::acts).map(|(_, acts)| acts);
        let own = own.as_ref().and_then(own_head);
        let ask = own.as_ref().map(|(ask, _)| ask.as_str());
        counted.own_head.is(ask, now_ms);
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
        if view.world.is_null() {
            describer.knows_nobody();
            for (_, sight) in &mut sights {
                *sight = None;
            }
        }
        let turned = !view.world.is_null() && describer.turns(&view, now);
        for (_, sight) in &mut sights {
            describer.sees(sight);
        }
        // Who was there as each look was taken: one of the last few is the older picture of the next.
        for look in &given.looks[sighted..looked] {
            sights.push_back((look.at_ms, describer.sight()));
        }
        sighted = looked;
        while sights.len() > 8 {
            sights.pop_front();
        }
        if view.awake && turned {
            counted.turned_looks.push(now_ms);
            let people = view.world["people"].as_array().into_iter().flatten();
            let near = |one: &Value| one["near"] == true && one["turned"] == "to";
            counted.turned_near += u64::from({ people }.any(near));
            told_sooner(&mut tells[told..], given, &mut counted.found, now_ms);
        }
        for (_, end) in ends.extract_if(.., |(at_ms, _)| *at_ms <= now_ms) {
            outcome_told(&end, &run, now, &mut fresh);
        }
        model.turn(now);
        settle().await;
        for out in stream.poll(now, &view, fresh) {
            match out {
                Out::Step(..) => counted.whole += 1,
                Out::Cut(_) => counted.cut += 1,
                Out::Refused(_, why) => counted.failed.push(why.to_string()),
                Out::Failed(_, why) => counted.failed.push(why),
                Out::Fits(fit) => {
                    let Some(act) = fit.act_request() else {
                        continue;
                    };
                    let name = fit.skill.name.as_str();
                    let again = act.id.contains("-again-");
                    let (how, why) = if again {
                        (given.tries, None)
                    } else {
                        let of_that_day = model.came_about(name, fit.asked_us / 1_000);
                        of_that_day.map_or((Went::Dropped, None), |pick| (pick.went, pick.why))
                    };
                    let end = its_end(&act.id, name, how, why.as_deref(), now)
                        .ok_or("the end of a run can't be made")?;
                    counted.picked.push(json!({"at": now_ms, "skill": name, "kind": fit.step, "again": again, "went": how, "why": end.why}));
                    ends.push((now_ms + A_RUN_MS, end));
                }
                _ => {}
            }
        }
        for (word, _) in stream.take_news() {
            if word == "turned" && !std::mem::take(&mut arrived) {
                counted.turned_again.push(now_ms);
            }
            if word == "a place" {
                let last = counted.began.last();
                counted.place_after_another +=
                    u64::from(last.is_some_and(|(at, ..)| now_ms.saturating_sub(*at) < BEHIND_MS));
                counted.by_a_place.saw(now_ms, moved_ms, own_ms, somebody);
            }
            counted
                .began
                .push((now_ms, word, std::mem::take(&mut kinds)));
            // One that begins now is told of all that a look has told by now.
            for of in tells[..told].iter().filter_map(|tell| tell.of) {
                counted.found[of].thought_ms.get_or_insert(now_ms);
            }
        }
        settle().await;
        if let Some(written) = &mut written {
            written.turn(from_wall.unwrap_or(first.at_ms) + (now_ms - first.at_ms))?;
        }
        now_ms += tick_ms;
    }
    let asked = model.asked.lock().unwrap();
    counted.not_picked = model.picks.lock().unwrap().len();
    counted.others = asked.others.clone();
    counted.others_let_go = asked.let_go.clone();
    drop(asked);
    Ok(counted)
}

/// Of [`Tell::what`]: a look that says nothing of what is new, as the place was new to it, and begins a thought by [`Fresh::meets`].
const A_PLACE: &str = "a place";

/// What a look tells, once it's answered.
struct Tell {
    at_ms: u64,
    looked_ms: u64,
    what: String,
    /// How long it hadn't looked.
    since_ms: u64,
    /// Which of `--found`.
    of: Option<usize>,
    /// It was asked once more, for who came.
    twice: bool,
}

/// What the looks tell and when: of `--found`, each at the first look from then on, or without it each Nth look something.
fn tells(given: &Given, from_ms: u64) -> (Vec<Tell>, Vec<Found>) {
    let looks = &given.looks;
    let since_ms = |n: usize| {
        let before = n.checked_sub(1).map_or(from_ms, |n| looks[n].at_ms);
        looks[n].at_ms.saturating_sub(before)
    };
    let (mut tells, mut found) = (Vec::new(), Vec::new());
    for (of, (at_ms, what)) in given.found.iter().flatten().enumerate() {
        let n = looks.partition_point(|look| look.at_ms < *at_ms);
        let (tell, since_ms, lost) = match looks.get(n) {
            None if looks.is_empty() => (Some(*at_ms), 0, false),
            None => (None, 0, false),
            Some(look) if look.alone && !what.starts_with("them") => {
                (Some(look.at_ms), since_ms(n), true)
            }
            Some(look) => (Some(look.at_ms + look.took_ms), since_ms(n), false),
        };
        let new = finds(what, 0, 0);
        found.push(Found {
            at_ms: *at_ms,
            kind: match (what.starts_with("them"), new.who, new.first) {
                (true, ..) => "them",
                (_, true, _) => "passes",
                (.., true) => "new",
                _ => "thing",
            },
            looked_ms: tell,
            thought_ms: None,
            lost,
        });
        tells.extend(tell.map(|at_ms| Tell {
            at_ms,
            looked_ms: looks.get(n).map_or(at_ms, |look| look.at_ms),
            what: if lost {
                A_PLACE.to_owned()
            } else {
                what.clone()
            },
            since_ms,
            of: Some(of),
            twice: false,
        }));
    }
    if given.found.is_none() {
        let every = (0..looks.len()).filter(|n| (n + 1) % given.new_every == 0);
        tells.extend(every.map(|n| Tell {
            at_ms: looks[n].at_ms + looks[n].took_ms,
            looked_ms: looks[n].at_ms,
            what: String::new(),
            since_ms: since_ms(n),
            of: None,
            twice: false,
        }));
    }
    tells.sort_by_key(|tell| tell.at_ms);
    (tells, found)
}

/// A look for a face at `now_ms` tells what the next one by itself would have told, if that has been by now; its answer takes as long.
fn told_sooner(tells: &mut [Tell], given: &Given, found: &mut [Found], now_ms: u64) {
    for tell in tells
        .iter_mut()
        .filter(|tell| tell.looked_ms > now_ms && tell.what != A_PLACE)
    {
        let Some(of) = tell.of.filter(|of| given.found_ms(*of) <= now_ms) else {
            continue;
        };
        // The older picture stays the same one.
        tell.since_ms = tell.since_ms.saturating_sub(tell.looked_ms - now_ms);
        tell.at_ms = now_ms + (tell.at_ms - tell.looked_ms);
        tell.looked_ms = now_ms;
        found[of].looked_ms = Some(tell.at_ms);
    }
    tells.sort_by_key(|tell| tell.at_ms);
}

/// At the end of a line of `--found`: the look has somebody at the lamp's own desk.
const NEAR: &str = "[near]";

/// What a look found, `thing …`, `who …` or `them …`, for the program's own [`Fresh::saw`]. `since_us`: how long it hadn't looked.
fn finds(what: &str, now_us: u64, since_us: u64) -> pai_thought::describe::New {
    let (what, near) = match what.strip_suffix(NEAR) {
        Some(what) => (what.trim(), true),
        None => (what, false),
    };
    let (kind, words) = match what.split_once(char::is_whitespace).unwrap_or((what, "")) {
        (kind @ ("thing" | "who" | "them"), words) => (kind, words),
        _ => ("thing", what),
    };
    let who = kind == "who";
    let what = match words.trim() {
        "" => "something new here",
        words => words,
    };
    pai_thought::describe::New {
        what: what.to_owned(),
        first: !who && (words.trim().is_empty() || pai_thought::describe::is_new(words)),
        thing: !who,
        // The list doesn't say it, and nothing that begins a thought hangs on it alone.
        stood: false,
        who,
        at_us: now_us,
        within_us: since_us,
        anybody: true,
        others: true,
        known: true,
        twice: false,
        near,
        forgot_us: 0,
    }
}

/// Whether a find is that somebody came. Where it isn't said which of the two, it is.
fn says_came(what: &str) -> bool {
    let words = what
        .strip_prefix("who")
        .map(|words| words.trim().to_lowercase());
    words.is_some_and(|words| !words.starts_with("left"))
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
            "people": [{"track": "t-1", "visit": {"id": "v-1"}, "facing": facing, "turned": if facing { "to" } else { "away" }}]}})
    }

    fn event(at_s: u64, kind: &str) -> Value {
        json!({"t": "world/events", "at": 1_798_000_000_000_u64 + at_s * 1_000,
            "b": {"kind": kind, "at_us": (500_000 + at_s * 1_000) * 1_000, "ref": "t-2"}})
    }

    async fn count(of: Vec<Value>, waits: &[&str], looks: &[u64]) -> Counted {
        count_found(of, waits, looks, None).await
    }

    async fn count_found(
        of: Vec<Value>,
        waits: &[&str],
        looks: &[u64],
        found: Option<&[u64]>,
    ) -> Counted {
        count_found_as("thing new, a cup", of, waits, looks, found).await
    }

    async fn count_found_as(
        what: &str,
        of: Vec<Value>,
        waits: &[&str],
        looks: &[u64],
        found: Option<&[u64]>,
    ) -> Counted {
        let text: Vec<_> = of.iter().map(Value::to_string).collect();
        let given = Given {
            file: PathBuf::new(),
            waits: Waits::read(&waits.join("\n")).unwrap(),
            looks: looks
                .iter()
                .map(|at_s| Look {
                    at_ms: 1_798_000_000_000 + at_s * 1_000,
                    ..Look::default()
                })
                .collect(),
            new_every: 2,
            found: found.map(|found| {
                let at = |at_s: &u64| (1_798_000_000_000 + at_s * 1_000, what.to_owned());
                found.iter().map(at).collect()
            }),
            whole_after_ms: 3_000,
            wall: None,
            skills: skills_of("sip-of-water").unwrap().0,
            picks: Vec::new(),
            tries: Went::Did,
            skill_ms: None,
            record: None,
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

    /// The same one's looks at it begin a thought once, by the program's own count of them; a smile is another reason, any other word is none.
    #[tokio::test]
    async fn who_looks_at_it_again_and_again_begins_one() {
        for (what, of_each) in [
            ("them looks at you", [3, 0, 0]),
            ("them smiles at you", [0, 3, 0]),
            ("them reads", [0, 0, 3]),
        ] {
            let of: Vec<_> = (0..260)
                .map(|at_s| world(at_s, "fresh", at_s >= 50))
                .collect();
            let found = Some(&[60, 120, 180][..]);
            let counted = count_found_as(what, of, &["nothing"], &[], found).await;
            assert_eq!(counted.faces, of_each, "{what}");
            let later = began(&counted).iter().filter(|(at, _)| *at >= 100).count();
            assert_eq!(
                later,
                if what.contains("smiles") { 2 } else { 0 },
                "{what}: {:?}",
                began(&counted)
            );
        }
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

    /// By the clock each says what the newest of that day had said, however many there are: the look promised in two minutes comes when it did.
    #[tokio::test]
    async fn a_wait_by_the_clock_is_the_one_of_that_moment() {
        let at = |at_s: u64| 1_798_000_000_000 + at_s * 1_000;
        let mut of: Vec<_> = (0..400).map(|at_s| world(at_s, "fresh", false)).collect();
        of.push(event(100, "arrived"));
        let waits: Vec<_> = [(0, "nothing"), (50, "laughter"), (102, "again in 2")]
            .map(|(at_s, said)| format!("{} waits for: {said}", at(at_s)))
            .into();
        let waits: Vec<&str> = waits.iter().map(String::as_str).collect();
        let counted = count(of, &waits, &[]).await;
        let first: Vec<_> = began(&counted).into_iter().take(3).collect();
        assert_eq!(first[..2], [(0, "first"), (100, "event")]);
        assert_eq!(first[2].1, "looks up");
        assert!((218..=226).contains(&first[2].0), "{first:?}");
        assert!(Waits::read("5 nothing\nlaughter").is_err() && Waits::read(" ").is_err());
        assert_eq!(
            Waits::read("again in 4\nwaits for: 2 people").unwrap(),
            Waits::InTurn(vec!["again in 4".to_owned(), "2 people".to_owned()])
        );
    }

    /// A visit that began anew with nobody arrived is no turn to be told of since the door's 19:24, so none is told apart either.
    #[tokio::test]
    async fn a_turn_in_a_new_visit_is_none_where_nobody_arrived() {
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
                (112, "event"),
                (120, "turned")
            ]
        );
        assert!(counted.turned_again.is_empty());
    }

    /// What truly was there begins one at the first look from then on, and no look that found nothing does. Told with how long each took; what no
    /// look comes for any more is told of too.
    #[tokio::test]
    async fn what_was_truly_found_begins_one_at_the_next_look() {
        let of: Vec<_> = (0..200).map(|at_s| world(at_s, "fresh", false)).collect();
        let looks = [20, 40, 60, 80, 100];
        let counted = count_found(of.clone(), &["nothing"], &looks, Some(&[40, 85, 90, 150])).await;
        assert_eq!(
            began(&counted),
            [(0, "first"), (40, "looked"), (100, "looked")]
        );
        let told = found_told(&counted.found);
        assert_eq!(
            (
                &told["n"],
                &told["no_look_told_it"],
                &told["a_thought_within_5_s"]
            ),
            (&json!(4), &json!(1), &json!(1)),
            "{told}"
        );
        assert_eq!(told["each"][1]["look_s"], 15.0);
        assert_eq!(told["each"][3]["thought_s"], Value::Null);
        // Without the looks' own times each is told as it is; with none found no look begins one.
        let counted = count_found(of.clone(), &["nothing"], &[], Some(&[40, 85])).await;
        assert_eq!(
            began(&counted),
            [(0, "first"), (40, "looked"), (85, "looked")]
        );
        let counted = count_found(of, &["nothing"], &looks, Some(&[])).await;
        assert_eq!(began(&counted), [(0, "first")]);
    }

    /// Somebody comes whom no sense has noticed: the look is asked once more, and then they begin a thought. Whoever left by it alone begins none.
    #[tokio::test]
    async fn who_came_by_a_look_alone_begins_one_after_a_second_answer() {
        let nobody = |at_s| {
            let mut world = world(at_s, "fresh", false);
            world["b"]["people"] = json!([]);
            world["b"]["people_in_view"] = json!(0);
            world["b"]["here"]["someone"] = json!(false);
            world
        };
        let empty = || (0..120).map(nobody).collect::<Vec<_>>();
        for (what, twice, none) in [("who a man", 1, 0), ("who left, a man", 0, 1)] {
            let looks = [20, 40, 60, 80, 100];
            let counted = count_found_as(what, empty(), &["nothing"], &looks, Some(&[30])).await;
            let looked = began(&counted).iter().any(|(_, word)| *word == "looked");
            assert_eq!(looked, twice == 1, "{what}");
            assert_eq!(
                (counted.finds_asked_twice, counted.finds_nobody_there),
                (twice, none)
            );
        }
    }

    /// With somebody there, whom only a look has seen begins one, once it has seen them twice; of whom the eyes know too the next one is told.
    #[tokio::test]
    async fn whom_only_a_look_has_seen_begins_one_and_whom_the_eyes_know_does_not() {
        for (eyes_know, kind) in [(false, "who"), (true, "passes")] {
            let of: Vec<_> = (0..120)
                .map(|at_s| {
                    let mut world = world(at_s, "fresh", false);
                    if eyes_know && at_s >= 35 {
                        let second = json!({"track": "t-2", "visit": {"id": "v-2"}, "facing": false, "turned": "away"});
                        world["b"]["people"].as_array_mut().unwrap().push(second);
                        world["b"]["people_in_view"] = json!(2);
                    }
                    world
                })
                .collect();
            let looks = [20, 40, 60, 80, 100];
            let counted =
                count_found_as("who came, a man", of, &["nothing"], &looks, Some(&[36])).await;
            let looked = began(&counted).iter().any(|(_, word)| *word == "looked");
            assert_eq!(looked, !eyes_know, "{:?}", began(&counted));
            assert_eq!(counted.found[0].kind, kind);
        }
    }

    /// Where nobody has been since the look before, a find begins none, and is counted. Once somebody has been there it does as ever.
    #[tokio::test]
    async fn a_find_in_a_room_where_nobody_was_begins_none() {
        let nobody = |at_s| {
            let mut world = world(at_s, "fresh", false);
            world["b"]["people"] = json!([]);
            world["b"]["people_in_view"] = json!(0);
            world["b"]["here"]["someone"] = json!(false);
            world
        };
        let empty: Vec<_> = (0..120).map(nobody).collect();
        let looks = [20, 40, 60, 80, 100];
        let counted = count_found(empty.clone(), &["nothing"], &looks, Some(&[30, 70])).await;
        assert!(!began(&counted).iter().any(|(_, word)| *word == "looked"));
        assert_eq!(counted.finds_nobody_there, 2);
        let mut passed = empty;
        for at_s in 62..72 {
            passed[at_s] = world(at_s as u64, "fresh", false);
        }
        let counted = count_found(passed, &["nothing"], &looks, Some(&[30, 70])).await;
        assert_eq!(counted.finds_nobody_there, 1);
    }

    /// Somebody turns to it and smiles: the look that asks for tells it, and not the next by itself, a minute later. A glance asks for none.
    #[tokio::test]
    async fn a_face_that_turns_to_it_has_its_smile_told_sooner() {
        let of: Vec<_> = (0..200)
            .map(|at_s| world(at_s, "fresh", (100..110).contains(&at_s)))
            .collect();
        let counted = count_found(of, &["nothing"], &[20, 160], Some(&[100])).await;
        let first = counted.from_ms;
        let looks: Vec<_> = (counted.turned_looks.iter())
            .map(|at| (at - first) / 1_000)
            .collect();
        assert_eq!(looks, [101]);
        assert_eq!(counted.found[0].looked_ms, Some(counted.turned_looks[0]));
        assert!(began(&counted).iter().all(|(at_s, _)| *at_s < 110));
    }

    /// What a look with nothing to hold it against follows on: a move just before, its own among them, and how many there are till somebody comes.
    #[test]
    fn a_look_alone_is_counted_by_what_went_before_it() {
        let mut alone = Alone::default();
        alone.saw(20_000, Some(12_000), Some(12_000), false);
        alone.saw(40_000, Some(35_000), Some(12_000), false);
        alone.with_nobody_now = 0;
        alone.saw(60_000, Some(35_000), None, true);
        alone.saw(80_000, None, None, false);
        assert_eq!(
            (alone.n, alone.behind_a_move, alone.behind_its_own),
            (4, 2, 1)
        );
        assert_eq!((alone.nobody_there, alone.most_with_nobody), (3, 2));
    }

    /// Three lines in a row said to each other are two questions, as the third shares the second's; what a radio said is counted and asks none.
    #[test]
    fn lines_for_somebody_else_are_counted_with_the_questions_they_would_ask() {
        let mut counted = Counted {
            a_question_ms: 3_000,
            ..Counted::default()
        };
        let lines = [
            (1_000, "person"),
            (2_000, "person"),
            (3_000, "self"),
            (9_000, "radio"),
            (20_000, "person"),
        ];
        for (n, (at_ms, to)) in lines.into_iter().enumerate() {
            let line = format!("l-{n}");
            counted.worded.insert(line.clone());
            counted.not_for_it.insert(line, (at_ms, to.to_owned()));
        }
        // One with no words is none.
        (counted.not_for_it).insert("l-9".to_owned(), (30_000, "nobody".to_owned()));
        let told = lines_not_for_it(&counted, |n| n);
        assert_eq!((&told["n"], &told["to"]["person"]), (&json!(5), &json!(3)));
        assert_eq!(told["questions_an_hour_if_each_asked_one"], 3.0);
    }

    /// A look tells once it's answered. One with no older picture beside it says how somebody is, and never what is different; and the next one is held
    /// against that picture, so what came before it is found by none.
    #[test]
    fn a_look_with_nothing_beside_it_loses_a_thing_for_good() {
        let look = |line: &str| Look::read(line).unwrap();
        let given = Given {
            file: PathBuf::new(),
            waits: Waits::default(),
            looks: vec![look("20000 4000"), look("40000 1000 alone"), look("60000")],
            new_every: 5,
            found: Some(vec![
                (15_000, "thing a cup".to_owned()),
                (30_000, "who a woman".to_owned()),
                (31_000, "them smiles at you".to_owned()),
                (50_000, "a book".to_owned()),
                (70_000, "thing a pen".to_owned()),
            ]),
            whole_after_ms: 3_000,
            wall: None,
            skills: Vec::new(),
            picks: Vec::new(),
            tries: Went::Did,
            skill_ms: None,
            record: None,
        };
        let (tells, found) = tells(&given, 0);
        let told: Vec<_> = (tells.iter())
            .map(|tell| (tell.at_ms, tell.of, tell.since_ms))
            .collect();
        assert_eq!(
            told,
            [
                (24_000, Some(0), 20_000),
                (40_000, Some(1), 20_000),
                (41_000, Some(2), 20_000),
                (60_000, Some(3), 20_000)
            ]
        );
        let lost: Vec<_> = found.iter().map(|one| one.lost).collect();
        assert_eq!(lost, [false, true, false, false, false]);
        assert_eq!(found[4].looked_ms, None);
        assert!(Look::read("20000 soon").is_none());
    }

    /// A look at a place it doesn't know begins none by itself: the cup put there before is seen with the next thought.
    #[tokio::test]
    async fn a_place_it_does_not_know_waits_for_the_next_thought() {
        let mut of: Vec<_> = (0..200)
            .map(|at_s| world(at_s, "fresh", false).to_string())
            .collect();
        of.push(event(150, "arrived").to_string());
        let at = |at_s: u64| 1_798_000_000_000 + at_s * 1_000;
        let given = Given {
            file: PathBuf::new(),
            waits: Waits::read("nothing").unwrap(),
            looks: vec![Look::read(&format!("{} 4000 alone", at(100))).unwrap()],
            new_every: 5,
            found: Some(vec![(at(90), "thing a cup".to_owned())]),
            whole_after_ms: 3_000,
            wall: None,
            skills: Vec::new(),
            picks: Vec::new(),
            tries: Went::Did,
            skill_ms: None,
            record: None,
        };
        let counted = replay(&lines(&of.join("\n")).unwrap(), &given)
            .await
            .unwrap();
        let by: Vec<_> = (began(&counted).into_iter())
            .filter(|(at_s, _)| *at_s > 0)
            .collect();
        assert_eq!(by, [(150, "event")]);
        assert!(counted.found[0].thought_ms.is_some_and(|ms| ms >= at(150)));
        assert_eq!((counted.looks_alone.n, counted.by_a_place.n), (1, 0));
    }

    /// Whoever came into the picture is told as somebody, and all else as a thing, as the program does where a look doesn't say.
    #[test]
    fn a_find_is_of_the_kind_its_line_says() {
        let of = |line: &str| {
            let new = finds(line, 9, 5);
            (new.what, new.thing, new.who)
        };
        assert_eq!(of("who a woman"), ("a woman".to_owned(), false, true));
        assert_eq!(
            of("them smiles at you"),
            ("smiles at you".to_owned(), true, false)
        );
        assert_eq!(of("thing a cup"), ("a cup".to_owned(), true, false));
        let near = finds("who came, a man [near]", 9, 5);
        assert_eq!((near.what.as_str(), near.near), ("came, a man", true));
        assert!(!finds("who came, a man", 9, 5).near);
        assert!(finds("thing new, a cup", 9, 5).first && !finds("thing moved, a cup", 9, 5).first);
        assert_eq!(of("two cups"), ("two cups".to_owned(), true, false));
        assert_eq!(of(""), ("something new here".to_owned(), true, false));
    }

    /// The air is stuffy for ten minutes while others talk now and then, and that day it was picked each minute. How often it's picked anew is the program's own.
    #[tokio::test]
    async fn a_pick_of_that_day_comes_about_where_the_skill_is_on_offer() {
        let at = |at_s: u64| 1_798_000_000_000 + at_s * 1_000;
        let mut of: Vec<_> = (0..600)
            .map(|at_s| world(at_s, "stuffy", false).to_string())
            .collect();
        // Something happens each minute, so that it is asked again.
        of.extend((1..10).map(|n| event(n * 60, "arrived").to_string()));
        let picks: String = (1..10)
            .map(|n| format!("{} stuffy-air dropped others_are_talking\n", at(n * 60 + 6)))
            .collect();
        for (offered, tries) in [
            ("stuffy-air stuffy=air.feel dusty=air.dust", Went::Did),
            ("stuffy-air stuffy=air.feel dusty=air.dust", Went::Dropped),
            ("stuffy-air stuffy=air.dust", Went::Did),
        ] {
            let (skills, picks) = skills_of(&format!("{offered}\n{picks}")).unwrap();
            assert_eq!((skills.len(), picks.len()), (1, 9));
            let given = Given {
                file: PathBuf::new(),
                waits: Waits::read("nothing").unwrap(),
                looks: Vec::new(),
                new_every: 5,
                found: None,
                whole_after_ms: 3_000,
                wall: None,
                skills,
                picks,
                tries,
                skill_ms: Some(9_000),
                record: None,
            };
            let mut lines = lines(&of.join("\n")).unwrap();
            lines.sort_by_key(|line| line.at_ms);
            let counted = replay(&lines, &given).await.unwrap();
            let new = (counted.picked.iter()).filter(|one| one["again"] == false);
            let new: Vec<_> = new.collect();
            if offered.ends_with("stuffy=air.dust") {
                // Nothing in the world tells of its only kind.
                assert_eq!((new.len(), counted.not_picked), (0, 9));
                continue;
            }
            assert!(!new.is_empty(), "{counted:?}");
            assert_eq!(new[0]["kind"], "stuffy");
            assert_eq!(new[0]["why"], "others_are_talking");
            assert!(counted.others[A_SKILL] >= 1);
            assert_eq!(new.len() + counted.not_picked, 9);
            // The wish stands: it is picked once and not each minute.
            assert_eq!(new.len(), 1, "{:?}", counted.picked);
        }
        assert!(skills_of("1798000000000").is_err());
        assert!(skills_of("stuffy-air stuffy").is_err());
        let (skills, picks) = skills_of("5 light-out did").unwrap();
        assert_eq!(skills[0].name, "light-out");
        assert_eq!((picks[0].went, &picks[0].why), (Went::Did, &None));
    }

    /// What somebody said is taken from the world's list, once, with its words; what stood there at the beginning is new to nobody.
    #[test]
    fn a_line_is_taken_from_the_worlds_list_once() {
        let line = |n: u64, id: &str| {
            json!({"n": n, "kind": "heard", "at_us": 100 * n, "since_us": 10, "ref": id,
                "heard": {"words": "the red cup", "faced": false}})
        };
        let world = |entries: Vec<Value>| json!({"happened": {"n": entries.len(), "entries": entries}, "self": {"last": []}, "signals": {}});
        let mut from = pai_thought::told::FromTheWorld::from(None);
        let (mut lines, mut sign_in) = (Lines::default(), TaskSignIn::default());
        let mut heard = Vec::new();
        for entries in [
            vec![line(1, "l-1")],
            vec![line(1, "l-1"), line(2, "l-2")],
            vec![line(1, "l-1"), line(2, "l-2")],
        ] {
            let (world, mut fresh) = (world(entries), Fresh::default());
            for told in from.takes(&world, 900, 0) {
                by_the_world(
                    told,
                    &world,
                    ("r-1", 900),
                    (&mut lines, &mut sign_in),
                    &mut fresh,
                );
            }
            assert_eq!(fresh.heard.len(), fresh.line_ids.len());
            heard.push(fresh.line_ids);
        }
        assert_eq!(heard, [vec![], vec!["l-2".to_owned()], vec![]]);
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
