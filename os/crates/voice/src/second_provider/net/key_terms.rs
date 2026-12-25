//! What the second route's speech to text listens for beside the lamp's own
//! name (`keyterm`, #753, the hearing half of #1712's quality plan): the
//! unit's own words first (`PAI_SECOND_KEY_TERMS`, the places people ask
//! about and words like "desk lamp"), then, with `PAI_SECOND_KNOWN_NAMES=on`,
//! the names the lamp knows: the one typed at setup, and the agents it hands
//! work to ("Claude Code", "Codex", "OpenCode", "Devin", when it has a tasks part).
//! Never the known faces' names: the list of everyone the lamp remembers would
//! leave the house with every line, people who only asked to be recognised
//! among them (the reviewer on #1818). Sending them needs the owner's yes.
//! A name misheard is a wrong answer: on lamp-4ace on 19 Oct "Hanoi" came
//! back tangled, and on lamp-52e6 on 15 Oct "Hey Lamp" as "Palin".
//!
//! Last come the names of the acts the lamp can do ([`follow_acts`]), an act
//! added on the lamp among them, with no restart: on the test lamp on 25 Dec
//! an act asked for by its name was heard as another word in 11 of 12 tries
//! ("cower" as "power", "shy" as "shot"), and the talk picked it 48 of 48
//! times from the words as said, 9 of 48 as heard (#12831). The name alone:
//! an act's line may hold what a person said, and never leaves the lamp.
//!
//! The names are read now and every minute after, on a thread of their own,
//! so no line waits on a file. The lamp's zone is not one of
//! them: `Asia/Ho_Chi_Minh` is Hanoi's too, so a place belongs in the unit's
//! words.
use pai_msgs::{ActLibrary, ActNow};
use std::sync::{Mutex, OnceLock};

/// The lamp's own name, which the query always gives first.
pub const NAME: &str = "Lamp";
/// At most this many terms after the lamp's name. Deepgram takes 100 and
/// 500 tokens, and advises the 20 to 50 that matter most.
pub const MOST: usize = 49;
/// A term is at most this many characters: setup's own limit for a name
/// (`person::MOST_CHARS`).
pub const MOST_CHARS: usize = 64;

// Registered only in the normal voice worker. The separate interruption listener keeps its
// own hints. Read the effective catalogs at connection time, including after a kit push/remove.
static SKILLS: OnceLock<crate::tools::Settings> = OnceLock::new();

/// The names of the lamp's acts as they are now, as a person says them.
static ACTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The voice's own name on `act/library`.
const ACTS_READER: &str = "voice_act_names";

/// Listens for the names of the lamp's acts from now on, read off
/// `act/library`, whose one writer the kernel names.
pub fn follow_acts(root: &std::path::Path) {
    follow(root, &ACTS);
}

/// `act/library`, from its one writer, checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
pub(crate) fn subscribe(bus: &pai_bus::Bus, reader: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_from(
        ActLibrary::TOPIC,
        reader,
        ActLibrary::TYPE,
        ActLibrary::WRITERS,
    )
}

/// Off Linux no kernel names a writer, and a test on Linux is no
/// `pai-act.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
pub(crate) fn subscribe(bus: &pai_bus::Bus, reader: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(ActLibrary::TOPIC, reader, ActLibrary::TYPE)
}

fn follow(root: &std::path::Path, names: &'static Mutex<Vec<String>>) {
    let said = pai_bus::Bus::new(root).and_then(|bus| subscribe(&bus, ACTS_READER));
    let following = said.and_then(|mut said| {
        std::thread::Builder::new()
            .name("act-names".into())
            .spawn(move || {
                loop {
                    match said.recv(ActNow::EVERY) {
                        Ok(Some(message)) => {
                            if let Ok(library) = message.parse::<ActLibrary>()
                                && library.check().is_ok()
                                && let Ok(mut acts) = names.lock()
                            {
                                *acts = act_names(&library);
                            }
                        }
                        Ok(None) => {}
                        Err(_) => std::thread::sleep(ActNow::EVERY),
                    }
                }
            })
    });
    if let Err(error) = following {
        eprintln!("pai-voice: act/library is not read, and no act's name is listened for: {error}");
    }
}

/// Each act's name as it is said: `music_chill` is "music chill".
fn act_names(library: &ActLibrary) -> Vec<String> {
    let said = |act: &pai_msgs::NamedAct| act.name.replace('_', " ");
    library.acts.iter().map(said).collect()
}

/// How many key terms the last stream asked for beside the name, so the
/// journal says the count once each time it changes (#12464: the main test
/// lamp's "Hey Lamp" came back misheard, and nothing said how long the list
/// that went with the name was). The count only, never a term.
static TOLD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

/// The journal's line for a stream asking `terms` beside the name, once
/// each time their count changes from the one last `told`; none when it is
/// the same.
fn count_line(told: &std::sync::atomic::AtomicUsize, terms: &[String]) -> Option<String> {
    let count = terms.len();
    (told.swap(count, std::sync::atomic::Ordering::Relaxed) != count).then(|| {
        format!("pai-voice: speech to text listens for its name and {count} more key terms")
    })
}

/// [`count_line`] against the voice's own count, journaled.
pub(super) fn tell_count(terms: &[String]) {
    if let Some(line) = count_line(&TOLD, terms) {
        eprintln!("{line}");
    }
}

pub(super) async fn with_current_catalog(terms: Vec<String>) -> Vec<String> {
    let settings = SKILLS.get().filter(|_| crate::skill_named::speech_on());
    let mut terms = with_catalog(terms, settings.cloned()).await;
    let acts = ACTS.lock().map(|acts| acts.clone()).unwrap_or_default();
    extend(&mut terms, acts, spoken);
    terms
}

/// A phrase of the lamp's own as it is said: digits too, as in "dance 529".
fn spoken(term: &str) -> bool {
    term.chars().count() <= MOST_CHARS
        && term
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '\'' | '’'))
}

async fn with_catalog(
    mut terms: Vec<String>,
    settings: Option<crate::tools::Settings>,
) -> Vec<String> {
    let Some(settings) = settings else {
        return terms;
    };
    let asks = tokio::task::spawn_blocking(move || crate::tools::speech_asks(&settings))
        .await
        .unwrap_or_default();
    extend(&mut terms, asks, |term| {
        // Skill manifests accept digits in spoken phrases as well as letters and apostrophes.
        (2..=8).contains(&term.split_whitespace().count()) && spoken(term)
    });
    terms
}

/// What a stream listens for after the lamp's name: the unit's words
/// (`fixed`), then the words of a skill's make with [`SKILL_ENVIRONMENT`]
/// on ([`SKILL_TERMS`]), then the owner's place's names from the app, with
/// `PAI_OWNER_PLACE=on` (`crate::owner_place::terms`, #4333), then the
/// names the lamp knows ([`known`]), each once.
pub fn listening(fixed: &[String]) -> Vec<String> {
    // Not with `PAI_SECOND_LINE_KEY_TERMS=plain` (#9658/#9695).
    listening_with(fixed, skill_terms_on())
}

/// The interruption listener keeps the enabled skill terms even when ordinary
/// request lines omit them in the paired plain-key-terms trial.
pub(super) fn for_stops(fixed: &[String]) -> Vec<String> {
    listening_with(fixed, skill_terms_on())
}

/// [`listening`], with the words of a skill's make (`skill`) or without.
fn listening_with(fixed: &[String], skill: bool) -> Vec<String> {
    gather(
        fixed
            .iter()
            .cloned()
            .chain(
                SKILL_TERMS
                    .iter()
                    .filter(|_| skill)
                    .map(|term| (*term).to_owned()),
            )
            .chain(crate::owner_place::terms()),
    )
}

/// `on` only; off unless set. Speech to text listens for the words a
/// skill's make is asked with ([`SKILL_TERMS`]), after the unit's own. On
/// lamp-9adf on 17 Nov the owner's "Lamp, make a skill: every morning at
/// nine, read me my new emails" was written four times without the word,
/// "Make me a skew every real morning" and "Plan. Acne rescue s 9AM" among
/// them, and the model then read the mail now and set a daily reminder of
/// the words; typed in the app, the same ask made the skill.
pub const SKILL_ENVIRONMENT: &str = "PAI_SKILL_KEYTERM";

/// The words listened for with [`SKILL_ENVIRONMENT`]: few, as Deepgram
/// advises, and plain ([`gather`] keeps each once, within [`MOST`]).
pub const SKILL_TERMS: [&str; 3] = ["skill", "make a skill", "new skill"];

/// Whether [`SKILL_ENVIRONMENT`] is on in this process.
pub fn skill_terms_on() -> bool {
    on(pai_env::var(SKILL_ENVIRONMENT).ok().as_deref())
}

/// Whether the switch is on: `on`, and nothing else.
pub fn on(value: Option<&str>) -> bool {
    value == Some("on")
}

/// Keep skill terms available when the worker can run skills.
pub fn start_from_environment(settings: &crate::tools::Settings) {
    if crate::skill_named::speech_on() && (settings.skills.is_some() || settings.exec.is_some()) {
        let _ = SKILLS.set(crate::tools::Settings {
            skills: settings.skills.clone(),
            exec: settings.exec.clone(),
            ..Default::default()
        });
    }
}

/// `terms` in order, each once (by its lower case, and never the lamp's own
/// name, which the query gives first), each plain and at most
/// [`MOST_CHARS`], at most [`MOST`] in all.
pub fn gather(terms: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut kept = Vec::new();
    extend(&mut kept, terms, plain);
    kept
}

fn extend(
    kept: &mut Vec<String>,
    terms: impl IntoIterator<Item = String>,
    valid: impl Fn(&str) -> bool,
) {
    for term in terms {
        if kept.len() >= MOST {
            break;
        }
        let term = term.split_whitespace().collect::<Vec<_>>().join(" ");
        let lower = term.to_lowercase();
        if valid(&term)
            && lower != crate::call_name::name().to_lowercase()
            && !kept.iter().any(|other| other.to_lowercase() == lower)
        {
            kept.push(term);
        }
    }
}

/// A term Deepgram takes as meant: words of letters, with spaces, hyphens
/// and apostrophes between them. Never a comma or a semicolon, which it
/// would read as one literal term and boost nothing.
fn plain(term: &str) -> bool {
    let count = term.chars().count();
    (1..=MOST_CHARS).contains(&count)
        && term.chars().next().is_some_and(char::is_alphabetic)
        && term
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, ' ' | '-' | '\'' | '’'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(names: &[&str]) -> ActLibrary {
        let act = |name: &&str| pai_msgs::NamedAct {
            name: (*name).into(),
            line: "What Leo asked for on Sunday.".into(),
            digest: "0".repeat(64),
            open: false,
            voice: None,
            voice_only: false,
            says: Vec::new(),
        };
        let library = ActLibrary {
            acts: names.iter().map(act).collect(),
        };
        library.check().unwrap();
        library
    }

    /// Read off the bus as it changes, with no restart.
    #[test]
    fn an_act_added_on_the_lamp_is_listened_for_with_no_restart() {
        static HEARD: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let folder = std::env::temp_dir().join(format!("act-names-{}", std::process::id()));
        follow(&folder, &HEARD);
        let bus = pai_bus::Bus::new(&folder).unwrap();
        let mut says = bus
            .publisher_declared(ActLibrary::TOPIC, &ActLibrary::declaration(), "act")
            .unwrap();
        for (acts, heard) in [
            (&["nod"][..], &["nod"][..]),
            (&["bumblebee", "nod"], &["bumblebee", "nod"]),
        ] {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while *HEARD.lock().unwrap() != heard && std::time::Instant::now() < until {
                let _ = says.publish_json(pai_bus::monotonic_us(), &library(acts));
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(*HEARD.lock().unwrap(), heard);
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The names as a person says them, after everything listened for
    /// already, each once and within [`MOST`]; never an act's line.
    #[test]
    fn the_acts_are_listened_for_by_their_names_alone() {
        let names = act_names(&library(&["cower", "dance_529", "music_chill", "nod"]));
        assert_eq!(names, ["cower", "dance 529", "music chill", "nod"]);
        let mut terms = gather(["Hanoi".to_owned(), "Nod".to_owned()]);
        extend(&mut terms, names.clone(), spoken);
        assert_eq!(terms, ["Hanoi", "Nod", "cower", "dance 529", "music chill"]);
        let mut full = gather((0..MOST).map(|n| format!("word {}", "a".repeat(n + 1))));
        let before = full.clone();
        extend(&mut full, names, spoken);
        assert_eq!(full, before, "what was listened for before stays");
    }

    /// The count of key terms is said once each time it changes, and never a
    /// term (#12464).
    #[test]
    fn the_key_terms_count_is_said_once_each_time_it_changes() {
        let told = std::sync::atomic::AtomicUsize::new(usize::MAX);
        let terms = |n: usize| (0..n).map(|i| format!("term {i}")).collect::<Vec<_>>();
        let first = count_line(&told, &terms(3)).expect("said the first time");
        assert!(first.ends_with("its name and 3 more key terms"), "{first}");
        assert!(!first.contains("term 0"), "{first}");
        assert_eq!(count_line(&told, &terms(3)), None);
        assert!(count_line(&told, &terms(0)).is_some_and(|line| line.contains("and 0 more")));
        assert_eq!(count_line(&told, &terms(0)), None);
    }

    #[tokio::test]
    async fn a_new_stream_gets_the_current_catalogs_declared_asks_only() {
        let dir = std::env::temp_dir().join(format!("lamp-speech-asks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(crate::tools::CATALOG_FILE);
        let settings = crate::tools::Settings {
            skills: Some(dir.clone()),
            ..Default::default()
        };
        let fixed = vec!["Stop".to_owned()];
        std::fs::write(&file, serde_json::json!({
            "tools":[{"name":"evening_plan", "description":"Description stays local."},{"name":"other"}],
            "asks":{"evening_plan":["Plan my evening", "plan my night"],"other":["plan my evening","start round 2"]},
            "when":{"other":"Private notes stay local."}
        }).to_string()).unwrap();
        // A made skill's triggers join this list only when the runtime enables made asks.
        let declared = serde_json::json!({"made_asks":{"made-here":["start desk break"]}});
        let original = std::fs::read(&file).unwrap();
        std::fs::write(&file, declared.to_string()).unwrap();
        crate::made_skill::set_asks_here(Some(false));
        assert!(crate::tools::speech_asks(&settings).is_empty());
        crate::made_skill::set_asks_here(Some(true));
        assert_eq!(crate::tools::speech_asks(&settings), ["start desk break"]);
        crate::made_skill::set_asks_here(None);
        std::fs::write(&file, original).unwrap();
        let terms = with_catalog(fixed.clone(), Some(settings.clone())).await;
        assert_eq!(
            terms,
            ["Stop", "plan my evening", "plan my night", "start round 2"]
        );
        let url = super::super::stt::url(
            None,
            crate::second_config::SttModel::Nova,
            None,
            &terms,
            false,
        )
        .unwrap();
        let sent: Vec<_> = url
            .query_pairs()
            .filter(|(k, _)| k == "keyterm")
            .map(|(_, v)| v.into_owned())
            .collect();
        assert_eq!(
            sent,
            [
                "Lamp",
                "Stop",
                "plan my evening",
                "plan my night",
                "start round 2"
            ]
        );
        assert_eq!(with_catalog(fixed.clone(), None).await, fixed);
        let full: Vec<_> = (0..MOST).map(|i| format!("existing {i}")).collect();
        assert_eq!(
            with_catalog(full.clone(), Some(settings.clone())).await,
            full
        );
        std::fs::write(&file, r#"{"asks":{"new_skill":["time to stretch"]}}"#).unwrap();
        assert_eq!(
            with_catalog(fixed.clone(), Some(settings.clone())).await,
            ["Stop", "time to stretch"]
        );
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(with_catalog(fixed.clone(), Some(settings)).await, fixed);
    }

    #[test]
    fn the_units_words_come_first_then_the_names_the_lamp_knows() {
        let fixed = ["Hanoi", "desk lamp"].map(String::from);
        assert_eq!(
            gather(
                fixed
                    .iter()
                    .cloned()
                    .chain(["Minh", "Sam", "Ngọc Anh"].map(String::from))
            ),
            ["Hanoi", "desk lamp", "Minh", "Sam", "Ngọc Anh"]
        );
        // Nothing read in this process: the unit's words alone.
        assert_eq!(listening(&fixed), fixed);
    }

    #[test]
    fn each_term_is_kept_once_plain_and_within_deepgrams_bounds() {
        // Twice in two casings, and the lamp's own name: once, and never it.
        assert_eq!(
            gather(["sam", "Sam", "lamp", "Lamp"].map(String::from)),
            ["sam"]
        );
        // A zone said as UTC+7, a comma, a number: none is a name.
        for not_a_name in ["UTC+7", "Sam, Minh", "R2D2", "", " ", "-Sam"] {
            assert!(gather([not_a_name.to_owned()]).is_empty(), "{not_a_name:?}");
        }
        assert_eq!(gather(["  New   York ".to_owned()]), ["New York"]);
        assert!(gather(["A".repeat(MOST_CHARS + 1)]).is_empty());
        let many = (0..200).map(|n| {
            format!(
                "Person {}",
                char::from(b'a' + (n % 26) as u8)
                    .to_string()
                    .repeat(1 + n / 26)
            )
        });
        assert_eq!(gather(many).len(), MOST);
    }

    /// With the skill switch, the words of a make come after the unit's
    /// own and before the names; each once, and within the bound with the
    /// unit's own words at theirs.
    #[test]
    fn the_words_of_a_skills_make_follow_the_units_own_with_the_switch() {
        let fixed = ["Hanoi", "Skill"].map(String::from);
        assert_eq!(listening_with(&fixed, false), fixed);
        assert_eq!(
            listening_with(&fixed, true),
            ["Hanoi", "Skill", "make a skill", "new skill"]
        );
        for term in SKILL_TERMS {
            assert_eq!(gather([term.to_owned()]), [term], "{term}");
        }
        let full: Vec<String> = (0..crate::second_config::MOST_KEY_TERMS)
            .map(|n| format!("Place {}", char::from(b'a' + n as u8)))
            .collect();
        let heard = listening_with(&full, true);
        assert!(heard.len() <= MOST, "{}", heard.len());
        assert!(
            SKILL_TERMS
                .iter()
                .all(|term| heard.iter().any(|said| said == term))
        );
    }

    #[test]
    fn the_switch_is_on_only_for_on() {
        assert!(on(Some("on")));
        for off in [None, Some(""), Some("off"), Some("ON")] {
            assert!(!on(off), "{off:?}");
        }
    }
}
