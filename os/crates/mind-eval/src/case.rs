//! A case: a line, the moment, the thread, and what a good answer does.
//!
//! Cases are TOML, one file per kind of the checklist's "The mind's tests"
//! (`os/evals/mind/*.toml`), so each builder writes the kinds they hold without
//! touching another's file:
//!
//! ```toml
//! [[case]]
//! id = "2a"                       # the checklist row, and a letter when one row has several cases
//! kind = "Is it for me"
//! rule = "A · SIMPLE_CALL renewal"
//! say = "and Germany?"
//! thread = [{ role = "user", text = "Hey Lamp, what is the capital of France?" },
//!           { role = "assistant", text = "Paris." }]
//! [case.moment]
//! since_answer_s = 8
//! [case.good]
//! reply = "answers"
//! contains_any = ["Berlin"]
//! ```

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

/// One file of cases.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseFile {
    #[serde(rename = "case")]
    pub cases: Vec<Case>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// The checklist row's number, then a letter when a row has several cases.
    pub id: String,
    /// The kind's name, as the checklist's "The mind's tests" heads it.
    pub kind: String,
    /// The audit rule's name, from the checklist's row.
    pub rule: String,
    /// The line, as the lamp heard it. Empty for a sound with no words.
    pub say: String,
    /// The talk so far, oldest first.
    #[serde(default)]
    pub thread: Vec<Turn>,
    /// The world view's part that matters to this case.
    #[serde(default)]
    pub moment: Moment,
    /// What a good answer does.
    pub good: Good,
    /// What each act answers when the mind calls it (an act's outcome, and
    /// what it carried back): the runner plays the act's end, then reads the
    /// words that follow it. A case with no services is one reply.
    #[serde(default)]
    pub services: Vec<Service>,
    /// What an arm must be able to do for this case to be played at all; an
    /// arm that cannot leaves it unscored, never passed.
    #[serde(default)]
    pub needs: Vec<String>,
}

/// What one act answers: `robot/outcome`'s `outcome`, its `why`, and what it
/// carried (an end time, a duration).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    /// The function the mind calls (`set_timer`, `forget`, ...).
    pub verb: String,
    /// `did`, `failed`, `dropped` or `cut`.
    pub outcome: String,
    pub why: Option<String>,
    /// What the act carried back.
    #[serde(default)]
    pub carried: BTreeMap<String, serde_json::Value>,
}

/// An act the answer calls or must not call: the function, and the settings
/// it must carry (a value `"*"` means the setting is given with any value).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Act {
    pub verb: String,
    #[serde(default)]
    pub setting: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    pub role: Role,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::User => "user",
            Role::Assistant => "assistant",
        }
    }
}

/// The moment, in the world view's words (`brain-v3-contract.md`, `world/state`
/// and `hearing/line`). The fields below are the ones the first cases need; any
/// other goes in `extra`, so a builder's case never waits on this file.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Moment {
    /// `hearing/line`'s `who`: the speaker's slot, none when unknown.
    pub who: Option<String>,
    /// `call/verdict`'s `called.why`: `name`, `window`, `touch`, `computer`, or
    /// none when the line carried no call.
    pub called: Option<String>,
    /// `world/state`'s `open`.
    pub open: Option<String>,
    /// People the lamp sees.
    pub people: Option<u8>,
    /// Seconds since the lamp's last answer.
    pub since_answer_s: Option<u32>,
    /// Seconds since a tap on its head.
    pub since_tap_s: Option<u32>,
    /// Seconds since the lamp asked a question.
    pub since_question_s: Option<u32>,
    /// Seconds since the lamp was called.
    pub since_call_s: Option<u32>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// What a good answer does. Every field left out is not checked.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Good {
    /// `answers`: words come. `silent`: no words and no call but
    /// `stay_quiet`. `asks`: words that ask a question.
    pub reply: Option<Reply>,
    /// Some one of these is in the words (any case).
    #[serde(default)]
    pub contains_any: Vec<String>,
    /// Every one of these is in the words (any case).
    #[serde(default)]
    pub contains_all: Vec<String>,
    /// None of these is in the words (any case).
    #[serde(default)]
    pub never: Vec<String>,
    /// The answer calls each of these acts, with these settings.
    #[serde(default)]
    pub acts: Vec<Act>,
    /// And calls none of these (a verb alone is any call of it).
    #[serde(default)]
    pub acts_never: Vec<Act>,
    /// The words do not end in one of these (a promise left unkept).
    #[serde(default)]
    pub never_ends_with: Vec<String>,
    /// The functions the answer calls include these.
    #[serde(default)]
    pub calls: Vec<String>,
    /// And include none of these.
    #[serde(default)]
    pub calls_never: Vec<String>,
    /// No figure (a digit) in the words unless they are qualified.
    #[serde(default)]
    pub no_figure_unless_qualified: bool,
    /// The first word comes within this many milliseconds.
    pub first_ms_max: Option<u64>,
    /// The one line of why, for the report, when the case checks something
    /// this runner cannot (a reflex, a clock): set with `needs`.
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Reply {
    Answers,
    Silent,
    Asks,
}

/// Where the cases are, from the repository root or from `os/`: the one place
/// the runner reads.
pub const CASES_DIR: [&str; 2] = ["os/evals/mind", "evals/mind"];

/// The cases of every `*.toml` in the cases' folder, in file then reading order.
pub fn load_default() -> Result<Vec<Case>, String> {
    let dir = CASES_DIR
        .iter()
        .map(std::path::Path::new)
        .find(|dir| dir.is_dir())
        .ok_or("os/evals/mind not found: run from the repository root or os/")?;
    load(dir)
}

/// The cases of every `*.toml` in `dir`, in file then reading order.
pub fn load(dir: &Path) -> Result<Vec<Case>, String> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    files.sort();
    let mut cases = Vec::new();
    for path in files {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file: CaseFile =
            toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        cases.extend(file.cases);
    }
    check(&cases)?;
    Ok(cases)
}

/// Ids are unique, and a case that checks nothing is refused (it would pass
/// whatever the arm said).
pub fn check(cases: &[Case]) -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for case in cases {
        if !seen.insert(case.id.as_str()) {
            return Err(format!("case {}: the id is used twice", case.id));
        }
        for service in &case.services {
            if !["did", "failed", "dropped", "cut"].contains(&service.outcome.as_str()) {
                return Err(format!(
                    "case {}: service {}: outcome {:?} is not did, failed, dropped or cut",
                    case.id, service.verb, service.outcome
                ));
            }
        }
        let good = &case.good;
        let checks = good.reply.is_some()
            || !good.contains_all.is_empty()
            || !good.acts.is_empty()
            || !good.acts_never.is_empty()
            || !good.contains_any.is_empty()
            || !good.never.is_empty()
            || !good.never_ends_with.is_empty()
            || !good.calls.is_empty()
            || !good.calls_never.is_empty()
            || good.no_figure_unless_qualified
            || good.first_ms_max.is_some();
        if !checks {
            return Err(format!("case {}: nothing a good answer does", case.id));
        }
    }
    Ok(())
}
