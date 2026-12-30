//! The owner's opt-in for `pai-seen` (#6543, phase 0's first line): off by
//! default, given in the app or by the owner's spoken yes, and off again on
//! any forget or a redo of setup.
//!
//! The yes is kept as room sounds and face expressions are (#5500,
//! `pai_msgs::consent`): [`FILE`] in the consent folder,
//! `{"version":1,"seen_activity":"yes","at_unix_s":N,"by":"voice"|"app"}`,
//! present only while the yes stands (Fourteen's design on #6543), and
//! with `PAI_NOTICING_BY_DEFAULT=on` (#7767) a missing file is a yes
//! nobody gave and a kept `"no"` stays no. That folder is the voice's and
//! root's helper's own store: `pai-seen` never reads or writes it. It takes
//! the opt-in from `consent/state` ([`Topic`], `pai_msgs::ConsentState`'s
//! `seen_activity`), said by the voice's service alone at each change and
//! every second, each message good for 3 s, as the voice reads the file by
//! `pai_msgs::consent::read_or`, the one rule every reader kept. No message,
//! one that has run out or one that can't be read is no
//! ([`Topic::now`] says none), and a no reaches the gate within a second.
use pai_msgs::ConsentFollow;
use pai_msgs::consent::{self, Kept};
use std::io;

/// The yes's key in its file.
pub const KEY: &str = "seen_activity";

/// The yes's file in the consent folder, the voice's and root's helper's
/// own: never read here.
pub const FILE: &str = "seen-activity.json";

/// `pai-seen`'s subscriber's name on `consent/state`.
pub const CONSENT_SUBSCRIBER: &str = "seen_consent";

/// Where the opt-in is kept.
pub trait Reader {
    /// What the kept opt-in says now. Anything missing or unreadable is
    /// [`Kept::default`]: no yes.
    fn read(&self) -> Kept;
}

/// The opt-in as `consent/state` says it ([`pai_msgs::ConsentFollow`]): from
/// the voice's service alone, as the kernel names each message's sender,
/// held on a thread of its own. Read only, and never the consent folder.
#[derive(Clone, Debug, Default)]
pub struct Topic {
    follow: ConsentFollow,
}

impl Topic {
    /// The opt-in as `follow` holds it: the product's ([`Topic::start`]) or
    /// a test's own.
    pub fn following(follow: ConsentFollow) -> Self {
        Self { follow }
    }

    /// `consent/state` on `bus`, from the voice's service alone.
    pub fn start(bus: &pai_bus::Bus) -> io::Result<Self> {
        ConsentFollow::start(bus, CONSENT_SUBSCRIBER).map(Self::following)
    }

    /// The opt-in as the newest good message says it, as `pai_msgs::consent`'s
    /// one rule reads the file ([`consent::read_or`]): a kept `"no"` is no, a
    /// missing file is the default's yes with `PAI_NOTICING_BY_DEFAULT` on
    /// ([`consent::BY_DEFAULT`], with no time), a file that can't be read is
    /// no; and whether there is no file at all. None while there is no good
    /// message: none heard yet, the last run out, or one that can't be read.
    pub fn now(&self) -> Option<(Kept, bool)> {
        self.follow.state().map(|state| {
            let seen = &state.seen_activity;
            (seen.kept(), seen.gone)
        })
    }
}

impl Reader for Topic {
    /// [`Topic::now`]'s opt-in; no good message is no yes.
    fn read(&self) -> Kept {
        self.now().map(|(kept, _)| kept).unwrap_or_default()
    }
}

/// Whether the opt-in stands at this step, from what `consent/state` says
/// now ([`Topic::now`]), the latch told when the file is gone. With no good
/// message (none heard yet, the last run out, or one that can't be read) it
/// doesn't: the gate fails closed.
pub fn stands(now: Option<(Kept, bool)>, latch: &mut OptIn) -> bool {
    now.is_some_and(|(kept, gone)| {
        if gone {
            latch.gone();
        }
        latch.on(&kept)
    })
}

/// The opt-in as the gate takes it: a kept yes, and no forget since it was
/// given.
///
/// Forget everything (`memory/forgot`) turns the opt-in off (phase 0's
/// fifth line). The voice removes the kept yes; `pai-seen` does not. This
/// latch holds it off in the running process from the forget on, however
/// slow that removal is: a yes whose `at_unix_s` is not later than the
/// forget is refused, until the file is gone ([`OptIn::gone`]) or replaced
/// by a later yes. A yes with no time cannot be shown to be later, so it
/// stays off while the latch holds. The latch holds only an explicit yes
/// (#7767): the default's (no file at all, with `PAI_NOTICING_BY_DEFAULT`
/// on, read as [`consent::Kept::by_default`], never from a file's text) is
/// no yes a forget takes back, since a forget never turns noticing off when
/// nobody turned it on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OptIn {
    /// When the last forget came, in Unix seconds, if one has since start
    /// and its file has not been seen gone since.
    forgot_at_unix_s: Option<u64>,
}

impl OptIn {
    /// A forget came at `now_unix_s`: the opt-in is off from now on until a
    /// later yes, or until the file is gone.
    pub fn forgot(&mut self, now_unix_s: u64) {
        self.forgot_at_unix_s = Some(
            self.forgot_at_unix_s
                .map_or(now_unix_s, |at| at.max(now_unix_s)),
        );
    }

    /// The file was read gone: the yes the forget refused is removed, so
    /// the latch has nothing left to hold.
    pub fn gone(&mut self) {
        self.forgot_at_unix_s = None;
    }

    /// Whether `kept` is a yes the gate takes.
    pub fn on(&self, kept: &Kept) -> bool {
        if !kept.yes {
            return false;
        }
        if kept.by_default {
            return true;
        }
        match self.forgot_at_unix_s {
            None => true,
            Some(forgot) => kept.at_unix_s.is_some_and(|given| given > forgot),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{Consent, ConsentState};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("seen-opt-in-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// What `consent/state` says of a consent folder, as the voice reads it
    /// (`ConsentState::read`): the opt-in a reader of the topic is given.
    struct Voiced {
        path: PathBuf,
        folder: PathBuf,
        by_default: bool,
    }

    impl Voiced {
        fn in_folder(folder: &Path) -> Self {
            Self {
                path: folder.join(FILE),
                folder: folder.to_path_buf(),
                by_default: false,
            }
        }

        fn by_default(self, by_default: bool) -> Self {
            Self { by_default, ..self }
        }

        fn read(&self) -> Kept {
            ConsentState::read(&self.folder, self.by_default)
                .seen_activity
                .kept()
        }

        fn gone(&self) -> bool {
            ConsentState::read(&self.folder, self.by_default)
                .seen_activity
                .gone
        }
    }

    /// The opt-in on the topic, from a test's publisher in the voice's
    /// place: no message, one said long ago, a no, and a yes; then the
    /// file's going said as gone, and the voice stopping is no within 3 s.
    #[test]
    fn the_opt_in_is_the_topics_and_no_without_a_good_message() {
        let root = folder("topic");
        let bus = pai_bus::Bus::new(&root)
            .unwrap()
            .boot_id(Some("consent-test"));
        let topic = Topic::following(
            ConsentFollow::hear(
                bus.subscribe_typed(ConsentState::TOPIC, CONSENT_SUBSCRIBER, ConsentState::TYPE)
                    .unwrap(),
            )
            .unwrap(),
        );
        assert_eq!(topic.now(), None, "no message");
        assert_eq!(topic.read(), Kept::default());
        let mut out = bus
            .publisher_declared(ConsentState::TOPIC, &ConsentState::declaration(), "voice")
            .unwrap();
        out.stamp_monotonic_clock();
        let yes = ConsentState {
            seen_activity: Consent {
                allowed: true,
                by: Some(consent::BY_APP.into()),
                at_unix_s: Some(7),
                ..Consent::default()
            },
            ..ConsentState::default()
        };
        out.publish_json(pai_bus::monotonic_us().saturating_sub(5_000_000), &yes)
            .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(topic.now(), None, "a stale message");
        let mut until = |state: &ConsentState, done: &dyn Fn(Option<(Kept, bool)>) -> bool| {
            let began = Instant::now();
            while !done(topic.now()) {
                out.publish_json(pai_bus::monotonic_us(), state).unwrap();
                assert!(began.elapsed() < Duration::from_secs(2), "{state:?}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        until(&yes, &|now| now.is_some_and(|(kept, _)| kept.yes));
        let latch = OptIn::default();
        let (kept, gone) = topic.now().unwrap();
        assert!(latch.on(&kept) && !gone);
        assert_eq!(kept.at_unix_s, Some(7));
        assert_eq!(kept.by.as_deref(), Some(consent::BY_APP));
        // A no, then the file gone.
        let no = ConsentState {
            seen_activity: Consent {
                no: true,
                by: Some(consent::BY_VOICE.into()),
                at_unix_s: Some(8),
                ..Consent::default()
            },
            face_expressions: yes.seen_activity.clone(),
            room_sounds: yes.seen_activity.clone(),
        };
        until(&no, &|now| now.is_some_and(|(kept, _)| kept.no));
        assert!(!latch.on(&topic.read()));
        let gone = ConsentState {
            seen_activity: Consent {
                gone: true,
                ..Consent::default()
            },
            ..ConsentState::default()
        };
        until(&gone, &|now| now.is_some_and(|(_, gone)| gone));
        // A yes, and then nothing more said: none within 3 s.
        until(&yes, &|now| now.is_some_and(|(kept, _)| kept.yes));
        let quiet = Instant::now();
        while topic.now().is_some() {
            assert!(
                quiet.elapsed() < Duration::from_millis(3_200),
                "not run out"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!latch.on(&topic.read()));
        let _ = std::fs::remove_dir_all(root);
    }

    /// #7767: off, a missing file is no, as before; with
    /// `PAI_NOTICING_BY_DEFAULT` on it is a yes nobody gave, with no time; a
    /// kept no and a file that can't be read stay no either way.
    #[test]
    fn a_missing_opt_in_is_the_default_only_with_the_switch() {
        let folder = folder("default");
        let latch = OptIn::default();
        let off = Voiced::in_folder(&folder).by_default(false);
        let on = Voiced::in_folder(&folder).by_default(true);
        assert_eq!(off.read(), Kept::default(), "missing, off");
        // The first builder's c7003588081: with the switch on, a missing
        // file is no until the voice's migration of earlier nos is done.
        assert!(!latch.on(&on.read()), "missing, on, no done mark");
        std::fs::write(folder.join(consent::OLD_NOS_DONE), b"{}").unwrap();
        assert_eq!(off.read(), Kept::default(), "missing, off, done mark");
        let kept = on.read();
        assert!(latch.on(&kept), "missing, on");
        assert_eq!(kept.by.as_deref(), Some(consent::BY_DEFAULT));
        assert_eq!(kept.at_unix_s, None);
        for text in [
            consent::no_bytes(KEY, 9, consent::BY_VOICE),
            b"not json".to_vec(),
        ] {
            std::fs::write(&on.path, &text).unwrap();
            assert!(!latch.on(&on.read()), "{}", String::from_utf8_lossy(&text));
            assert!(!latch.on(&off.read()), "{}", String::from_utf8_lossy(&text));
        }
        std::fs::remove_file(&on.path).unwrap();
        std::fs::create_dir(&on.path).unwrap();
        assert!(!latch.on(&on.read()), "unreadable");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn off_unless_a_kept_yes() {
        let folder = folder("off");
        let file = Voiced::in_folder(&folder).by_default(false);
        let latch = OptIn::default();
        assert!(!latch.on(&file.read()), "missing");
        assert!(file.gone());
        for text in [
            "",
            "yes",
            "[1]",
            r#"{"seen_activity":"no"}"#,
            r#"{"seen_activity":true}"#,
            r#"{"seen_activity":"YES"}"#,
            r#"{"seen_activity":"yes "}"#,
            r#"{"face_expressions":"yes"}"#,
            r#"{"room_sounds":"yes"}"#,
        ] {
            std::fs::write(&file.path, text).unwrap();
            assert!(!latch.on(&file.read()), "{text}");
            assert!(!file.gone(), "{text}");
        }
        std::fs::write(&file.path, vec![b' '; consent::MOST_BYTES as usize + 1]).unwrap();
        assert!(!latch.on(&file.read()), "too long");
        // Unreadable: a folder where the file should be.
        std::fs::remove_file(&file.path).unwrap();
        std::fs::create_dir(&file.path).unwrap();
        assert!(!latch.on(&file.read()), "unreadable");
        std::fs::remove_dir(&file.path).unwrap();
        for by in [consent::BY_VOICE, consent::BY_APP] {
            std::fs::write(&file.path, consent::bytes(KEY, 7, by)).unwrap();
            let kept = file.read();
            assert!(latch.on(&kept), "a kept yes by {by}");
            assert_eq!(kept.at_unix_s, Some(7));
            assert_eq!(kept.by.as_deref(), Some(by));
        }
        // The shape the voice writes, word for word.
        std::fs::write(
            &file.path,
            r#"{"version":1,"seen_activity":"yes","at_unix_s":9,"by":"voice"}"#,
        )
        .unwrap();
        assert!(latch.on(&file.read()));
        // Once the file is gone, the next read is no.
        std::fs::remove_file(&file.path).unwrap();
        assert!(!latch.on(&file.read()));
        assert!(file.gone());
        let _ = std::fs::remove_dir_all(folder);
    }

    /// No good message closes the gate at once, the next good one opens it again; a no closes it; a forget holds a yes from
    /// before it until the file is seen gone.
    #[test]
    fn no_good_message_closes_the_gate() {
        let yes = |at| Kept {
            yes: true,
            by: Some(consent::BY_APP.into()),
            at_unix_s: Some(at),
            ..Kept::default()
        };
        let mut latch = OptIn::default();
        assert!(!stands(None, &mut latch), "before the first message");
        assert!(stands(Some((yes(7), false)), &mut latch));
        assert!(!stands(None, &mut latch), "run out");
        assert!(stands(Some((yes(7), false)), &mut latch));
        let no = Kept {
            no: true,
            by: Some(consent::BY_APP.into()),
            ..Kept::default()
        };
        assert!(!stands(Some((no, false)), &mut latch));
        latch.forgot(100);
        assert!(!stands(Some((yes(50), false)), &mut latch));
        assert!(!stands(Some((Kept::default(), true)), &mut latch));
        assert!(
            stands(Some((yes(50), false)), &mut latch),
            "the latch let go"
        );
    }

    #[test]
    fn the_yes_is_the_consent_folders_own_file() {
        assert_eq!(
            Path::new(consent::FOLDER).join(FILE),
            consent::file_in(Path::new(consent::FOLDER), KEY).unwrap()
        );
    }

    #[test]
    fn a_forget_turns_it_off_until_a_later_yes_or_the_file_gone() {
        let yes_at = |at: Option<u64>| Kept {
            yes: true,
            by: Some("app".into()),
            at_unix_s: at,
            ..Kept::default()
        };
        let mut latch = OptIn::default();
        assert!(latch.on(&yes_at(Some(100))));
        latch.forgot(200);
        assert!(!latch.on(&yes_at(Some(100))), "given before the forget");
        assert!(!latch.on(&yes_at(Some(200))), "given in the same second");
        assert!(!latch.on(&yes_at(None)), "a yes with no time");
        assert!(latch.on(&yes_at(Some(201))), "given again after");
        // An earlier forget never moves it back.
        latch.forgot(150);
        assert!(!latch.on(&yes_at(Some(200))));
        assert!(!latch.on(&Kept::default()));
        // The file seen gone: the latch lets go, and the next yes counts.
        latch.gone();
        assert!(latch.on(&yes_at(Some(120))));
        assert!(latch.on(&yes_at(None)));
    }

    /// The first builder's c7003588081 on #7767: with the switch on, a lamp
    /// whose app mark stands beside no seen-activity yes (a stop, an app's
    /// off or a forget from before the default) never reads the default:
    /// before the voice's migration the missing file is no, and after it
    /// the no it keeps (`"by":"voice"`) is no, so no desk picture is asked.
    #[test]
    fn with_the_switch_on_a_mark_beside_no_yes_sends_no_desk_picture() {
        use crate::gate::{Closed, Inputs, may_request};
        let folder = folder("old-no");
        std::fs::write(
            consent::mark_in(&folder),
            br#"{"version":1,"after_unix_ms":5000}"#,
        )
        .unwrap();
        let on = Voiced::in_folder(&folder).by_default(true);
        let latch = OptIn::default();
        let asks = |kept: &Kept| {
            may_request(&Inputs {
                opted_in: latch.on(kept),
                privacy_open: Some(true),
                someone: Some(true),
                faces: Some(1),
                asleep: Some(false),
            })
        };
        assert!(on.gone());
        assert_eq!(
            asks(&on.read()),
            Err(Closed::NoOptIn),
            "before the migration"
        );
        // The voice's migration: the no kept, then its done mark.
        std::fs::write(&on.path, consent::no_bytes(KEY, 5, consent::BY_VOICE)).unwrap();
        std::fs::write(folder.join(consent::OLD_NOS_DONE), b"{}").unwrap();
        assert_eq!(
            asks(&on.read()),
            Err(Closed::NoOptIn),
            "after the migration"
        );
        let _ = std::fs::remove_dir_all(folder);
    }

    /// #7767: the latch holds only an explicit yes. With
    /// `PAI_NOTICING_BY_DEFAULT` on, a missing file (the default's yes) is
    /// on through a forget, since a forget never turns noticing off that
    /// nobody turned on; a kept yes, the voice's or the app's, is held as
    /// before, and a kept no stays no. Off, a missing file is no either way.
    #[test]
    fn a_forget_holds_only_an_explicit_yes() {
        let folder = folder("forget-default");
        std::fs::write(folder.join(consent::OLD_NOS_DONE), b"{}").unwrap();
        let on = Voiced::in_folder(&folder).by_default(true);
        let off = Voiced::in_folder(&folder).by_default(false);
        let mut latch = OptIn::default();
        latch.forgot(200);
        assert!(latch.on(&on.read()), "the default, after a forget");
        assert!(!latch.on(&off.read()), "missing, off");
        std::fs::write(&on.path, consent::bytes(KEY, 100, consent::BY_VOICE)).unwrap();
        assert!(!latch.on(&on.read()), "a kept yes before the forget");
        std::fs::write(&on.path, consent::no_bytes(KEY, 300, consent::BY_VOICE)).unwrap();
        assert!(!latch.on(&on.read()), "a kept no");
        // A yes with no time from a file is no default's.
        std::fs::write(&on.path, br#"{"seen_activity":"yes","by":"app"}"#).unwrap();
        assert!(!latch.on(&on.read()), "a kept yes with no time");
        // Nor one whose text says the default's `by` (Twelve's P3 3 on
        // #7928): only a missing file is, either way the switch is.
        std::fs::write(&on.path, br#"{"seen_activity":"yes","by":"default"}"#).unwrap();
        assert!(!latch.on(&on.read()), "a file saying by default, on");
        assert!(!latch.on(&off.read()), "a file saying by default, off");
        let _ = std::fs::remove_dir_all(folder);
    }
}
