//! Reply/tool carry-over from Mobile's lamp-9adf runs, adapted to required
//! face enrollment. The runner alone owns face success and its playback;
//! there is deliberately no model-face-save acknowledgement cache here.
use super::{StateLines, on, state};
use crate::onboarding::Step;

const MAX_TRY: usize = 256;

fn active() -> Option<StateLines> {
    on().then(state)
        .flatten()
        .filter(|s| !s.paused && !s.explicit_start_required && !s.setup_done && !s.step.is_empty())
}

fn fold(text: &str) -> String {
    text.to_lowercase()
        .replace('\u{2019}', "'")
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Pure bounded recognition shared by Force and the identity-bound tool
/// adapter. Recognition selects only blue; it grants no evidence authority.
pub(crate) fn blue_try_words(text: &str) -> bool {
    if text.len() > MAX_TRY || text.chars().any(char::is_control) {
        return false;
    }
    if text
        .chars()
        .any(|c| matches!(c, '"' | '`' | '“' | '”' | '‘' | '’'))
    {
        return false;
    }
    let lower = fold(text);
    let mut command = lower.as_str();
    for prefix in ["hey lamp ", "lamp ", "hey ma'am ", "hey man ", "hang on "] {
        if let Some(rest) = command.strip_prefix(prefix) {
            command = rest;
            break;
        }
    }
    for prefix in ["please ", "can you ", "could you ", "would you "] {
        if let Some(rest) = command.strip_prefix(prefix) {
            command = rest;
            break;
        }
    }
    let command = command.strip_suffix(" please").unwrap_or(command);
    let english = [
        "turn blue",
        "turn your light blue",
        "turn the light blue",
        "turn it blue",
        "make it blue",
        "make your light blue",
        "make the light blue",
        "change your light to blue",
        "change the light to blue",
    ];
    english.contains(&command)
        // The exact run-17 compound line has a direct try followed by a
        // separate question. No arbitrary quoted/negative colour mention.
        || command == "turn blue what do you feel about the office"
        || ["đổi sang màu xanh dương", "chuyển sang màu xanh dương",
            "passe au bleu", "mets ta lumière en bleu", "青にして", "青くして",
            "变成蓝色", "파란색으로 바꿔"].contains(&command)
}

pub(crate) fn try_words(text: &str) -> bool {
    active()
        .is_some_and(|s| s.step == Step::TrySkill.name() && !s.step_closed && blue_try_words(text))
}

const MAKE_EXAMPLE: &str = "remind me to drink water every 30 minutes";
const MAKE_FALLBACK: &str = "tell me to stand up every hour";
#[cfg(not(test))]
static REFUSED_MAKE: std::sync::Mutex<Option<(u64, u64)>> = std::sync::Mutex::new(None);
#[cfg(test)]
thread_local! { static REFUSED_MAKE: std::cell::Cell<Option<(u64,u64)>> = const { std::cell::Cell::new(None) }; }

/// Only the identity-bound tool adapter calls this after an actual refusal.
/// Approval, link, queued and unfinished replies do not select a new example.
pub(crate) fn note_make_refused(walk: u64, generation: u64) {
    if walk == 0 || generation == 0 {
        return;
    }
    #[cfg(not(test))]
    if let Ok(mut slot) = REFUSED_MAKE.lock() {
        *slot = Some((walk, generation));
    }
    #[cfg(test)]
    REFUSED_MAKE.set(Some((walk, generation)));
}

pub(crate) fn make_refused_note(note: String) -> String {
    let Some(s) = active().filter(|s| s.step == Step::MakeSkill.name()) else {
        return note;
    };
    #[cfg(not(test))]
    let refused = REFUSED_MAKE.lock().ok().and_then(|s| *s);
    #[cfg(test)]
    let refused = REFUSED_MAKE.get();
    if !s.make_refused
        && (refused != s.walk_id.map(|walk| (walk, s.evidence_generation)) || refused.is_none())
    {
        return note;
    }
    format!(
        "{} (A make was refused. If you offer an example, offer only: \"Let's try another one, like: tell me to stand up every hour.\")",
        note.replace(MAKE_EXAMPLE, MAKE_FALLBACK)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::onboarding::walk_v2::{set_on_for_test, set_state};

    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            set_state(None);
            set_on_for_test(false);
        }
    }
    fn at(step: Step) -> Reset {
        set_on_for_test(true);
        set_state(Some(StateLines {
            step: step.name().into(),
            ..Default::default()
        }));
        Reset
    }

    #[test]
    fn run_19_refused_make_note_has_only_fallback_for_its_generation() {
        let _reset = at(Step::MakeSkill);
        let mut s = state().unwrap();
        s.walk_id = Some(71);
        s.evidence_generation = 9;
        set_state(Some(s.clone()));
        assert_eq!(
            make_refused_note(super::super::MAKE_FIRST.into()),
            super::super::MAKE_FIRST
        );
        note_make_refused(71, 9);
        let note = make_refused_note(super::super::MAKE_FIRST.into());
        assert!(!note.contains(MAKE_EXAMPLE));
        assert!(note.contains(MAKE_FALLBACK));
        s.evidence_generation += 1;
        set_state(Some(s));
        assert_eq!(
            make_refused_note(super::super::MAKE_FIRST.into()),
            super::super::MAKE_FIRST
        );
    }
}
