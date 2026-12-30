//! Where in lamp-update's source a refusal's text was written: the line of
//! the string literal it was made from (`build.rs`), said as
//! `crates/update/src/<file>.rs:<line>` for `at=` and `before_at=` in
//! `update/status` beside the old product. With the report's build, that is
//! one line of one commit. Only a file and a line, never the text.

include!(concat!(env!("OUT_DIR"), "/literals.rs"));

/// A literal found in a text: its file and line, how many of its own bytes
/// it matched, and the holes it left, as spans of the text.
struct Found {
    file: &'static str,
    line: u32,
    fixed: usize,
    opens: bool,
    span: (usize, usize),
    holes: Vec<(usize, usize)>,
}

/// Where `literal` (fixed parts, opens with a hole, closes with one) is in
/// `text`, if all of it is: its parts in order. A text may be wrapped in
/// others' words, or carry more after it (a path, a system error), so
/// neither end is held.
fn find(text: &str, parts: &[&str], opens: bool, closes: bool) -> Option<Found> {
    let mut places = Vec::with_capacity(parts.len());
    let mut at = 0;
    for part in parts {
        let found = at + text.get(at..)?.find(part)?;
        places.push((found, found + part.len()));
        at = found + part.len();
    }
    let mut holes: Vec<(usize, usize)> =
        places.windows(2).map(|two| (two[0].1, two[1].0)).collect();
    if opens {
        holes.push((0, places.first()?.0));
    }
    if closes {
        holes.push((at, text.len()));
    }
    Some(Found {
        file: "",
        line: 0,
        fixed: parts.iter().map(|part| part.len()).sum(),
        opens,
        span: (places.first()?.0, at),
        holes,
    })
}

/// The line(s) of lamp-update's source that wrote `text`: of the literals
/// whose fixed parts are all in it, the innermost (one that begins another's
/// hole wins over that one, as a cause over the words around it; one only
/// further inside, as a part of words lamp-update did not write, does not),
/// then the longest. Every line alike is said, `+` between, so the one that wrote
/// it is always among them. None when no literal of words (a fixed part
/// with a space inside it) matches.
pub(crate) fn of(text: &str) -> Option<String> {
    let found: Vec<Found> = LITERALS
        .iter()
        .filter_map(|(file, line, parts, opens, closes)| {
            find(text, parts, *opens, *closes).map(|found| Found {
                file,
                line: *line,
                ..found
            })
        })
        .collect();
    let inner: Vec<&Found> = found
        .iter()
        .filter(|outer| {
            !found.iter().any(|other| {
                outer.holes.iter().any(|hole| {
                    hole.0 <= other.span.0
                        && other.span.1 <= hole.1
                        && (other.span.0 == hole.0 || other.opens)
                }) && other.span != outer.span
            })
        })
        .collect();
    let most = inner.iter().map(|found| found.fixed).max()?;
    let mut lines: Vec<String> = inner
        .iter()
        .filter(|found| found.fixed == most)
        .map(|found| format!("{}:{}", found.file, found.line))
        .collect();
    lines.dedup();
    Some(lines.join("+"))
}

/// The line of `crates/update/src/<file>` holding `needle`, as [`of`]
/// says it.
#[cfg(test)]
pub(crate) fn line_of(file: &str, needle: &str) -> String {
    let source =
        std::fs::read_to_string(format!("{}/src/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let line = source
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("{needle} in {file}"));
    format!("crates/update/src/{file}:{}", line + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_the_line_that_wrote_it_and_nothing_of_its_text() {
        // A plain literal.
        assert_eq!(
            of("product recovery must finish before migration").as_deref(),
            Some(
                line_of(
                    "round.rs",
                    "\"product recovery must finish before migration\""
                )
                .as_str()
            )
        );
        // The migration's put-back: its cause, inside the words around it,
        // is the line said.
        let cause = "installed unit changed";
        let wrapped = format!("migration failed ({cause}), old product restored");
        let at = of(&wrapped).unwrap();
        assert_eq!(of(cause).unwrap(), at);
        assert_eq!(
            at,
            line_of("migration/host/mod.rs", "\"installed unit changed\"")
        );
        // systemd's own words, wrapped: the line that wrote the refusal is
        // said, never one that only reads such words (`contains`,
        // `strip_suffix`).
        let wrapper = line_of(
            "migration/job/switch.rs",
            "\"migration failed ({why}), old product restored\"",
        );
        for systemd in [
            "Unit lamp-voice.service not loaded.",
            "Unit lamp-voice.service is masked.",
        ] {
            let wrapped = format!("migration failed ({systemd}), old product restored");
            assert_eq!(of(&wrapped).as_deref(), Some(wrapper.as_str()), "{systemd}");
        }
        // A path in the text is no part of what is said.
        let text = "/etc/lampOS/s3cret.toml: Permission denied (os error 13)";
        assert!(of(text).is_none_or(|at| !at.contains("s3cret")));
        // Said as a file and a line, of plain bytes.
        for line in at.split('+') {
            let (file, number) = line.rsplit_once(':').unwrap();
            assert!(file.ends_with(".rs"));
            number.parse::<u32>().unwrap();
        }
        // No literal of lamp-update's: nothing.
        assert_eq!(of("Alice's HomeWiFi-5G password s3cret"), None);
        assert_eq!(of(""), None);
    }

    #[test]
    fn each_hatv2_hold_is_its_own_line() {
        // hatv2_hold's four reasons, each its own line: the one that says it.
        let job = |text: &str, needle: &str| {
            assert_eq!(
                of(text).as_deref(),
                Some(line_of("migration/job.rs", needle).as_str()),
                "{text}"
            );
        };
        job(
            "HAT v2 reset kit present; rename held for its handoff",
            "const HATV2_HELD",
        );
        job(
            "HAT v2 board whose pins read v1's slide; rename held",
            "const HATV2_SLIDE_HELD",
        );
        job(
            "early HAT v2 lamp with neither the ReSpeaker Lite nor the Basic DAC; rename held",
            "\"early HAT v2 lamp with neither",
        );
        job("HAT v2 board; rename held", "const HATV2_BOARD_HELD");
    }

    #[test]
    fn the_guard_held_refusal_is_its_own_line() {
        assert_eq!(
            of("migration guard held until lamp-update restarts").as_deref(),
            Some(line_of("status.rs", "const GUARD_HELD").as_str())
        );
    }
}
