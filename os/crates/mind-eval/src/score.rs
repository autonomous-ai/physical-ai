//! Score what an arm said against what a good answer does.

use crate::case::{Case, Reply};

/// What an arm answered: words, the functions it called, and when.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    pub calls: Vec<String>,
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
}

impl Said {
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
