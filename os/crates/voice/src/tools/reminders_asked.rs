//! Plain questions about the person's reminders: `skill_named` reads them to
//! tell an ask from a skill's name.

/// The questions, as words in a row.
pub(crate) const ASKS: &[&[&str]] = &[
    &["what", "reminders", "do", "i", "have"],
    &["what", "reminders", "i", "have"],
    &["what", "reminders", "have", "i", "got"],
    &["do", "i", "have", "any", "reminders"],
    &["have", "i", "got", "any", "reminders"],
    &["are", "there", "any", "reminders"],
    &["what", "are", "my", "reminders"],
    &["what're", "my", "reminders"],
    &["list", "my", "reminders"],
    &["read", "my", "reminders"],
    &["tell", "me", "my", "reminders"],
];

#[cfg(test)]
mod tests {
    /// A question about the person's own reminders that the force does not
    /// read is the model's choice, from the descriptions alone: on
    /// lamp-52e6 in gate 1126 (#8181) such a line, the 2nd of a
    /// conversation, went to faq's `lamp_help` with `topic` `reminders`.
    /// So `list_reminders` says it is for their own reminders and timers
    /// at any point, not `lamp_help`, and faq's description says it is not
    /// for their own, which are `list_reminders`'. Each within its bound:
    /// a function's 1,024 bytes, and faq's whole line in `use_skill`.
    #[test]
    fn list_reminders_and_lamp_help_say_which_is_for_their_own_reminders() {
        let listing = pai_actions::schedule::LIST_DESCRIBED;
        for words in [
            "their own reminders or timers at any point",
            "not recall or lamp_help",
        ] {
            assert!(listing.contains(words), "{words}: {listing}");
        }
        assert!(listing.len() <= 1_024, "{}", listing.len());
        let faq = include_str!("../../../../../skills/faq/SKILL.md");
        let field = |key: &str| {
            faq.lines()
                .find_map(|line| line.strip_prefix(key))
                .unwrap_or_else(|| panic!("no {key}"))
        };
        for key in ["description: ", "when: "] {
            let said = field(key);
            assert!(
                said.contains("not for their own reminders or timers")
                    && said.contains("list_reminders"),
                "{key}{said}"
            );
        }
        assert!(field("when: ").len() <= 200);
    }

    /// Faq's description names how reminders work as its own ask, not only
    /// their own reminders as not its: on lamp-52e6 in kit-8206c (#8206's
    /// ROW, 22 Nov) "how do reminders work?" got `calls=none` in 2 of 4,
    /// round 1 `forced=none`, with faq's description naming reminders only
    /// in its "not for" clause.
    #[test]
    fn faq_says_how_reminders_work_is_its_own() {
        let faq = include_str!("../../../../../skills/faq/SKILL.md");
        let description = faq
            .lines()
            .find_map(|line| line.strip_prefix("description: "))
            .expect("no description");
        assert!(
            description.contains("\"how do reminders work?\""),
            "{description}"
        );
    }
}
