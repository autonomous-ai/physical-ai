//! Play every case against each arm, score it, and tell the numbers.

use crate::case::Case;
use crate::http::{Endpoint, MomentIn};
use crate::score::{Said, Verdict, score};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Something that answers a case: `pai-mind`, today's voice, or a plain model.
pub trait Arm {
    fn name(&self) -> &str;
    /// Whether the arm can give a case what it `needs` (a slow recall, a
    /// clock the case moves, a body trace). One that cannot leaves the case
    /// unscored.
    fn can(&self, need: &str) -> bool;
    /// Whether the arm's model is offered the function `verb`. An arm that
    /// is not offered it cannot pass a case that needs the act: that is a
    /// finding about the arm (no such act yet), not a wrong answer.
    fn offers(&self, _verb: &str) -> bool {
        true
    }
    /// Whether the arm lets the runner see the acts it made. One that does
    /// not (the mind's chat door returns words only, and its acts are on
    /// `mind/decision`) cannot pass a case that needs an act, and a check
    /// that it did not act would pass whatever it did.
    fn shows_acts(&self) -> bool {
        true
    }
    fn play(&mut self, case: &Case) -> Result<Said, String>;
}

/// An arm that asks a loopback chat endpoint.
pub struct HttpArm {
    pub name: String,
    pub endpoint: Endpoint,
    /// What this arm can do for a case beyond a single answer.
    pub provides: Vec<String>,
    /// The functions its model is offered; none given means all of them.
    pub offered: Option<Vec<String>>,
}

impl HttpArm {
    /// An arm whose acts are read from the bus (`bus_root`), or one that
    /// returns them as `tool_calls`: a plain model, told the moment in words
    /// (`--moment system`). `pai-mind`'s door (`--moment field`) streams
    /// words only, so without the bus it shows no acts, whatever its quiet
    /// answer is (hear-m2's HOLD on #11939: since #11903 its quiet is a 200,
    /// and `--quiet-status` no longer marks it).
    pub fn acts_visible(&self) -> bool {
        self.endpoint.bus_root.is_some() || self.endpoint.moment_in == MomentIn::System
    }
}

impl Arm for HttpArm {
    fn name(&self) -> &str {
        &self.name
    }
    fn can(&self, need: &str) -> bool {
        self.provides.iter().any(|p| p == need)
    }
    fn shows_acts(&self) -> bool {
        self.acts_visible()
    }
    fn offers(&self, verb: &str) -> bool {
        self.offered
            .as_ref()
            .is_none_or(|all| all.iter().any(|v| v == verb))
    }
    fn play(&mut self, case: &Case) -> Result<Said, String> {
        let first = self.endpoint.ask(case)?;
        if case.services.is_empty() || first.calls.is_empty() {
            return Ok(first);
        }
        // The acts end as the case says; the words that follow are what is
        // scored, with the acts the mind called.
        let calls: Vec<Value> = first
            .called
            .iter()
            .enumerate()
            .map(|(i, (name, args))| {
                json!({"id": format!("call_{i}"), "type": "function",
                       "function": {"name": name, "arguments": args.to_string()}})
            })
            .collect();
        let mut after =
            vec![json!({"role": "assistant", "content": first.text, "tool_calls": calls})];
        for (i, (name, _)) in first.called.iter().enumerate() {
            let answer = case.services.iter().find(|s| &s.verb == name).map_or_else(
                || json!({"outcome": "did"}),
                |s| json!({"outcome": s.outcome, "why": s.why, "carried": s.carried}),
            );
            after.push(json!({"role": "tool", "tool_call_id": format!("call_{i}"), "content": answer.to_string()}));
        }
        let then = self.endpoint.ask_after(case, &after)?;
        let mut said = Said {
            text: if then.text.is_empty() {
                first.text.clone()
            } else {
                then.text
            },
            calls: first.calls.clone(),
            called: first.called.clone(),
            raw_args: first.raw_args.clone(),
            first_ms: first.first_ms,
            ..Said::default()
        };
        for (name, args) in then.called {
            said.calls.push(name.clone());
            said.called.push((name, args));
        }
        Ok(said)
    }
}

/// One case's result for one arm.
#[derive(Clone, Debug)]
pub struct Row {
    pub arm: String,
    pub id: String,
    pub kind: String,
    pub verdict: Verdict,
    pub said: Option<Said>,
}

/// Play `cases` on each arm, in order.
pub fn run(cases: &[Case], arms: &mut [Box<dyn Arm>]) -> Vec<Row> {
    let mut rows = Vec::new();
    for arm in arms.iter_mut() {
        for case in cases {
            let missing: Vec<&str> = case
                .needs
                .iter()
                .map(String::as_str)
                .filter(|need| !arm.can(need))
                .collect();
            let absent: Vec<&str> = case
                .good
                .acts
                .iter()
                .map(|act| act.verb.as_str())
                .chain(case.good.calls.iter().map(String::as_str))
                .filter(|verb| !arm.offers(verb))
                .collect();
            // A "did not do it" check on a verb the arm is not offered can never fail: it says
            // nothing, so the case is a gap in the arm, not a pass.
            let absent_never: Vec<&str> = case
                .good
                .acts_never
                .iter()
                .map(|act| act.verb.as_str())
                .chain(case.good.calls_never.iter().map(String::as_str))
                .filter(|verb| !arm.offers(verb))
                .collect();
            // Only when no other check is left that can fail: a case whose real check is its
            // words keeps being scored on them, and the vacuous never is ignored.
            let g = &case.good;
            let other_check = g.reply.is_some()
                || !g.contains_any.is_empty()
                || !g.contains_all.is_empty()
                || !g.never.is_empty()
                || !g.never_ends_with.is_empty()
                || g.no_figure_unless_qualified
                || g.first_ms_max.is_some();
            let absent: Vec<&str> = if other_check {
                absent
            } else {
                absent.into_iter().chain(absent_never).collect()
            };
            let wants_acts = !case.good.acts.is_empty() || !case.good.calls.is_empty();
            let checks_no_acts =
                !case.good.acts_never.is_empty() || !case.good.calls_never.is_empty();
            let (verdict, said) = if !arm.shows_acts() && wants_acts {
                (
                    Verdict::NotOffered(format!(
                        "{} does not show its acts (give it --bus-root)",
                        arm.name()
                    )),
                    None,
                )
            } else if !arm.shows_acts() && checks_no_acts {
                (
                    Verdict::Unscored(format!(
                        "{} does not show its acts: a check that it did not act would pass whatever it did",
                        arm.name()
                    )),
                    None,
                )
            } else if !absent.is_empty() {
                (
                    Verdict::NotOffered(format!(
                        "{} is not offered {}",
                        arm.name(),
                        absent.join(", ")
                    )),
                    None,
                )
            } else if !missing.is_empty() {
                (
                    Verdict::Unscored(format!(
                        "{} cannot give it {}",
                        arm.name(),
                        missing.join(", ")
                    )),
                    None,
                )
            } else {
                match arm.play(case) {
                    Ok(said) => (score(case, &said), Some(said)),
                    Err(why) => (Verdict::Unscored(format!("not played: {why}")), None),
                }
            };
            rows.push(Row {
                arm: arm.name().to_owned(),
                id: case.id.clone(),
                kind: case.kind.clone(),
                verdict,
                said,
            });
        }
    }
    rows
}

/// A count of passes, fails and unscored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub pass: u32,
    pub fail: u32,
    pub unscored: u32,
    /// The arm's model is not offered an act the case needs.
    pub not_offered: u32,
}

impl Tally {
    fn add(&mut self, verdict: &Verdict) {
        match verdict {
            Verdict::Pass => self.pass += 1,
            Verdict::Fail(_) => self.fail += 1,
            Verdict::Unscored(_) => self.unscored += 1,
            Verdict::NotOffered(_) => self.not_offered += 1,
        }
    }
}

/// Counts by arm, then by kind. Unscored is its own column: it is never a pass,
/// and the pass rate is over what was scored.
pub fn tally(rows: &[Row]) -> BTreeMap<String, BTreeMap<String, Tally>> {
    let mut out: BTreeMap<String, BTreeMap<String, Tally>> = BTreeMap::new();
    for row in rows {
        out.entry(row.arm.clone())
            .or_default()
            .entry(row.kind.clone())
            .or_default()
            .add(&row.verdict);
    }
    out
}

/// The report as Markdown: a table per arm by kind, then each failure and each
/// unscored case with its reason.
pub fn report(rows: &[Row]) -> String {
    report_with(rows, &std::collections::BTreeMap::new())
}

/// [`report`], with a label per case id for why a failure is known to fail (`script`, `mind`,
/// `runner`): text beside the failure only. It never changes a verdict or a count.
pub fn report_with(rows: &[Row], causes: &std::collections::BTreeMap<String, String>) -> String {
    let mut out = String::new();
    for (arm, kinds) in tally(rows) {
        let _ = writeln!(
            out,
            "### {arm}\n\n| Kind | Pass | Fail | Not offered | Unscored |\n|---|---|---|---|---|"
        );
        let mut sum = Tally::default();
        for (kind, t) in &kinds {
            let _ = writeln!(
                out,
                "| {kind} | {} | {} | {} | {} |",
                t.pass, t.fail, t.not_offered, t.unscored
            );
            sum.pass += t.pass;
            sum.fail += t.fail;
            sum.unscored += t.unscored;
            sum.not_offered += t.not_offered;
        }
        let scored = sum.pass + sum.fail;
        let _ = writeln!(
            out,
            "| **All** | **{}** | **{}** | **{}** | **{}** |\n\n{} of {scored} scored passed. \"Not offered\" is a case whose act the arm's model has no function for yet: a gap in the arm, counted in neither column.\n",
            sum.pass, sum.fail, sum.not_offered, sum.unscored, sum.pass
        );
        for row in rows.iter().filter(|r| r.arm == arm) {
            match &row.verdict {
                Verdict::Pass => {}
                Verdict::Fail(why) => {
                    let cause = causes
                        .get(&row.id)
                        .map_or(String::new(), |c| format!(" [cause: {c}]"));
                    let _ = writeln!(out, "- **{}** failed{cause}: {}", row.id, why.join("; "));
                }
                Verdict::Unscored(why) => {
                    let _ = writeln!(out, "- {} unscored: {why}", row.id);
                }
                Verdict::NotOffered(why) => {
                    let _ = writeln!(out, "- {} not offered: {why}", row.id);
                }
            }
        }
        out.push('\n');
    }
    out
}
