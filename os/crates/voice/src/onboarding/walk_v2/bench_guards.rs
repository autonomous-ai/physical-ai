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
    fn reply_guard_host_first_and_repeated_latency() {
        let _reset = at(Step::TrySkill);
        let mut samples = Vec::with_capacity(1000);
        for _ in 0..1000 {
            let began = std::time::Instant::now();
            let _ = std::hint::black_box(after_its_step(
                "Step 6 of 7: try a skill — say 'Hey Lamp, turn blue.'",
            ));
            std::hint::black_box(try_words("Hang on. Turn blue."));
            samples.push(began.elapsed());
        }
        let first = samples[0];
        samples.sort_unstable();
        eprintln!(
            "carryover host guard boundary: first={first:?}, repeated p95={:?}, n=1000; no network/disk; not acoustic latency",
            samples[950]
        );
        assert!(samples[950] < std::time::Duration::from_millis(1));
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

    #[test]
    fn run_17_exact_misheard_blue_tries_force_only_bounded_light_call() {
        use crate::second_provider::net::Message;
        let _reset = at(Step::TrySkill);
        for line in [
            "Hang on. Turn blue.",
            "Hey, ma'am. Turn blue.",
            "Hang on. Turn blue. What do you feel about the office?",
            "make it blue",
            "Hey Lamp, đổi sang màu xanh dương.",
            "Hey Lamp, passe au bleu.",
            "Hey Lamp，变成蓝色。",
        ] {
            assert!(try_words(line), "{line}");
            let force = try_force()(&[Message::user(line)]).unwrap();
            assert_eq!(force.name, "light_colour");
            assert_eq!(force.only, Some(("colour", "blue")));
            assert_eq!(force.fields, Some(&["colour"][..]));
        }
        for line in [
            "Hang on.",
            "Turn on bluetooth.",
            "Hey Lamp, đừng đổi sang màu xanh dương.",
            "Hey Lamp, pourquoi le ciel est bleu?",
            "Hey Lamp, ne passe pas au bleu.",
            "Hey Lamp, 青にしないで。",
            "Hey Lamp, 蓝色是什么？",
            "Hey Lamp, 不要变成蓝色。",
            "Hey Lamp, 파란색으로 바꾸지 마.",
            "They said 'turn blue'.",
            "Say turn blue.",
            "What does turn blue mean?",
            "Don't turn blue.",
            "Stop. Turn blue.",
            "What do you know about the office?",
        ] {
            assert!(try_force()(&[Message::user(line)]).is_none(), "{line}");
        }
        assert!(!blue_try_words(&"blue ".repeat(100)));
        let mut s = state().unwrap();
        s.step_closed = true;
        set_state(Some(s));
        assert!(!try_words("Hang on. Turn blue."));
        set_state(Some(StateLines {
            step: Step::TrySkill.name().into(),
            paused: true,
            ..Default::default()
        }));
        assert!(!try_words("Hang on. Turn blue."));
        set_on_for_test(false);
        assert!(!try_words("Hang on. Turn blue."));
    }

    #[test]
    fn runs_10_11_12_closed_asks_numbers_and_premature_done_are_not_said() {
        let _reset = at(Step::TrySkill);
        let mut s = state().unwrap();
        s.closed_steps = vec![Step::WhoYouAre.name().into()];
        set_state(Some(s));
        for line in [
            "Got it — all set.",
            "You're done!",
            "Setup is complete.",
            "We're all done here.",
            "That's everything.",
            "Step 3 of 7: John.",
            "Should I remember your face, so I know it's you?",
            "Step 6 of 7: try a skill — say 'Hey Lamp, turn blue.'",
        ] {
            assert_eq!(after_its_step(line), Some(None), "{line}");
        }
        assert_eq!(after_its_step("Blue, as asked."), None);
        let mut s = state().unwrap();
        s.step_closed = true;
        set_state(Some(s));
        assert_eq!(after_its_step("Let's try a skill."), Some(None));
        let mut s = state().unwrap();
        s.setup_done = true;
        set_state(Some(s));
        assert_eq!(after_its_step("All set."), None);
        set_on_for_test(false);
        assert_eq!(after_its_step("Step 3 of 7: John."), None);
    }

    #[test]
    fn runs_21_22_next_ask_has_no_stale_face_ack_and_own_quotes_pass() {
        let _reset = at(Step::WhoYouAre);
        set_state(Some(StateLines {
            step: Step::Touch.name().into(),
            ..Default::default()
        }));
        assert_eq!(after_its_step("You have no reminders."), None);
        for (note, text) in [
            (
                super::super::NEAR_FIRST,
                "Whenever you want me, start with 'Hey Lamp'.",
            ),
            (super::super::TRY_FIRST, "Want to see something fun?"),
            (
                super::super::FACE_ASK,
                "I'll learn your face so I know you and keep your memories yours.",
            ),
        ] {
            assert!(walk_quote_holds(note, text), "{text}");
        }
        assert!(!walk_quote_holds(
            super::super::TRY_FIRST,
            "Got it, all set for today."
        ));
        assert!(!walk_quote_holds(
            "Hey Lamp, what time is it?",
            "Step 5 of 7: say Hey Lamp."
        ));
    }

    #[test]
    fn runs_10_18_model_face_announcements_never_replace_receipt() {
        let _reset = at(Step::WhoYouAre);
        for line in [
            "Let me remember your face.",
            "Good to meet you, John. I'll remember your face.",
            "Step 3 of 7: good to meet you, Tom — I'll remember you by face now.",
            "Oh, sure — let me take a look at you, Tom.",
            "Got it, I'll know you now.",
        ] {
            assert!(face_announced(line), "{line}");
        }
        assert!(!face_announced("Good to meet you, John."));
    }
}
