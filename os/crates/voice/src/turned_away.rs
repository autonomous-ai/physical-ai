//! The place of the turned-away flag in a provider worker's flags. The rule it
//! turned on, which held a line that turned to another person (#3882), is
//! gone: `pai-mind`'s `call/verdict` says whom a line is for.

/// The provider worker's flag for it, right after `--going-on-same-one`.
pub const FLAG: &str = "--turned-away";

/// Why the rule holds such a line, as its journal says it after "held
/// back: ".
pub const HELD: &str = "a busy room: a conversation with the lamp is going on, but the line turns to someone else: a role called, an object asked for, or an errand";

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
    fn the_flag_is_taken_first() {
        let flags = [FLAG.to_owned(), "x".to_owned()];
        assert_eq!(take(&flags), (true, &flags[1..]));
        let flags = ["x".to_owned(), FLAG.to_owned()];
        assert_eq!(take(&flags), (false, &flags[..]));
    }
}
