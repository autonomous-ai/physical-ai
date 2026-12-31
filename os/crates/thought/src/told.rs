//! What happened, from the world's list and from nowhere else (contract 0.592; the product owner, 31 December: "one single source of truth for all programs"). A line,
//! the judgment on it, what the talk made of it, the lamp's own words, how an act ended and how far a sign-in is: each comes out of `world/state` once, as the message its
//! own topic says ([`Happened::line`] and its fellows).
use pai_msgs::memory_record::Withheld;
use pai_msgs::{
    AgainHad, CallKind, CallVerdict, Called, Happened, HearingLine, LastAct, LineBecame, ReadAgain,
    RobotOutcome, SaidLine, SaidTo, TaskSignIn, TasksFrom, TasksProgress, Went, WorldHappened,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};

/// One thing that happened, as its own topic would have said it.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    Line(Box<HearingLine>),
    Judged(Box<CallVerdict>),
    /// With why no record may have its words.
    Said(SaidLine, Option<Withheld>),
    Ended(Box<RobotOutcome>),
    Became(String, LineBecame),
    SignIn(TaskSignIn),
}

/// What of a verdict makes it another one.
type Judged = (Called, Option<SaidTo>, Option<CallKind>, bool);

fn judged(verdict: &CallVerdict) -> Judged {
    (
        verdict.called,
        verdict.said_to,
        verdict.kind,
        verdict.name_confirmed,
    )
}

/// How far it has come in what the world tells.
#[derive(Debug, Default)]
pub struct FromTheWorld {
    /// The entries as they stood last, by number: one may be put right under its old number. None before the first world.
    entries: Option<BTreeMap<u64, Value>>,
    /// The last that a thinking before this one had been told.
    told: Option<u64>,
    /// Each line's last judgment. It may come once more in the line's own entry, as the one beside it gives way.
    judged: VecDeque<(String, Judged)>,
    last: Vec<LastAct>,
    early: Option<CallVerdict>,
    sign_in: Option<TaskSignIn>,
}

fn read<T: for<'a> Deserialize<'a>>(value: &Value) -> Option<T> {
    T::deserialize(value).ok()
}

/// The words of a line and how its second reading goes. Who said it, as that is known better, is no other line.
fn words(line: &HearingLine) -> (Option<&String>, bool, Option<ReadAgain>, Option<&String>) {
    (
        line.words.as_ref(),
        line.words_unknown,
        line.again,
        line.first_words.as_ref(),
    )
}

impl FromTheWorld {
    /// Goes on where a thinking before this one had been told (`mind/state`'s `told`). With none, what stands there at its start was told to nobody it knows of, and
    /// is let be, as a program that only began to listen.
    pub fn from(told: Option<u64>) -> Self {
        Self {
            told,
            ..Self::default()
        }
    }

    /// What `world` (`world/state`) tells that it didn't before, in its order, with when each was. What was before `forgot_us`, the newest forget known here, isn't
    /// taken from a world that hasn't heard of it yet.
    pub fn takes(&mut self, world: &Value, now_us: u64, forgot_us: u64) -> Vec<(u64, Told)> {
        let mut out = Vec::new();
        let happened = &world["happened"];
        if world.is_null() {
            return out;
        }
        // A world with no list yet is one in which nothing has happened: the first thing to come is new.
        let entries = happened["entries"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let now: BTreeMap<u64, Value> = (entries.iter())
            .filter_map(|entry| Some((entry["n"].as_u64()?, entry.clone())))
            .collect();
        let began = self.entries.is_some();
        let was = self.entries.replace(now).unwrap_or_else(|| {
            // A list that counts lower is a lamp's that began anew: then all of it is new.
            let told = (self.told).filter(|told| Some(*told) <= happened["n"].as_u64());
            let all = self.told.is_none();
            let old = |n: u64| all || told.is_some_and(|told| n <= told);
            (entries.iter())
                .filter_map(|entry| Some((entry["n"].as_u64()?, entry.clone())))
                .filter(|(n, _)| old(*n))
                .collect()
        });
        if !began {
            // What was judged before is known: its line's entry may say it once more, minutes later.
            for verdict in was
                .values()
                .filter_map(read::<Happened>)
                .filter_map(|told| told.as_verdict())
            {
                self.is_judged(&verdict);
            }
        }
        let entries = self.entries.take().unwrap_or_default();
        let failed = |ask: &str| {
            (entries.values())
                .any(|entry| entry["ref"] == ask && entry["went"]["outcome"] == "failed")
        };
        for (n, entry) in &entries {
            let before = was.get(n);
            if before != Some(entry)
                && let Some(told) = read::<Happened>(entry).filter(|told| told.at_us > forgot_us)
            {
                let was = before.and_then(read::<Happened>);
                let mut new = Vec::new();
                self.news(was.as_ref(), &told, &mut new);
                // Words that the voice failed to go on with say how much of them was heard too. That they weren't cut, but failed, says an entry of its own.
                let is_none = |(_, told): &(u64, Told)| matches!(told, Told::Ended(end) if end.outcome == Went::Cut && failed(&end.ask));
                new.retain(|told| !is_none(told));
                out.append(&mut new);
            }
        }
        self.entries = Some(entries);
        self.stands(world, began, now_us, &mut out);
        out
    }

    /// `verdict` is its line's last judgment from now on. The one before it, if any was known.
    fn is_judged(&mut self, verdict: &CallVerdict) -> Option<Judged> {
        let known = (self.judged.iter()).position(|(line, _)| *line == verdict.line);
        let before = known.and_then(|at| self.judged.remove(at));
        if self.judged.len() == WorldHappened::ENTRIES_MOST {
            self.judged.pop_front();
        }
        self.judged
            .push_back((verdict.line.clone(), judged(verdict)));
        before.map(|(_, before)| before)
    }

    /// What is new in `told` beside `was`, the same entry as it stood before.
    fn news(&mut self, was: Option<&Happened>, told: &Happened, out: &mut Vec<(u64, Told)>) {
        let at_us = told.at_us;
        let mut say = |it: Told| out.push((at_us, it));
        let line = told.line();
        let before = was.and_then(Happened::line);
        if let Some(line) = line.filter(|now| before.as_ref().map(words) != Some(words(now))) {
            say(Told::Line(Box::new(line)));
        }
        if let Some(mut verdict) = told.as_verdict() {
            let before = self.is_judged(&verdict);
            // Its better words said something else than its first ones.
            verdict.again = before.map(|_| AgainHad::Had);
            if before != Some(judged(&verdict)) {
                say(Told::Judged(Box::new(verdict)));
            }
        }
        let became = |told: &Happened| told.heard.as_ref()?.became.clone();
        if became(told) != was.and_then(became)
            && let (Some(line), Some(became)) = (told.r#ref.clone(), became(told))
        {
            say(Told::Became(line, became));
        }
        if was.is_none()
            && let Some(said) = told.as_said()
        {
            let withheld = told.said.as_ref().and_then(|said| said.withheld);
            say(Told::Said(said, withheld));
        }
        // Cut or not, the words were told as they began, and their end says the rest.
        let end = |told: &Happened| told.as_outcome().or_else(|| told.as_end_of_words());
        let ended = end(told);
        if ended != was.and_then(end)
            && let Some(ended) = ended
        {
            say(Told::Ended(Box::new(ended)));
        }
    }

    /// What the world says of now and not in its list.
    fn stands(&mut self, world: &Value, began: bool, at_us: u64, out: &mut Vec<(u64, Told)>) {
        // That words were said to their end is told with them, and stands here alone.
        let last: Vec<LastAct> = read(&world["self"]["last"]).unwrap_or_default();
        let of_words = |act: &LastAct| {
            matches!(&*act.act, "talk" | RobotOutcome::SAY) || act.act.starts_with("say.")
        };
        for act in (last.iter()).filter(|act| began && act.outcome == Went::Did && of_words(act)) {
            if !self.last.contains(act) {
                out.push((at_us, Told::Ended(Box::new(said_whole(act, at_us)))));
            }
        }
        self.last = last;
        // A call that isn't settled yet: who waits for the lamp waits from then on. The settled word stands in the list.
        let early =
            read::<CallVerdict>(&world["signals"]["verdict"]).filter(|verdict| !verdict.settled);
        if let Some(early) = early
            && self.early.as_ref() != Some(&early)
        {
            if began {
                out.push((early.at_us, Told::Judged(Box::new(early.clone()))));
            }
            self.early = Some(early);
        }
        if let Some(sign_in) = read::<TaskSignIn>(&world["self"]["sign_in"])
            && self.sign_in.as_ref() != Some(&sign_in)
        {
            out.push((at_us, Told::SignIn(sign_in.clone())));
            self.sign_in = Some(sign_in);
        }
    }
}

/// The end of words that were said whole.
fn said_whole(act: &LastAct, at_us: u64) -> RobotOutcome {
    RobotOutcome {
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
        at_us,
        took_ms: 0,
        undone: Vec::new(),
        heard: act.heard,
    }
}

/// The work there is, as `tasks/progress` said it. None while `pai-tasks` says nothing.
pub fn works(world: &Value) -> Option<TasksProgress> {
    let from: TasksFrom = read(&world["self"]["tasks_from"])?;
    let works = TasksProgress {
        store_id: from.store_id,
        since_us: from.since_us,
        tasks: read(&world["self"]["tasks"])?,
    };
    works.check().is_ok().then_some(works)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn world(entries: &Value) -> Value {
        let n = entries
            .as_array()
            .unwrap()
            .last()
            .map(|last| last["n"].clone());
        json!({"happened": {"n": n.unwrap_or(json!(0)), "entries": entries}, "self": {"last": []}, "signals": {}})
    }

    fn line(n: u64, id: &str) -> Value {
        json!({"n": n, "kind": "heard", "at_us": 100 * n, "since_us": 10, "ref": id, "heard": {"words": "the red cup", "faced": false}})
    }

    /// One that has begun to listen: what stands there after is new to it.
    fn listening() -> FromTheWorld {
        let mut from = FromTheWorld::default();
        assert!(
            from.takes(&world(&json!([line(1, "l-0")])), 0, 0)
                .is_empty()
        );
        from
    }

    fn kinds(told: &[(u64, Told)]) -> Vec<&'static str> {
        (told.iter())
            .map(|(_, told)| match told {
                Told::Line(_) => "line",
                Told::Judged(_) => "judged",
                Told::Said(..) => "said",
                Told::Ended(_) => "ended",
                Told::Became(..) => "became",
                Told::SignIn(_) => "sign_in",
            })
            .collect()
    }

    /// A world that has no list yet is one in which nothing has happened: its first entry is new.
    #[test]
    fn the_first_thing_that_happens_is_told() {
        let mut from = FromTheWorld::default();
        assert!(from.takes(&json!({"people_in_view": 1}), 0, 0).is_empty());
        assert_eq!(
            kinds(&from.takes(&world(&json!([line(1, "l-1")])), 0, 0)),
            ["line"]
        );
    }

    /// A line is told once, also as whoever said it is known only later; its judgment, what became of it and its better words each once, behind it.
    #[test]
    fn a_line_and_what_is_known_of_it_are_each_told_once() {
        let mut from = listening();
        let mut entry = line(2, "l-1");
        assert_eq!(kinds(&from.takes(&world(&json!([entry])), 0, 0)), ["line"]);
        entry["heard"]["face"] = json!("f-1");
        assert!(from.takes(&world(&json!([entry])), 0, 0).is_empty());
        let judged = json!({"n": 3, "kind": "judged", "at_us": 320, "since_us": 320, "ref": "l-1", "judged": {"open": false},
            "to_the_lamp": true, "call": {"kind": "stop", "ended_us": 210}});
        let told = from.takes(&world(&json!([entry, judged])), 0, 0);
        let [(320, Told::Judged(verdict))] = told.as_slice() else {
            panic!("{told:?}")
        };
        assert_eq!(
            (verdict.kind, verdict.ended_us, verdict.settled),
            (Some(CallKind::Stop), Some(210), true)
        );
        entry["heard"]["became"] = json!({"answered": true, "by_model": true});
        assert_eq!(
            kinds(&from.takes(&world(&json!([entry, judged])), 0, 0)),
            ["became"]
        );
        // The judgment gives way in a full list, and the line says it itself: nothing new.
        entry["heard"]["called"] = judged["judged"].clone();
        for field in ["to_the_lamp", "call"] {
            entry[field] = judged[field].clone();
        }
        assert!(from.takes(&world(&json!([entry])), 0, 0).is_empty());
        entry["heard"]["words"] = json!("the bread cup");
        entry["heard"]["again"] = json!("better");
        assert_eq!(kinds(&from.takes(&world(&json!([entry])), 0, 0)), ["line"]);
    }

    /// What was judged before it began isn't judged anew as something else of that line changes: who said it, what became of it, or that its judgment gives way (Reviewer
    /// 5 on #13331).
    #[test]
    fn an_old_judgment_is_none_of_now_after_a_new_start() {
        let mut entry = line(1, "l-0");
        entry["heard"]["called"] = json!({"open": true, "why": "name"});
        entry["to_the_lamp"] = json!(true);
        let judged = json!({"n": 3, "kind": "judged", "at_us": 320, "since_us": 320, "ref": "l-1", "judged": {"open": false},
            "said_to": "person", "to_the_lamp": false});
        for told in [None, Some(3)] {
            let mut from = FromTheWorld::from(told);
            let (mut entry, mut other) = (entry.clone(), line(2, "l-1"));
            assert!(
                from.takes(&world(&json!([entry, other, judged])), 0, 0)
                    .is_empty()
            );
            entry["heard"]["face"] = json!("f-1");
            for field in ["said_to", "to_the_lamp"] {
                other[field] = judged[field].clone();
            }
            other["heard"]["called"] = judged["judged"].clone();
            let told = from.takes(&world(&json!([entry, other])), 0, 0);
            assert!(told.is_empty(), "{told:?}");
        }
    }

    /// By its better words the line was for somebody else after all: that is said as the word that puts the first one right.
    #[test]
    fn a_judgment_that_is_another_one_says_so() {
        let mut from = listening();
        let judged = |n: u64, open: bool| {
            json!({"n": n, "kind": "judged", "at_us": 100 * n, "since_us": 100 * n, "ref": "l-0", "to_the_lamp": open,
                "judged": {"open": open, "why": open.then_some("name")}})
        };
        let mut again = Vec::new();
        for entries in [
            json!([judged(2, true)]),
            json!([judged(2, true), judged(3, false)]),
        ] {
            for (_, told) in from.takes(&world(&entries), 0, 0) {
                let Told::Judged(verdict) = told else {
                    panic!()
                };
                again.push((verdict.called.open, verdict.again));
            }
        }
        assert_eq!(again, [(true, None), (false, Some(AgainHad::Had))]);
    }

    /// Before the world has heard of a forget its list still has what was forgotten: none of it is taken. What came after it is.
    #[test]
    fn nothing_from_before_a_forget_is_taken() {
        let mut from = listening();
        let list = json!([line(2, "l-1"), line(5, "l-2")]);
        let told = from.takes(&world(&list), 0, 300);
        assert_eq!((kinds(&told), told[0].0), (vec!["line"], 500));
        assert!(from.takes(&world(&list), 0, 300).is_empty());
    }

    /// The lamp's words come with why no record may have them. Said whole or cut, their end comes behind them.
    #[test]
    fn its_words_come_with_what_may_not_be_kept_and_their_end_behind_them() {
        let mut from = listening();
        let mut said = json!({"n": 2, "kind": "said", "at_us": 200, "since_us": 200, "ref": "a-1",
            "said": {"text": "1 2 3 4", "by": "lamp", "source": "reply", "withheld": "sign_in", "answers": "l-0"}});
        let told = from.takes(&world(&json!([said])), 0, 0);
        assert!(
            matches!(told.as_slice(), [(200, Told::Said(line, Some(Withheld::SignIn)))] if line.answers.as_deref() == Some("l-0"))
        );
        said["said"]["cut"] = json!(true);
        said["said"]["ended"] = json!({"by": "person", "heard": 2});
        let told = from.takes(&world(&json!([said])), 0, 0);
        assert!(
            matches!(told.as_slice(), [(_, Told::Ended(end))] if end.heard_when_cut() == Some(2) && end.ask == "a-1")
        );
        let mut whole = world(&json!([said]));
        whole["self"]["last"] =
            json!([{"ask": "a-2", "cause": null, "act": "talk", "outcome": "did"}]);
        for want in [vec!["ended"], vec![]] {
            assert_eq!(kinds(&from.takes(&whole, 0, 0)), want);
        }
    }

    /// Words the voice failed in the middle of are told as failed, as their own topic says it, and not as cut by somebody.
    #[test]
    fn words_that_failed_are_not_told_as_cut() {
        let mut from = listening();
        let said = json!({"n": 2, "kind": "said", "at_us": 200, "since_us": 200, "ref": "a-1",
            "said": {"text": "one two", "by": "lamp", "source": "exact", "cut": true, "ended": {"heard": 3}}});
        let went = json!({"n": 3, "kind": "outcome", "at_us": 210, "since_us": 200, "ref": "a-1",
            "went": {"who": "voice", "what": "say", "outcome": "failed", "heard": 3}});
        let told = from.takes(&world(&json!([said, went])), 0, 0);
        assert_eq!(kinds(&told), ["said", "ended"]);
        assert!(matches!(&told[1].1, Told::Ended(end) if end.outcome == Went::Failed));
    }

    /// A thinking that begins anew goes on behind what the one before it was told; one that knows of none before it takes nothing old for new. No world is no list.
    #[test]
    fn one_that_begins_anew_goes_on_where_the_last_one_was_told() {
        let list = world(&json!([line(2, "l-1"), line(3, "l-2"), line(7, "l-3")]));
        for (told, new) in [(None, 0), (Some(2), 2), (Some(7), 0), (Some(90), 3)] {
            let mut from = FromTheWorld::from(told);
            assert!(from.takes(&Value::Null, 0, 0).is_empty());
            assert_eq!(from.takes(&list, 0, 0).len(), new, "{told:?}");
            assert!(from.takes(&list, 0, 0).is_empty());
        }
    }

    /// A call that isn't settled yet is told as it comes, and work and a sign-in as they stand.
    #[test]
    fn what_stands_now_is_told_as_its_own_topic_said_it() {
        let mut from = listening();
        let mut now = world(&json!([line(1, "l-0")]));
        now["signals"]["verdict"] = json!({"line": "l-1", "called": {"open": true, "why": "name"}, "waited_ms": 3, "at_us": 40, "kind": "start"});
        now["self"]["sign_in"] = json!({"id": 1, "stands": "asking"});
        assert_eq!(kinds(&from.takes(&now, 9, 0)), ["judged", "sign_in"]);
        assert!(from.takes(&now, 9, 0).is_empty());
        assert_eq!(works(&now), None);
        now["self"]["tasks"] = json!([]);
        now["self"]["tasks_from"] = json!({"store_id": "a".repeat(32), "since_us": 4});
        assert_eq!(works(&now).unwrap().since_us, Some(4));
    }
}
