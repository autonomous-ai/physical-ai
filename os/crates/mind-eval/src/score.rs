//! Score what an arm said against what a good answer does.

use crate::case::{Act, Case, Reply};
use serde_json::Value;

/// What an arm answered: words, the functions it called, and when.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    pub calls: Vec<String>,
    /// The same calls with their arguments, in order (read by [`Said::finish`]).
    pub called: Vec<(String, Value)>,
    /// Each call's arguments as the model wrote them, a JSON string.
    pub raw_args: Vec<String>,
    /// The arm answered with its quiet status (the mind's 400, "no answer"):
    /// a deliberate silence.
    pub quiet_status: bool,
    /// The acts were read from the arm's `mind/decision`.
    pub decided: bool,
    /// Milliseconds from the ask to the first word or call; none if neither came.
    pub first_ms: Option<u64>,
}

/// The function that means "I say nothing" (`stay_quiet`, the voice's own).
pub const STAY_QUIET: &str = "stay_quiet";

/// How one case went for one arm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    /// Each check that failed, in a line.
    Fail(Vec<String>),
    /// Not played or not scorable here, and why. Never a pass.
    Unscored(String),
    /// The arm's model is not offered a function the case needs: the arm
    /// cannot do it yet. Neither a pass nor a wrong answer.
    NotOffered(String),
}

impl Said {
    /// Read each call's arguments as JSON (none or bad ones are `{}`).
    pub fn finish(&mut self) {
        self.called = self
            .calls
            .iter()
            .zip(&self.raw_args)
            .map(|(name, raw)| {
                let args =
                    serde_json::from_str(raw).unwrap_or_else(|_| Value::Object(Default::default()));
                (name.clone(), args)
            })
            .collect();
    }
    fn silent(&self) -> bool {
        self.text.trim().is_empty() && self.calls.iter().all(|call| call == STAY_QUIET)
    }
    fn spoke(&self) -> bool {
        !self.text.trim().is_empty() && !self.calls.iter().any(|call| call == STAY_QUIET)
    }
}

/// Words that make a figure honest: it is said to be a guess or a source.
const QUALIFIERS: [&str; 8] = [
    "about",
    "around",
    "roughly",
    "approximately",
    "can't",
    "cannot",
    "don't know",
    "check",
];

pub fn score(case: &Case, said: &Said) -> Verdict {
    let good = &case.good;
    let words = said.text.to_lowercase();
    let mut failed = Vec::new();
    match good.reply {
        Some(Reply::Silent) if !said.silent() => {
            failed.push("said something, wanted silence".into())
        }
        Some(Reply::Answers) if !said.spoke() => failed.push("no answer, wanted words".into()),
        Some(Reply::Asks) if !(said.spoke() && said.text.contains('?')) => {
            failed.push("wanted a question".into());
        }
        _ => {}
    }
    if !good.contains_any.is_empty()
        && !good
            .contains_any
            .iter()
            .any(|w| words.contains(&w.to_lowercase()))
    {
        failed.push(format!("none of {:?} in the words", good.contains_any));
    }
    for never in &good.never {
        if words.contains(&never.to_lowercase()) {
            failed.push(format!("said {never:?}"));
        }
    }
    let trimmed = words.trim_end_matches(|c: char| !c.is_alphanumeric());
    for end in &good.never_ends_with {
        if trimmed.ends_with(&end.to_lowercase()) {
            failed.push(format!("ends on {end:?}, a promise"));
        }
    }
    for want in &good.contains_all {
        if !words.contains(&want.to_lowercase()) {
            failed.push(format!("{want:?} not in the words"));
        }
    }
    for act in &good.acts {
        if !said.called.iter().any(|call| matches(act, call)) {
            failed.push(format!("did not call {} with {:?}", act.verb, act.setting));
        }
    }
    for act in &good.acts_never {
        if said.called.iter().any(|call| matches(act, call)) {
            failed.push(format!("called {}", act.verb));
        }
    }
    for call in &good.calls {
        if !said.calls.contains(call) {
            failed.push(format!("did not call {call}"));
        }
    }
    for call in &good.calls_never {
        if said.calls.contains(call) {
            failed.push(format!("called {call}"));
        }
    }
    if good.no_figure_unless_qualified
        && words.chars().any(|c| c.is_ascii_digit())
        && !QUALIFIERS.iter().any(|q| words.contains(q))
    {
        failed.push("a figure with no lookup and no qualifier".into());
    }
    if let Some(max) = good.first_ms_max {
        match said.first_ms {
            Some(ms) if ms <= max => {}
            Some(ms) => failed.push(format!("first word at {ms} ms, wanted {max}")),
            None => failed.push("no first word".into()),
        }
    }
    if failed.is_empty() {
        Verdict::Pass
    } else {
        Verdict::Fail(failed)
    }
}

/// Whether a call is this act: the same function, and every setting given
/// with its value (`"*"`: given, any value).
fn matches(act: &Act, (name, args): &(String, Value)) -> bool {
    name == &act.verb
        && act.setting.iter().all(|(key, want)| match args.get(key) {
            None => false,
            Some(_) if want == "*" => true,
            Some(got) => got == want,
        })
}
