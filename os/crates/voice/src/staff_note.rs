//! Telling the model a request names one of the staff, while the request is
//! still being heard (`docs/tasks.md`, "Named in the words"). Always on: it
//! was `PAI_STAFF_NOTE`, on in the product.
//!
//! On lamp-4ace on 2026-10-16 "Hey Lamp, ask Codex to write a haiku about
//! coffee." was heard right at 22:51:02, and the lamp said a haiku of its
//! own with no `start_agent_task` call; at about 21:05 "ask Claude Code to
//! write a short poem about the sea" got a poem of its own. The session's
//! note named both of the staff; the model did the work itself all the
//! same. This is a sign given in time, from the words the service heard:
//! when the words of the request whose input is open name one of the staff
//! ([`crate::agent_tasks::named_in_words`]), a short written note goes to
//! the service inside that request, beside its sound, as the note for the
//! lamp's name does ([`crate::called`]).
//!
//! **Before the answer:** a request's note is sent inside its activity,
//! after its audio and just before its end (`Session::try_note`; the
//! newest note for a request is the one sent), and the model answers only
//! after the end. So a note given while the request's input is still open
//! always reaches the model first. Words the service writes only after the
//! input was closed come too late: nothing is sent then. The journal says
//! which each was, "in time" or "after its input was closed", for counting
//! how often each is on a lamp (the first builder on #1173).
//!
//! All the request's words so far are matched each time a piece comes, so
//! a name said later in it ("ask Claude Code and Codex …") changes the
//! note before it is sent. It says only which of the staff were named,
//! never what was said.

/// The provider worker's flag for it, after `--policy-holds-actions`.
pub const FLAG: &str = "--staff-note";

/// What the model is given beside what it hears, for the staff named
/// (`who`, as the person calls them, in the order named; never empty).
pub fn note(who: &[&str]) -> String {
    match who {
        [one] => format!(
            "(For you to know, not to answer: the person named {one}, one of the staff. If this \
             is work for {one}, hand it over with start_agent_task; never do it yourself.)"
        ),
        [all @ .., last] => format!(
            "(For you to know, not to answer: the person named {} and {last}, of the staff. If \
             this is work for them, hand it over with start_agent_task; never do it yourself.)",
            all.join(", ")
        ),
        [] => String::new(),
    }
}

/// The provider worker's arguments for the note: always its [`FLAG`]. The
/// name stays for the coordinator's and the probe's callers.
pub fn arguments_from_environment() -> Vec<String> {
    vec![FLAG.to_owned()]
}

/// Take a leading [`FLAG`] off a worker's flags.
pub fn take(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == FLAG => (true, rest),
        _ => (false, flags),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_note_is_always_flagged() {
        assert_eq!(arguments_from_environment(), vec![FLAG.to_owned()]);
        let flags = [FLAG.to_owned(), "--camera".to_owned()];
        assert_eq!(take(&flags), (true, &flags[1..]));
        assert_eq!(take(&flags[1..]), (false, &flags[1..]));
    }

    /// The note opens as the lamp's other notes do, which the character
    /// file tells the model nobody said, and names the function.
    #[test]
    fn the_note_names_who_and_the_function() {
        let told = note(&["Codex"]);
        assert!(told.starts_with("(For you to know, not to answer"));
        assert!(told.contains("named Codex,") && told.contains("start_agent_task"));
        assert!(told.ends_with(".)"));
        let both = note(&["Claude Code", "Codex"]);
        assert!(
            both.contains("named Claude Code and Codex, of the staff"),
            "{both}"
        );
        assert!(
            note(&["Claude Code", "Codex", "OpenCode"])
                .contains("named Claude Code, Codex and OpenCode,")
        );
    }
}
