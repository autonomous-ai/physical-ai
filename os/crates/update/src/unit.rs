//! A part's unit file, as far as an update reads and changes it: the
//! program its `ExecStart=` starts, in the folder named by the build.
//!
//! A part is installed as `/opt/pai/<folder>/<sha256>/<binary>` (formerly
//! `/opt/lampOS/<folder>/<sha256>/<binary>`) and its
//! unit names that path (docs/joining.md, "Installing"). The 64 hex
//! characters are the build. Changing a part's build is writing another
//! build in their place, everywhere the unit names that folder: a part's
//! files beside its binary (the controls' settings) are named through the
//! same folder.
//!
//! A product part (docs/install.md) is started through a link instead:
//! `<root>/<folder>/current/<binary>`, `current` naming the build's
//! folder. Changing its build is replacing the link; its unit stays as it is.

pub mod activation;
mod restart_order;
pub(crate) use restart_order::start_order;

/// The original product root, still used by the updater.
pub const INSTALLED: &str = "/opt/lampOS/";
/// The product root after the level 17 switch.
pub const RENAMED: &str = "/opt/pai/";
/// The link a product part is started through.
pub const CURRENT: &str = "current";

/// The program a unit starts, when it is a part installed by build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The folder of its builds: `/opt/lampOS/voice/`, or on lamp-4ace
    /// `/opt/lampOS/releases/` for the voice.
    pub builds: String,
    /// The build: 64 lowercase hex characters.
    pub build: String,
    /// The binary's name: `lamp-voice`.
    pub binary: String,
    /// Started through `current`, which names the build: a switch replaces
    /// the link and leaves the unit as it is.
    pub linked: bool,
}

impl Program {
    /// The build's folder, as the unit names it: `/opt/lampOS/voice/<sha256>/`.
    pub fn folder(&self) -> String {
        folder(&self.builds, &self.build)
    }
}

/// A build's folder: `<builds><build>/`.
pub fn folder(builds: &str, build: &str) -> String {
    format!("{builds}{build}/")
}

// Both the unit reader and pruning must agree on the build roots. The
// updater's parent is always real and always under the original root.
fn split_folder(path: &str) -> Option<(&str, &str, &str)> {
    let root = [INSTALLED, RENAMED]
        .into_iter()
        .find(|root| path.starts_with(*root))?;
    let (part, rest) = path.strip_prefix(root)?.split_once('/')?;
    (crate::manifest::is_token(part) && !(root == RENAMED && part == "update"))
        .then_some((root, part, rest))
}

fn build_name(build: &str) -> bool {
    build.len() == 64 && crate::manifest::is_lower_hex(build)
}

/// A single part folder and a full build name below either install root.
pub fn is_build_folder(path: &str) -> bool {
    split_folder(path)
        .and_then(|(_, _, rest)| rest.strip_suffix('/'))
        .is_some_and(build_name)
}

// The part directory need not match the binary stem (for example,
// lamp-4ace uses releases for voice). The install generation must match.
fn command(text: &str) -> Option<(String, &str, &str)> {
    let line = text
        .lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("ExecStart="))?;
    // systemd's prefixes: - @ : + ! say how to run it, not what.
    let command = line.trim_start_matches(['-', '@', ':', '+', '!']);
    let path = command.split_whitespace().next()?;
    let (root, part, rest) = split_folder(path)?;
    let (build, binary) = rest.split_once('/')?;
    let prefix = if root == RENAMED { "pai-" } else { "lamp-" };
    if !binary.starts_with(prefix)
        || !crate::manifest::is_binary_name(binary)
        || binary.starts_with("lamp-update-")
        || (part == "update") != (binary == crate::own::BINARY)
    {
        return None;
    }
    Some((format!("{root}{part}/"), build, binary))
}

/// The build-pinned program of the unit's first `ExecStart=`.
pub fn program(text: &str) -> Option<Program> {
    let (builds, build, binary) = command(text)?;
    build_name(build).then(|| Program {
        builds,
        build: build.to_owned(),
        binary: binary.to_owned(),
        linked: false,
    })
}

/// The build folder and binary of a unit starting through `current`.
pub fn linked(text: &str) -> Option<(String, String)> {
    let (builds, link, binary) = command(text)?;
    (link == CURRENT).then(|| (builds, binary.to_owned()))
}

/// The program of a linked unit on a lamp: the build is where its
/// `current` link points, which must be a build's name (64 hex).
pub fn linked_program(text: &str, root: &std::path::Path) -> Option<Program> {
    let (builds, binary) = linked(text)?;
    let link = root.join(builds.trim_start_matches('/')).join(CURRENT);
    let target = std::fs::read_link(link).ok()?;
    let build = target.to_str()?;
    build_name(build).then(|| Program {
        builds,
        build: build.to_owned(),
        binary,
        linked: true,
    })
}

/// A part's `current` link, as the lamp names it: `/opt/lampOS/voice/current`.
pub fn current(builds: &str) -> String {
    format!("{builds}{CURRENT}")
}

/// The unit with its program's folder at `build` instead: every place it
/// names the old build's folder.
pub fn with_build(text: &str, program: &Program, build: &str) -> String {
    text.replace(&program.folder(), &folder(&program.builds, build))
}

/// What a unit says once its comments and blank lines are left out: two
/// units that differ only there are the same unit to systemd.
fn meaning(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim_end)
        .filter(|line| {
            let line = line.trim_start();
            !line.is_empty() && !line.starts_with('#') && !line.starts_with(';')
        })
        .collect()
}

/// Whether two units would make systemd do the same.
/// The last value a unit's `Environment=` lines give `name`, as systemd
/// reads them: assignments split by spaces, each perhaps in double quotes.
pub fn environment(text: &str, name: &str) -> Option<String> {
    let mut found = None;
    for line in text.lines().map(str::trim) {
        let Some(assignments) = line.strip_prefix("Environment=") else {
            continue;
        };
        let mut word = String::new();
        let mut quoted = false;
        let mut words = Vec::new();
        for c in assignments.chars() {
            match c {
                '"' => quoted = !quoted,
                ' ' if !quoted => words.push(std::mem::take(&mut word)),
                _ => word.push(c),
            }
        }
        words.push(word);
        for word in words {
            if let Some(value) = word
                .strip_prefix(name)
                .and_then(|rest| rest.strip_prefix('='))
            {
                found = Some(value.to_owned());
            }
        }
    }
    found
}

pub fn same(a: &str, b: &str) -> bool {
    meaning(a) == meaning(b)
}

/// The lines only in `before` (`- `) and only in `after` (`+ `), in order,
/// for a person to read before an update is applied.
pub fn differences(before: &str, after: &str) -> Vec<String> {
    let (before, after) = (meaning(before), meaning(after));
    let mut lines: Vec<String> = before
        .iter()
        .filter(|line| !after.contains(line))
        .map(|line| format!("- {line}"))
        .collect();
    lines.extend(
        after
            .iter()
            .filter(|line| !before.contains(line))
            .map(|line| format!("+ {line}")),
    );
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn each_layout_preserves_its_real_root_for_pinned_and_linked_units() {
        for (root, binary) in [("/opt/lampOS/", "lamp-voice"), ("/opt/pai/", "pai-voice")] {
            let builds = format!("{root}releases/");
            let line = |build: &str| format!("ExecStart=-{builds}{build}/{binary} serve");
            let pinned = program(&line(A)).unwrap();
            assert_eq!(pinned.binary, binary);
            assert_eq!(pinned.builds, builds);
            assert!(is_build_folder(&pinned.folder()));
            assert_eq!(with_build(&line(A), &pinned, B), line(B));
            let dir = tempfile::tempdir().unwrap();
            let folder = dir.path().join(builds.trim_start_matches('/'));
            std::fs::create_dir_all(&folder).unwrap();
            std::os::unix::fs::symlink(A, folder.join(CURRENT)).unwrap();
            let active = linked_program(&line(CURRENT), dir.path()).unwrap();
            assert_eq!(
                active,
                Program {
                    linked: true,
                    ..pinned
                }
            );
        }
        let updater = linked("ExecStart=/opt/lampOS/update/current/lamp-update serve").unwrap();
        assert_eq!(updater.0, crate::own::FOLDER);
        assert_eq!(updater.1, crate::own::BINARY);
        assert!(is_build_folder(&format!("/opt/lampOS/update/{A}/")));
    }

    #[test]
    fn roots_and_programs_cannot_be_mixed_or_escape_their_part() {
        for (base, binary) in [
            ("/opt/pai/a", "lamp-a"),
            ("/opt/lampOS/a", "pai-a"),
            ("/opt/pai/update", "pai-update"),
            ("/opt/pai/update", "pai-a"),
            ("/opt/pai/a", "pai-update-back"),
            ("/opt/lampOS/a", "lamp-update"),
            ("/opt/lampOS/update", "lamp-a"),
            ("/opt/pai/a", "pai-a/extra"),
            ("/opt/pai/a", "pai-../x"),
            ("/opt/pai/../a", "pai-a"),
            ("/opt/pai//a", "pai-a"),
        ] {
            assert_eq!(linked(&format!("ExecStart={base}/current/{binary}")), None);
            assert_eq!(program(&format!("ExecStart={base}/{A}/{binary}")), None);
        }
        for part in ["update", ".", "..", "a/b", "", "/a"] {
            assert!(!is_build_folder(&format!("/opt/pai/{part}/{A}/")));
        }
        for build in ["current", &A[1..], &A.to_uppercase(), "../"] {
            assert!(!is_build_folder(&format!("/opt/pai/voice/{build}/")));
        }
    }

    /// #8615: the ring's day ceiling is one value, the product unit's, raised
    /// from 24 to 60, then eased to 30 because owners found 60 glaring; the
    /// hardware contract allows at most 120, and the night stays under
    /// Actions' light cap of 24.
    #[test]
    fn the_product_ring_ceiling_is_the_day_default_within_the_contract() {
        let exec = include_str!("../../../deploy/product/pai-voice.service")
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="))
            .unwrap();
        let value: u16 = exec
            .split_whitespace()
            .skip_while(|word| *word != "--ring-channel-ceiling")
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(value, 30, "{exec}");
        assert!(value <= 120);
        assert_eq!(exec.matches("--ring-channel-ceiling").count(), 1, "{exec}");
    }

    /// The product's "who it answers" switches, and the bus they read the
    /// name and the faces from.
    const WHO_IT_ANSWERS: [&str; 13] = [
        "PAI_BUS",
        "PAI_BUS_AUDIO",
        "PAI_ATTENTION",
        "PAI_ROOM_FACTS",
        "PAI_SPOKEN_TO",
        "PAI_ONE_AS_LAMP",
        "PAI_NAME_IN_PASSING",
        "PAI_NAME_NOTE",
        "PAI_NAME_NOTE_BUSY",
        "PAI_CUT_KEEPS_NAME",
        "PAI_SHORT_SOUNDS",
        "PAI_VOICE_ROUTE",
        "PAI_SIMPLE_CALL",
    ];

    /// The voice's clock, its zone database and the session's opening fact.
    const CLOCK_AND_SESSION: [&str; 5] = [
        "PAI_TOOLS",
        "PAI_CLOCK",
        "PAI_TIME_PLACES",
        "PAI_KERNEL_CLOCK",
        "PAI_SESSION_FACT",
    ];

    #[test]
    fn the_product_voice_sets_whom_it_answers_and_its_clock() {
        let product = include_str!("../../../deploy/product/pai-voice.service");
        for name in WHO_IT_ANSWERS {
            let value = environment(product, name);
            assert!(value.is_some(), "the product voice unit sets no {name}");
        }
        for name in CLOCK_AND_SESSION {
            assert_eq!(environment(product, name).as_deref(), Some("on"), "{name}");
        }
        // Every switch attention.md names that the product voice sets is in the group above, or
        // the clock group or here, outside the attention group: a new attention switch can't be
        // forgotten (the Reviewer-lead's P3 on #2883). Head touch goes on with the product's
        // own pins and its try (#1362).
        // Reports decide nothing about whom the voice answers: a held line naming reports
        // gets one round for `reports_stop`, the product's only (#2862). The product's voice
        // print is for the linked services alone (`PAI_SAME_VOICE_FOR=services`): no rule on
        // whom the voice answers reads it but `PAI_FOLLOW_UPS`'s window, inert without
        // `PAI_SAID_TO_ME` (docs/same-voice.md, "For the services only").
        // `PAI_TASKS_AFTER_NEWS` only picks the tool the first round must call on the line after
        // the lamp's own task news; it decides nothing about whom the voice answers (#8809).
        const NOT_THE_GROUP: [&str; 8] = [
            "PAI_FIRST_OUTPUT",
            "PAI_HEAD_TOUCH",
            "PAI_REPORTS",
            "PAI_SAME_VOICE_FOR",
            "PAI_SAME_VOICE_MODEL",
            "PAI_SECOND_LOOK",
            "PAI_TASKS_AFTER_NEWS",
            "PAI_THREAD_FILE",
        ];
        let attention = include_str!("../../../docs/attention.md");
        for line in product.lines() {
            let Some(name) = line
                .strip_prefix("Environment=")
                .and_then(|rest| rest.split('=').next())
            else {
                continue;
            };
            let named = attention.match_indices(name).any(|(at, _)| {
                !attention[at + name.len()..]
                    .starts_with(|c: char| c == '_' || c.is_ascii_alphanumeric())
                    && !attention[..at].ends_with(|c: char| c == '_' || c.is_ascii_alphanumeric())
            });
            if named {
                assert!(
                    WHO_IT_ANSWERS.contains(&name)
                        || CLOCK_AND_SESSION.contains(&name)
                        || NOT_THE_GROUP.contains(&name),
                    "{name} is named in attention.md and set in the product voice: add it to the group or leave it out on purpose"
                );
            }
        }
        // The faces the name note and the spoken-to rule read reach the bus only when the eyes publish.
        let product_eyes = include_str!("../../../deploy/product/pai-eyes.service");
        assert_eq!(environment(product_eyes, "PAI_BUS").as_deref(), Some("on"));
    }

    #[test]
    fn a_new_build_is_written_everywhere_the_folder_is_named() {
        let text = format!(
            "[Service]\nExecStart=/opt/lampOS/controls/{A}/lamp-controls serve --config /opt/lampOS/controls/{A}/controls.json\n"
        );
        let program = program(&text).unwrap();
        assert_eq!(program.build, A);
        let changed = with_build(&text, &program, B);
        assert_eq!(changed, text.replace(A, B));
        assert_eq!(super::program(&changed).unwrap().build, B);
        assert!(is_build_folder(&program.folder()));
        assert!(!is_build_folder("/opt/lampOS/"));
        assert!(!is_build_folder(&format!("/opt/lampOS/../{A}/")));
        assert!(!is_build_folder(&format!("/etc/{A}/")));
    }

    #[test]
    fn only_a_part_installed_by_build_is_a_program() {
        for text in [
            "ExecStart=/usr/bin/amixer set Speaker 80%\n".to_owned(),
            format!("ExecStart=/opt/lampOS/voice/{A}/bash\n"),
            format!("ExecStart=/opt/lampOS/voice/{}/lamp-voice\n", &A[..60]),
            format!("ExecStart=/opt/lampOS/a/b/{A}/lamp-voice\n"),
            "[Service]\n".to_owned(),
        ] {
            assert_eq!(program(&text), None, "{text}");
        }
        let prefixed = format!("ExecStart=-/opt/lampOS/voice/{A}/lamp-voice serve\n");
        assert_eq!(program(&prefixed).unwrap().binary, "lamp-voice");
    }

    #[test]
    fn comments_do_not_make_a_unit_another() {
        let a = "# one\n[Service]\nExecStart=/x\n\n";
        let b = "[Service]\n# two\nExecStart=/x\n";
        assert!(same(a, b));
        assert!(!same(a, "[Service]\nExecStart=/x --on\n"));
        assert_eq!(
            differences(a, "[Service]\nExecStart=/x --on\n"),
            vec!["- ExecStart=/x", "+ ExecStart=/x --on"]
        );
    }
}
