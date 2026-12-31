//! The world's list beside the topics (#13331, 31 December): what `pai-thought` still takes from `hearing/line`, `voice/line`, `call/verdict`, `act/progress`,
//! `mind/decision` and `tasks/sign_in` is taken from `world/state` as well, each as the same message ([`pai_msgs::Happened::line`] and its fellows), and held against it.
//! Whatever differs is written in the journal by its field, never with a word of what was said. Once nothing differs the topic goes.
use pai_msgs::{
    CallVerdict, Happened, HearingLine, LastAct, LineBecame, MindCause, MindDecision, RobotOutcome,
    SaidLine, TaskSignIn, Went,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// One thing that happened, as its own topic would have said it.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    Line(HearingLine),
    Judged(CallVerdict),
    Said(SaidLine),
    Ended(RobotOutcome),
    Became(String, LineBecame),
    SignIn(TaskSignIn),
}

/// How long both have to say it before one of them is held to have said nothing: for the journal alone.
const BOTH_US: u64 = 10_000_000;

/// What the list can't have, and nothing here is told or begun by.
fn is_left_out(kind: &str, field: &str) -> bool {
    match kind {
        // The hearing never knows who said it: the world's word is the better one, and is what is told today too.
        "line" => {
            matches!(
                field,
                "who" | "face" | "seen_by" | "not_by" | "faced" | "sound" | "called"
            )
        }
        // One told in its line's entry has that one's time, some milliseconds before.
        "judged" => matches!(
            field,
            "score"
                | "waited_ms"
                | "over"
                | "stop_sound"
                | "seems_for_it"
                | "name_read"
                | "care"
                | "at_us"
                | "again"
        ),
        "said" => matches!(field, "request" | "scope"),
        "ended" => matches!(field, "took_ms" | "at_us"),
        _ => false,
    }
}

#[derive(Debug, Default)]
struct Pair {
    topic: Option<Value>,
    list: Option<Value>,
    since_us: u64,
    /// Which act it is of, for the journal.
    what: String,
}

/// What the world has told so far, and what waits to be held against the topics.
#[derive(Debug, Default)]
pub struct Beside {
    /// The entries as they stood last, by number: one may be put right under its old number.
    entries: Option<BTreeMap<u64, Value>>,
    last: Vec<LastAct>,
    early: Option<CallVerdict>,
    sign_in: Option<TaskSignIn>,
    pairs: BTreeMap<(&'static str, String), Pair>,
    /// When each line was settled, by its own topic: a call that was settled as it was made stands in the list alone.
    settled: std::collections::VecDeque<(String, u64)>,
    same: u64,
    differ: u64,
}

impl Told {
    fn key(&self) -> (&'static str, String) {
        match self {
            Self::Line(line) => ("line", line.line.clone()),
            Self::Judged(verdict) if verdict.settled => ("judged", verdict.line.clone()),
            Self::Judged(verdict) => ("early", verdict.line.clone()),
            // Some of its own lines have neither: then the words tell one from the other, here alone and never in the journal.
            Self::Said(line) => (
                "said",
                (line
                    .ask
                    .as_ref()
                    .or(line.answers.as_ref())
                    .unwrap_or(&line.text))
                .trim()
                .to_owned(),
            ),
            Self::Ended(end) => ("ended", end.ask.clone()),
            Self::Became(line, _) => ("became", line.clone()),
            Self::SignIn(_) => ("sign_in", String::new()),
        }
    }

    fn wire(&self) -> Value {
        fn of(it: &impl Serialize) -> Value {
            serde_json::to_value(it).unwrap_or_default()
        }
        match self {
            Self::Line(line) => of(line),
            Self::Judged(verdict) => of(verdict),
            Self::Said(line) => {
                let mut line = line.clone();
                line.text = line.text.trim().to_owned();
                of(&line)
            }
            // Of the lamp's words the list has no more than that they were said, or how much of them was heard.
            Self::Ended(end) if of_words(end) => {
                json!({"outcome": end.outcome, "heard": end.heard_when_cut()})
            }
            Self::Ended(end) => of(end),
            Self::Became(_, became) => of(became),
            Self::SignIn(sign_in) => of(sign_in),
        }
    }

    fn what(&self) -> String {
        match self {
            // The world tells a whole act, and lets go of what it is made of.
            Self::Ended(end) if end.cause.is_some() => {
                format!(" of {}, asked by another act", end.what)
            }
            Self::Ended(end) => format!(" of {}", end.what),
            _ => String::new(),
        }
    }

    /// What the talk made of the lines of `decision`, each by itself. Told again as its words are over, it was made long before.
    pub fn became(decision: &MindDecision) -> Vec<Self> {
        if decision.cause != MindCause::Line || decision.over.is_some() {
            return Vec::new();
        }
        let lines = || decision.also.iter().chain([&decision.cause_id]);
        let became = LineBecame {
            answered: decision.answered(),
            by_model: decision.model_answered(),
            together: match decision.also.is_empty() {
                true => Vec::new(),
                false => lines().cloned().collect(),
            },
        };
        lines()
            .map(|line| Self::Became(line.clone(), became.clone()))
            .collect()
    }
}

fn of_words(end: &RobotOutcome) -> bool {
    end.who == pai_msgs::Actor::Voice && matches!(end.outcome, Went::Did | Went::Cut)
}

/// What is new in `told` beside `was`, the same entry as it stood before.
fn news(was: Option<&Happened>, told: &Happened, out: &mut Vec<Told>) {
    let line = told.line();
    if line != was.and_then(Happened::line) {
        out.extend(line.map(Told::Line));
    }
    let verdict = told.as_verdict();
    if verdict != was.and_then(Happened::as_verdict) {
        out.extend(verdict.map(Told::Judged));
    }
    let became = |told: &Happened| told.heard.as_ref()?.became.clone();
    if became(told) != was.and_then(became)
        && let (Some(line), Some(became)) = (told.r#ref.clone(), became(told))
    {
        out.push(Told::Became(line, became));
    }
    // Cut or not: the words were told as they began, and their end says the rest.
    if was.is_none() {
        out.extend(told.as_said().map(Told::Said));
    }
    let end = |told: &Happened| told.as_outcome().or_else(|| told.as_end_of_words());
    let ended = end(told);
    if ended != was.and_then(end) {
        out.extend(ended.map(Told::Ended));
    }
}

impl Beside {
    /// What `world` (`world/state`) tells that it didn't before, in its order. The first one is where it begins: what stood there was told to somebody else.
    pub fn takes(&mut self, world: &Value) -> Vec<Told> {
        let mut out = Vec::new();
        let Some(entries) = world["happened"]["entries"].as_array() else {
            return out;
        };
        let now: BTreeMap<u64, Value> = (entries.iter())
            .filter_map(|entry| Some((entry["n"].as_u64()?, entry.clone())))
            .collect();
        let read = |entry: &Value| serde_json::from_value::<Happened>(entry.clone()).ok();
        let began = self.entries.is_some();
        let was = self.entries.replace(now).unwrap_or_default();
        for (n, entry) in self.entries.iter().flatten() {
            let before = was.get(n);
            if before != Some(entry)
                && let Some(told) = read(entry)
            {
                news(before.and_then(read).as_ref(), &told, &mut out);
            }
        }
        let part = |value: &Value| value.clone();
        let last: Vec<LastAct> =
            serde_json::from_value(part(&world["self"]["last"])).unwrap_or_default();
        for act in &last {
            let of_words =
                act.act == RobotOutcome::SAY || act.act == "talk" || act.act.starts_with("say.");
            if of_words && act.outcome == Went::Did && !self.last.contains(act) {
                out.push(Told::Ended(RobotOutcome {
                    ask: act.ask.clone(),
                    cause: act.cause.clone(),
                    who: pai_msgs::Actor::Voice,
                    what: act.act.clone(),
                    outcome: act.outcome,
                    effect: None,
                    changes: Vec::new(),
                    why: act.why.clone(),
                    by: act.by.clone(),
                    by_ask: act.by_ask.clone(),
                    from: None,
                    at_us: 0,
                    took_ms: 0,
                    undone: Vec::new(),
                    heard: act.heard,
                }));
            }
        }
        self.last = last;
        let verdict: Option<CallVerdict> =
            serde_json::from_value(part(&world["signals"]["verdict"])).ok();
        // A settled one stands in the list.
        if let Some(early) = verdict.filter(|verdict| !verdict.settled)
            && self.early.as_ref() != Some(&early)
        {
            out.push(Told::Judged(early.clone()));
            self.early = Some(early);
        }
        let sign_in: Option<TaskSignIn> =
            serde_json::from_value(part(&world["self"]["sign_in"])).ok();
        if let Some(sign_in) = sign_in.filter(|now| self.sign_in.as_ref() != Some(now)) {
            out.push(Told::SignIn(sign_in.clone()));
            self.sign_in = Some(sign_in);
        }
        match began {
            true => out,
            false => Vec::new(),
        }
    }

    /// `told` was said by its own topic, or by the world's list.
    pub fn says(&mut self, told: &Told, by_list: bool, now_us: u64) {
        if let Told::Judged(verdict) = told {
            // A word that settles nothing and calls nobody is a sign for the light alone.
            if !verdict.settled && !verdict.called.open {
                return;
            }
            if verdict.settled && !by_list {
                if self.settled.len() == pai_msgs::WorldHappened::ENTRIES_MOST {
                    self.settled.pop_front();
                }
                self.settled.push_back((verdict.line.clone(), now_us));
            }
        }
        let pair = self.pairs.entry(told.key()).or_insert_with(|| Pair {
            since_us: now_us,
            what: told.what(),
            ..Pair::default()
        });
        let side = if by_list {
            &mut pair.list
        } else {
            &mut pair.topic
        };
        *side = Some(told.wire());
    }

    /// What both have had their time to say, held against each other: a line for the journal for each that differs.
    pub fn differs(&mut self, now_us: u64) -> Vec<String> {
        let due = |_: &_, pair: &mut Pair| now_us.saturating_sub(pair.since_us) >= BOTH_US;
        let mut lines = Vec::new();
        for ((kind, id), pair) in self.pairs.extract_if(.., due) {
            // Settled in the same look as it was made: only the settled word was ever there to be read.
            let at_once = |(line, us): &(String, u64)| *line == id && *us == pair.since_us;
            if kind == "early" && self.settled.iter().any(at_once) {
                continue;
            }
            let what = &pair.what;
            let said = match (&pair.topic, &pair.list) {
                (Some(topic), Some(list)) => {
                    let mut fields: Vec<&String> = (topic.as_object().into_iter().flatten())
                        .chain(list.as_object().into_iter().flatten())
                        .map(|(field, _)| field)
                        .filter(|field| topic[*field] != list[*field] && !is_left_out(kind, field))
                        .collect();
                    fields.sort();
                    fields.dedup();
                    if fields.is_empty() {
                        self.same += 1;
                        continue;
                    }
                    let fields: Vec<&str> = fields.into_iter().map(String::as_str).collect();
                    format!("{kind}{what}: {} differ", fields.join(", "))
                }
                (Some(_), None) => format!("{kind}{what}: not in world/state"),
                _ => format!("{kind}{what}: in world/state alone"),
            };
            self.differ += 1;
            lines.push(format!(
                "beside: {said} ({} the same so far, {} not)",
                self.same, self.differ
            ));
        }
        lines
    }

    /// What was told is forgotten: nothing of it waits here.
    pub fn forget(&mut self) {
        self.pairs.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(entries: Value) -> Value {
        json!({"happened": {"n": 9, "entries": entries}, "self": {"doing": [], "last": []}, "signals": {}})
    }

    /// The line of the topic and the one of the list are held against each other by their fields, and no word is written.
    #[test]
    fn what_differs_is_named_by_its_field() {
        let mut beside = Beside::default();
        assert!(beside.takes(&world(json!([]))).is_empty());
        let heard = json!([{"n": 1, "kind": "heard", "at_us": 20, "since_us": 10, "ref": "l-1",
            "heard": {"words": "the red cup", "faced": false, "language": "en"}}]);
        let told = beside.takes(&world(heard.clone()));
        let [Told::Line(line)] = told.as_slice() else {
            panic!("{told:?}")
        };
        assert_eq!((line.line.as_str(), line.start_us), ("l-1", 10));
        // The same list again is nothing new.
        assert!(beside.takes(&world(heard)).is_empty());
        beside.says(&told[0], true, 0);
        let mut other = line.clone();
        other.harm = true;
        beside.says(&Told::Line(other), false, 5);
        assert!(beside.differs(5).is_empty());
        assert_eq!(
            beside.differs(BOTH_US),
            ["beside: line: harm differ (0 the same so far, 1 not)"]
        );
    }
}
