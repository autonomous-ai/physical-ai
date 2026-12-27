//! Who may ask what of the eyes on the bus's `eyes/who` and `eyes/known`
//! (#10152; their who socket, a direct service with this same check by the
//! PM's ruling, Queue c7688637392, is gone; docs/eyes.md, "Who may ask"):
//! every request ([`Ask`]) is taken only from the part that asks it on a
//! product lamp, as the kernel names the caller of each call
//! ([`pai_ipc::caller`]: its credentials and its pid's cgroup), never from
//! anything the body says.
//!
//! - **The voice**, `pai-voice.service` run as root: the names, who is
//!   here, the questions about a face from a photo and a visitor's yes or no
//!   to being named.
//!   The voice also asks who is known at the lamp now (`{"known":true}`,
//!   #10152), in full.
//! - **pai-cloud**, `pai-cloud.service` run as `pai`: the app's face
//!   from a photo (`faces.add_photo`), its remove (`face.remove`) and its
//!   list with the faces that wait for a yes (`face.list`), and whether a
//!   named text from an older sender may name those it names
//!   (`{"tellable_check":[ids]}`: a yes or no, no name; #2562, #10152).
//! - **pai-skills**, `pai-skills.service` run as `pai`: who is known at
//!   the lamp now, for a watch and a hello (`{"known":true}`, given the name,
//!   its id and its age alone, never the face, a hold or the one held
//!   unsure; #10152). Guard mode names nobody, so it asks no yes to being
//!   named.
//! - **pai-act**, `pai-act.service` run as `pai`: what a person asks about
//!   their own face (contract 0.202): remember it (one face), and by memory's
//!   id of who said the line, forget it or a yes or no to being named. It
//!   sends no name to forget, so none a model wrote reaches a face.
//! - **The developer kit's bridge**, `pai-bridge.service` run as `pai`,
//!   and only while the app's Connect SDK is on ([`pai_msgs::kit::on`],
//!   read at each of its requests, as the skills' manage helper reads it):
//!   the four requests its `eyes/who` service documents, remember, forget,
//!   list and who. The programs the kit deploys run in that unit too. The
//!   eyes check only that the bridge asks and the kit is on, never who asked
//!   the bridge: with the kit on, the bridge serves `eyes/who` on the lamp's
//!   network with no pairing, so anyone who reaches it may ask those four.
//! - **Root by hand**: uid 0 in a login session, a person's own root shell
//!   on the lamp (`sudo` over ssh), on positive evidence only: its cgroup,
//!   read when it connected, is `/user.slice/user-N.slice/session-M.scope`
//!   ([`login_session`]): any request. Root can read and write the people
//!   file anyway, as can some `pai` parts this check refuses (below). It
//!   keeps `pai-cloud face-remove` and the identity session's remembering
//!   (`pai-vision-eval`) working.
//!
//! Anything else is answered `{"error":"authority"}`, as the v2 frames'
//! check answers: another part running as `pai` (a skill, an agent's
//! program, a Store app), a transient unit, `pai` or anyone but root in a
//! login session, a unit run as another user than its own, root in any
//! other cgroup (another system unit, a `run-*.scope` or `docker-*.scope`,
//! `init.scope`) or one that could not be read (a connector gone before it
//! was read), or a caller the kernel could not name (off Linux, every
//! caller). The v2 frames (`pai_msgs::required_face`) keep their own
//! check, the voice's alone.
//!
//! What it can't stop (docs/eyes.md, "What the check can't stop"): a
//! `pai` process that controls an asker (attached to pai-cloud or the
//! bridge), a connector gone before its unit was read whose pid was reused
//! (`pai_ipc::caller`'s best effort), and anything that reaches the people
//! file another way. The eyes run as `pai`, and only pai-bridge,
//! pai-seen and pai-npu hide their folder: a skill refused `list` here
//! can still read the file and signal the eyes, and pai-tasks can also
//! rewrite the file.
use crate::who::Ask;
use pai_ipc::caller::{self, Caller};

/// The voice's unit, run as root.
pub const VOICE_UNIT: &str = "pai-voice.service";
/// pai-cloud's unit, run as `pai`.
pub const CLOUD_UNIT: &str = "pai-cloud.service";
/// pai-skills' unit, run as `pai`.
pub const SKILLS_UNIT: &str = "pai-skills.service";
/// The developer kit's bridge (`deploy/product/pai-bridge.service`), run
/// as `pai`.
pub const KIT_UNIT: &str = "pai-bridge.service";
/// pai-memory's unit, run as its own user, `pai-memory` (Brain v3: it
/// recalls for the one known at the lamp when a person's line opens,
/// `docs/memory.md` "Recall ahead of the turn").
pub const MEMORY_UNIT: &str = "pai-memory.service";
/// pai-world's unit, run as `pai`: whose face is in view, by memory's id
/// (contract 0.159).
pub const WORLD_UNIT: &str = "pai-world.service";
/// The action layer's unit, run as `pai`.
pub const ACT_UNIT: &str = "pai-act.service";
/// The mind's unit, run as `pai`: the lamp's own question about a face from a photo.
pub const MIND_UNIT: &str = "pai-mind.service";
/// pai-memory's own user.
pub const MEMORY_USER: &str = "pai-memory";

/// The uids the parts that ask run as, each looked up once at start
/// (`pai_ipc::caller::uid_named`): `pai`'s, and pai-memory's own. A user not
/// found is `None`, and no part run as it is then an asker: fails closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Uids {
    pub pai: Option<u32>,
    pub memory: Option<u32>,
}

impl Uids {
    /// This host's, read now.
    pub fn read() -> Self {
        Self {
            pai: caller::uid_named("pai"),
            memory: caller::uid_named(MEMORY_USER),
        }
    }
}
/// The callers the bus's `eyes/who` takes a call from at all, as the
/// kernel names each (#10152; `pai_bus::service`): the parts that ask
/// anything here, and root by hand (`Writer::by_hand`). Anyone else's call
/// is answered `not allowed` by the bus before a byte of it is read; each
/// call taken is then held to what its caller may ask ([`takes`]), as a
/// line on the socket is.
pub const ASKERS: &[pai_bus::Writer] = &[
    pai_bus::Writer::new(VOICE_UNIT, "root"),
    pai_bus::Writer::new(CLOUD_UNIT, "pai"),
    pai_bus::Writer::new(SKILLS_UNIT, "pai"),
    pai_bus::Writer::new(KIT_UNIT, "pai"),
    pai_bus::Writer::new(ACT_UNIT, "pai"),
    pai_bus::Writer::new(MIND_UNIT, "pai"),
    pai_bus::Writer::new(MEMORY_UNIT, MEMORY_USER),
    pai_bus::Writer::by_hand(),
];

/// The callers the bus's `eyes/known` takes a call from at all: the parts
/// that wait for who is known (the voice, pai-skills and pai-world), and
/// root by hand. Each call is then held to what its caller may ask ([`takes`]).
pub const KNOWN_ASKERS: &[pai_bus::Writer] = &[
    pai_bus::Writer::new(VOICE_UNIT, "root"),
    pai_bus::Writer::new(SKILLS_UNIT, "pai"),
    pai_bus::Writer::new(WORLD_UNIT, "pai"),
    pai_bus::Writer::by_hand(),
];

/// The one caller the bus's `eyes/photo` takes a call from: pai-cloud, the
/// app's photo of a person, as `pai` (#10152).
pub const PHOTO_ASKERS: &[pai_bus::Writer] = &[pai_bus::Writer::new(CLOUD_UNIT, "pai")];

/// Units whose refusals are counted, and said, each on its own; past this
/// many the rest are counted together, so no caller can grow the count.
pub const MOST_UNITS: usize = 16;

/// A caller that may ask the eyes something on the bus (`eyes/who`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// [`VOICE_UNIT`] as root.
    Voice,
    /// [`CLOUD_UNIT`] as `pai`.
    Cloud,
    /// [`SKILLS_UNIT`] as `pai`.
    Skills,
    /// [`KIT_UNIT`] as `pai`, while Connect SDK is on.
    Kit,
    /// [`MEMORY_UNIT`] as [`MEMORY_USER`]: who is known at the lamp, and
    /// nothing else.
    Memory,
    /// [`WORLD_UNIT`] as `pai`: the waits for who is known, given no name,
    /// and nothing else.
    World,
    /// [`ACT_UNIT`] as `pai`: a person's asks about their own face.
    Act,
    /// [`MIND_UNIT`] as `pai`: the name a face from a photo was added under, to ask its person about
    /// it, and that they were asked; nothing else.
    Mind,
    /// Root in a login session: a person's own root shell.
    ByHand,
}

/// Which [`Asker`] the kernel named `caller` (`uids`: the users' uids,
/// `None` when one is not known, which no part run as it then is), if
/// any. `in_session`: its cgroup was read when it connected and is a login
/// session's ([`in_login_session`]); without that evidence root is no
/// asker. `kit_on` is read only for the bridge's unit as `pai`, and the
/// bridge is no asker while it says no.
pub fn asker_of(
    caller: Option<&Caller>,
    uids: Uids,
    in_session: bool,
    kit_on: impl FnOnce() -> bool,
) -> Option<Asker> {
    let pai = uids.pai;
    if caller::is_unit_as(caller, Some(0), VOICE_UNIT) {
        Some(Asker::Voice)
    } else if caller::is_unit_as(caller, pai, CLOUD_UNIT) {
        Some(Asker::Cloud)
    } else if caller::is_unit_as(caller, pai, SKILLS_UNIT) {
        Some(Asker::Skills)
    } else if caller::is_unit_as(caller, pai, KIT_UNIT) {
        kit_on().then_some(Asker::Kit)
    } else if caller::is_unit_as(caller, uids.memory, MEMORY_UNIT) {
        Some(Asker::Memory)
    } else if caller::is_unit_as(caller, pai, WORLD_UNIT) {
        Some(Asker::World)
    } else if caller::is_unit_as(caller, pai, ACT_UNIT) {
        Some(Asker::Act)
    } else if caller::is_unit_as(caller, pai, MIND_UNIT) {
        Some(Asker::Mind)
    } else {
        caller
            .filter(|caller| in_session && caller.uid == 0 && caller.unit.is_none())
            .map(|_| Asker::ByHand)
    }
}

/// Whether a cgroup's text is a login session's, and whether a caller is
/// root in one, read now: the bus's own check (`pai_bus::caller`), which
/// takes root by hand as an asker of a service (`Writer::by_hand`).
pub use pai_ipc::caller::{in_login_session, login_session};

/// Whether `asker` may ask `ask`: each request from the parts that ask it
/// on a product lamp, and root by hand any. Every request is named here, so
/// a new one is nobody's until it is placed.
pub fn may(asker: Asker, ask: &Ask) -> bool {
    use Asker::{Act, Cloud, Kit, Memory, Mind, Skills, Voice, World};
    let askers: &[Asker] = match ask {
        // The kit's documented remember.
        Ask::Remember(_) => &[Kit],
        // `remember_face`, asked of pai-act: for the face of whoever said the line, and no other's.
        Ask::RememberOne { of: Some(_), .. } => &[Act],
        Ask::RememberOne { of: None, .. } => &[Kit],
        // Theirs by the line they said, which pai-act alone vouches for.
        Ask::Theirs(_) => &[Act],
        // The old file ask from pai-cloud: answered photos_off (#10152); a
        // photo comes on eyes/photo (PHOTO_ASKERS).
        Ask::RememberPhoto { .. } => &[Cloud],
        // The mind asks the person at the lamp; their answer comes through `keep_photo_face`, asked
        // of pai-act.
        Ask::PhotoHere => &[Act, Mind],
        Ask::PhotoAsked(_) | Ask::VisitSharing(_) => &[Mind],
        Ask::PhotoYes(_) | Ask::PhotoNo(_) => &[Act],
        // A visitor's own yes or no, said at the lamp.
        Ask::VisitsYes(_) | Ask::VisitsNo(_) => &[Voice],
        // The app's face.remove, the kit's forget.
        Ask::Forget(_) => &[Cloud, Kit],
        // The voice's names, the kit's list; pai-memory's, for the name on each person's own topic
        // (contract 0.245).
        Ask::List => &[Voice, Kit, Memory],
        // The owner's page alone (face.list).
        Ask::ListWaiting => &[Cloud],
        // Who is here: the voice's; the kit's who.
        Ask::Who => &[Voice, Kit],
        // The one known at the lamp (#10152): the voice's, in full; the
        // skills' and pai-memory's, the name and id alone
        // ([`known_in_full`]). pai-memory asks once a line, and never waits.
        Ask::Known => &[Voice, Skills, Memory],
        Ask::KnownSubscribe => &[Voice, Skills],
        // pai-world's too, with no name in its answer (`known_now::Of::told`).
        Ask::KnownWait(_) => &[Voice, Skills, World],
        // A yes to being named, checked as a named text (from an older
        // sender) goes to the broker: the cloud's alone (#2562, #10152).
        Ask::TellableCheck(_) => &[Cloud],
    };
    asker == Asker::ByHand || askers.contains(&asker)
}

/// Whether the eyes take `ask` from `asker` on the bus: never from no asker,
/// whatever it says; a line that is no request ([`crate::who::ask_of`]'s
/// `None`) from an asker, to be answered `not_understood` as before.
pub fn takes(asker: Option<Asker>, ask: Option<&Ask>) -> bool {
    asker.is_some_and(|asker| ask.is_none_or(|ask| may(asker, ask)))
}

/// Whether `{"known":true}` from `asker` is answered in full (the face,
/// the hold, the one held unsure and the v2 record with the name): the
/// voice's and root's by hand. The skills and pai-memory are given the name,
/// its id and its age alone ([`pai_msgs::known::KnownAnswer::for_skills`]),
/// as the skills read the old known file.
pub fn known_in_full(asker: Option<Asker>) -> bool {
    matches!(asker, Some(Asker::Voice | Asker::ByHand))
}

/// Whether `{"list":true}` from `asker` has memory's id beside each name: for the voice, root by
/// hand, and pai-memory, which knows people by nothing else (contract 0.245).
pub fn ids_beside_names(asker: Option<Asker>) -> bool {
    known_in_full(asker) || asker == Some(Asker::Memory)
}

/// A request's kind, for the journal: a word of its own, never a name it
/// carries.
pub fn kind(ask: Option<&Ask>) -> &'static str {
    match ask {
        None => "a line that is no request",
        Some(Ask::Remember(_)) => "remember",
        Some(Ask::RememberOne { .. }) => "remember one face",
        Some(Ask::RememberPhoto { .. }) => "remember from a photo",
        Some(Ask::PhotoHere) => "photo here",
        Some(Ask::PhotoAsked(_)) => "photo asked",
        Some(Ask::PhotoYes(_)) => "photo yes",
        Some(Ask::PhotoNo(_)) => "photo no",
        Some(Ask::VisitSharing(_)) => "visit sharing",
        Some(Ask::VisitsYes(_)) => "visits yes",
        Some(Ask::VisitsNo(_)) => "visits no",
        Some(Ask::Forget(_)) => "forget",
        Some(Ask::Theirs(_)) => "a person's own face",
        Some(Ask::List) => "list",
        Some(Ask::ListWaiting) => "list with the waiting",
        Some(Ask::Who) => "who",
        Some(Ask::Known) => "known",
        Some(Ask::KnownSubscribe) => "known subscribe",
        Some(Ask::KnownWait(_)) => "known wait",
        Some(Ask::TellableCheck(_)) => "tellable check",
    }
}

/// The requests refused for their caller: counted for each unit, each
/// unit's first said once ([`Refusals::refused`]), and the count said once
/// a minute while there are any ([`Refusals::take_minute`]). Unit names and
/// numbers only.
#[derive(Debug, Default)]
pub struct Refusals {
    /// Each unit (or no unit, by its uid) refused, and how often.
    units: Vec<(String, u64)>,
    /// Refused past [`MOST_UNITS`] units.
    others: u64,
    /// Since the last minute's line.
    minute: u64,
    /// In all, since the eyes started.
    all: u64,
}

impl Refusals {
    /// Counts one request refused for `caller`: the journal's line, the
    /// first time for its unit (and once for all past [`MOST_UNITS`]).
    pub fn refused(&mut self, caller: Option<&Caller>, ask: Option<&Ask>) -> Option<String> {
        self.minute += 1;
        self.all += 1;
        // Counted by its unit, or by its uid in none; said with its uid.
        let (key, said) = match caller {
            None => {
                let key = "a caller the kernel did not name".to_owned();
                (key.clone(), key)
            }
            Some(Caller {
                uid,
                unit: Some(unit),
                ..
            }) => (unit.clone(), format!("{unit} as uid {uid}")),
            Some(Caller {
                uid, unit: None, ..
            }) => {
                let key = format!("no system service as uid {uid}");
                (key.clone(), key)
            }
        };
        let said = if let Some((_, count)) = self.units.iter_mut().find(|(seen, _)| *seen == key) {
            *count += 1;
            None
        } else if self.units.len() < MOST_UNITS {
            self.units.push((key, 1));
            Some(said)
        } else {
            self.others += 1;
            (self.others == 1).then(|| {
                format!("{said}, a caller past the first {MOST_UNITS} (said once for all of them)")
            })
        };
        said.map(|said| {
            format!(
                "pai-eyes: eyes/who: refused {} from {said}: only the voice, pai-cloud, pai-skills, pai-act, the developer kit's bridge while Connect SDK is on and root by hand ask there, each its own requests; said once for this caller, {} refused in all",
                kind(ask),
                self.all
            )
        })
    }

    /// The last minute's count, if any were refused, and how many callers
    /// so far: the journal's line, once a minute at most.
    pub fn take_minute(&mut self) -> Option<String> {
        let refused = std::mem::take(&mut self.minute);
        (refused > 0).then(|| {
            format!(
                "pai-eyes: eyes/who, last minute: {refused} requests refused for their caller ({} in all, from {} callers{})",
                self.all,
                self.units.len(),
                if self.others > 0 {
                    format!(", and {} refused from callers past the first {MOST_UNITS}", self.others)
                } else {
                    String::new()
                }
            )
        })
    }

    /// How many were refused from `unit` (`no system service as uid N` for
    /// a caller in none), since the eyes started.
    pub fn of(&self, unit: &str) -> u64 {
        self.units
            .iter()
            .find(|(seen, _)| seen == unit)
            .map_or(0, |(_, count)| *count)
    }

    /// How many were refused in all.
    pub fn all(&self) -> u64 {
        self.all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::who::ask_of;

    const LAMPOS: u32 = 990;
    const MEMORY: u32 = 991;
    /// The users as a lamp has them.
    const UIDS: Uids = Uids {
        pai: Some(LAMPOS),
        memory: Some(MEMORY),
    };

    fn caller(uid: u32, unit: Option<&str>) -> Caller {
        Caller {
            pid: 7,
            uid,
            unit: unit.map(str::to_owned),
        }
    }

    /// Every legacy request on the wire, as its caller sends it, with the
    /// askers that may send it.
    fn requests() -> Vec<(&'static str, &'static [Asker])> {
        use Asker::{Act, Cloud, Kit, Memory, Mind, Skills, Voice, World};
        vec![
            (r#"{"remember":"Generated Person"}"#, &[Kit]),
            (
                r#"{"remember":"Generated Person","one_face":true,"of":{"face":"f3","from_us":7,"to_us":9}}"#,
                &[Act],
            ),
            (
                r#"{"remember":"Generated Person","one_face":true,"replace":false}"#,
                &[Kit],
            ),
            (r#"{"theirs":"p-be9688998f085098","do":"forget"}"#, &[Act]),
            (r#"{"theirs":"p-be9688998f085098","do":"tell"}"#, &[Act]),
            (
                r#"{"theirs":"p-be9688998f085098","do":"dont_tell"}"#,
                &[Act],
            ),
            (
                r#"{"remember":"Generated Person","photo":"app-7.jpg"}"#,
                &[Cloud],
            ),
            (r#"{"visit_sharing":"p-be9688998f085098"}"#, &[Mind]),
            (r#"{"photo_here":true}"#, &[Act, Mind]),
            (r#"{"photo_asked":"Generated Person"}"#, &[Mind]),
            (r#"{"photo_yes":"Generated Person"}"#, &[Act]),
            (r#"{"photo_no":"Generated Person"}"#, &[Act]),
            (r#"{"visits_yes":"Generated Person"}"#, &[Voice]),
            (r#"{"visits_no":"Generated Person"}"#, &[Voice]),
            (r#"{"forget":"Generated Person"}"#, &[Cloud, Kit]),
            (r#"{"list":true}"#, &[Voice, Kit, Memory]),
            (r#"{"list":true,"waiting":true}"#, &[Cloud]),
            (r#"{"who":true}"#, &[Voice, Kit]),
            (r#"{"known":true}"#, &[Voice, Skills, Memory]),
            (r#"{"known_subscribe":true}"#, &[Voice, Skills]),
            (r#"{"known_wait":null}"#, &[Voice, Skills, World]),
            (r#"{"tellable_check":["p-be9688998f085098"]}"#, &[Cloud]),
        ]
    }

    /// The askers, each as the kernel names it, with the kit's switch on;
    /// root by hand with its login session's evidence.
    fn askers() -> Vec<(Asker, Caller, bool)> {
        vec![
            (Asker::Voice, caller(0, Some(VOICE_UNIT)), false),
            (Asker::Cloud, caller(LAMPOS, Some(CLOUD_UNIT)), false),
            (Asker::Skills, caller(LAMPOS, Some(SKILLS_UNIT)), false),
            (Asker::Kit, caller(LAMPOS, Some(KIT_UNIT)), false),
            (Asker::Memory, caller(MEMORY, Some(MEMORY_UNIT)), false),
            (Asker::World, caller(LAMPOS, Some(WORLD_UNIT)), false),
            (Asker::Act, caller(LAMPOS, Some(ACT_UNIT)), false),
            (Asker::Mind, caller(LAMPOS, Some(MIND_UNIT)), false),
            (Asker::ByHand, caller(0, None), true),
        ]
    }

    /// Callers that may ask nothing: the product's other parts and users.
    fn strangers() -> Vec<Option<Caller>> {
        vec![
            None,
            Some(caller(LAMPOS, Some("pai-tasks.service"))),
            Some(caller(LAMPOS, Some("pai-app@weather.service"))),
            Some(caller(LAMPOS, Some("run-u42.service"))),
            Some(caller(LAMPOS, None)),
            Some(caller(1000, None)),
            Some(caller(0, Some("lamp-update.service"))),
            Some(caller(0, Some("run-u43.service"))),
            // A unit's name as another user than its own.
            Some(caller(LAMPOS, Some(VOICE_UNIT))),
            Some(caller(0, Some(CLOUD_UNIT))),
            Some(caller(0, Some(SKILLS_UNIT))),
            Some(caller(0, Some(KIT_UNIT))),
            Some(caller(1000, Some(CLOUD_UNIT))),
            Some(caller(1000, Some(SKILLS_UNIT))),
            // pai-memory as pai, or as root, is not pai-memory.
            Some(caller(LAMPOS, Some(MEMORY_UNIT))),
            Some(caller(0, Some(MEMORY_UNIT))),
            Some(caller(0, Some(WORLD_UNIT))),
            Some(caller(0, Some(ACT_UNIT))),
        ]
    }

    /// The kernel's naming decides, both unit and uid; the kit's switch is
    /// read for the bridge alone; root needs its login session's evidence.
    #[test]
    fn the_asker_is_the_unit_as_its_user() {
        for (asker, named, in_session) in askers() {
            let read = std::cell::Cell::new(false);
            let found = asker_of(Some(&named), UIDS, in_session, || {
                read.set(true);
                true
            });
            assert_eq!(found, Some(asker), "{named:?}");
            assert_eq!(read.get(), asker == Asker::Kit, "{named:?}");
        }
        for named in strangers() {
            for in_session in [false, true] {
                assert_eq!(
                    asker_of(named.as_ref(), UIDS, in_session, || panic!(
                        "the kit read for {named:?}"
                    )),
                    None,
                    "{named:?} in a session: {in_session}"
                );
            }
        }
        // Root in no unit without a login session's evidence (its cgroup
        // unread, or a scope or slice that is none) is no asker: fails closed.
        assert_eq!(asker_of(Some(&caller(0, None)), UIDS, false, || true), None);
        // The bridge with Connect SDK off is no asker.
        assert_eq!(
            asker_of(Some(&caller(LAMPOS, Some(KIT_UNIT))), UIDS, false, || false),
            None
        );
        // No pai user known: no part run as pai is an asker; no pai-memory
        // user known: pai-memory is none either.
        let none = Uids::default();
        for unit in [CLOUD_UNIT, SKILLS_UNIT, KIT_UNIT] {
            assert_eq!(
                asker_of(Some(&caller(LAMPOS, Some(unit))), none, false, || true),
                None
            );
        }
        assert_eq!(
            asker_of(
                Some(&caller(MEMORY, Some(MEMORY_UNIT))),
                none,
                false,
                || true
            ),
            None
        );
        assert_eq!(
            asker_of(Some(&caller(0, Some(VOICE_UNIT))), none, false, || true),
            Some(Asker::Voice)
        );
    }

    /// Only a login session's own scope is one: never a unit, another
    /// scope, a user's own manager or anything under a session.
    #[test]
    fn a_login_session_is_its_scope_and_nothing_else() {
        for cgroup in [
            "0::/user.slice/user-1000.slice/session-3.scope\n",
            "0::/user.slice/user-0.slice/session-c12.scope\n",
            "12:cpu:/x\n1:name=systemd:/user.slice/user-1000.slice/session-7.scope\n",
        ] {
            assert!(login_session(cgroup), "{cgroup}");
        }
        for cgroup in [
            "",
            "0::/\n",
            "0::/init.scope\n",
            "0::/system.slice/run-u42.scope\n",
            "0::/system.slice/docker-0123abcd.scope\n",
            "0::/system.slice/ssh.service\n",
            "0::/system.slice/lamp-update.service\n",
            "0::/pai.slice/pai-parts.slice/pai-skills.service\n",
            "0::/user.slice/user-1000.slice/user@1000.service/app.slice/run-1.scope\n",
            "0::/user.slice/user-1000.slice/session-3.scope/child\n",
            "0::/user.slice/session-3.scope\n",
            "0::/user.slice/user-x.slice/session-3.scope\n",
            "0::/user.slice/user-1000.slice/session-.scope\n",
            "0::/machine.slice/user.slice/user-1000.slice/session-3.scope\n",
            "12:cpu:/user.slice/user-1000.slice/session-3.scope\n",
        ] {
            assert!(!login_session(cgroup), "{cgroup}");
        }
        // A cgroup that can't be read is no evidence: a connector gone, or
        // a pid there is none of (pid 0: one in a namespace not seen).
        let unseen = Caller {
            pid: 0,
            uid: 0,
            unit: None,
        };
        assert!(!in_login_session(&unseen));
        let gone = Caller {
            pid: u32::MAX - 1,
            uid: 0,
            unit: None,
        };
        assert!(!in_login_session(&gone));
        // Never anyone but root in no unit, whatever its cgroup.
        assert!(!in_login_session(&caller(LAMPOS, None)));
        assert!(!in_login_session(&caller(0, Some("lamp-update.service"))));
    }

    /// Each legacy request kind is taken from its askers and root by hand,
    /// and refused from every other asker and every stranger.
    #[test]
    fn each_request_kind_is_taken_only_from_its_askers() {
        let lines = requests();
        // A person's ask of their own face is one kind, with a line for each of its three wishes, and so
        // is a remembering, of a face named or of whoever is there.
        assert_eq!(lines.len(), 21, "every request kind");
        let mut kinds: Vec<&str> = lines
            .iter()
            .map(|(line, _)| kind(Some(&ask_of(line.as_bytes()).expect(line))))
            .collect();
        kinds.sort_unstable();
        kinds.dedup();
        assert_eq!(kinds.len(), 18, "a line of each kind: {kinds:?}");
        for (line, allowed) in lines {
            let ask = ask_of(line.as_bytes()).expect(line);
            for (asker, named, in_session) in askers() {
                let taken = takes(
                    asker_of(Some(&named), UIDS, in_session, || true),
                    Some(&ask),
                );
                let expected = asker == Asker::ByHand || allowed.contains(&asker);
                assert_eq!(taken, expected, "{line} from {named:?}");
                assert_eq!(may(asker, &ask), expected, "{line} from {asker:?}");
            }
            // The bridge with Connect SDK off asks nothing.
            assert!(!takes(
                asker_of(Some(&caller(LAMPOS, Some(KIT_UNIT))), UIDS, false, || false),
                Some(&ask)
            ));
            // Root in no unit without a login session's evidence.
            assert!(!takes(
                asker_of(Some(&caller(0, None)), UIDS, false, || true),
                Some(&ask)
            ));
            for named in strangers() {
                assert!(
                    !takes(asker_of(named.as_ref(), UIDS, true, || true), Some(&ask)),
                    "{line} from {named:?}"
                );
            }
        }
    }

    /// The one known is told in full to the voice and root by hand alone;
    /// the skills' answer has the name, its id and its age, and nobody else
    /// may ask it at all.
    #[test]
    fn the_known_answer_is_in_full_only_for_the_voice_and_root_by_hand() {
        assert!(known_in_full(Some(Asker::Voice)));
        assert!(known_in_full(Some(Asker::ByHand)));
        for asker in [Asker::Skills, Asker::Cloud, Asker::Kit, Asker::World] {
            assert!(!known_in_full(Some(asker)), "{asker:?}");
        }
        assert!(!known_in_full(None));
        let known = ask_of(br#"{"known":true}"#).unwrap();
        assert!(may(Asker::Skills, &known));
        assert!(!may(Asker::Cloud, &known) && !may(Asker::Kit, &known));
    }

    /// A line that is no request is refused from a stranger before it is
    /// looked at, and left to be answered `not_understood` for an asker.
    #[test]
    fn a_line_that_is_no_request_is_a_strangers_refusal_and_an_askers_not_understood() {
        assert!(!takes(None, None));
        for (asker, ..) in askers() {
            assert!(takes(Some(asker), None));
        }
    }

    /// Each caller's first refusal is said once; every one is counted, the
    /// units bounded; the minute's count is said once and then is nothing.
    #[test]
    fn each_callers_first_refusal_is_said_once_and_every_one_counted() {
        let mut refusals = Refusals::default();
        let tasks = caller(LAMPOS, Some("pai-tasks.service"));
        let list = ask_of(br#"{"list":true}"#);
        let forget = ask_of(br#"{"forget":"Generated Person"}"#);
        let line = refusals
            .refused(Some(&tasks), list.as_ref())
            .expect("the first said");
        assert!(
            line.contains("refused list from pai-tasks.service as uid 990"),
            "{line}"
        );
        assert!(!line.contains("Generated"), "no name: {line}");
        assert_eq!(refusals.refused(Some(&tasks), forget.as_ref()), None);
        assert_eq!(refusals.of("pai-tasks.service"), 2);
        let line = refusals
            .refused(Some(&caller(LAMPOS, None)), forget.as_ref())
            .expect("another caller's first");
        assert!(
            line.contains("refused forget from no system service as uid 990"),
            "{line}"
        );
        assert!(!line.contains("Generated"), "no name: {line}");
        assert!(refusals.refused(None, None).is_some());
        assert_eq!(refusals.refused(None, None), None);
        assert_eq!(refusals.all(), 5);
        let minute = refusals.take_minute().expect("five refused");
        assert!(
            minute.contains("last minute: 5 requests refused"),
            "{minute}"
        );
        assert!(minute.contains("from 3 callers"), "{minute}");
        assert_eq!(refusals.take_minute(), None, "none since");
        // Bounded: past MOST_UNITS units, the rest together, said once.
        let mut said = 0;
        for unit in 0..MOST_UNITS + 5 {
            let named = caller(LAMPOS, Some(&format!("run-u{unit}.service")));
            said += usize::from(refusals.refused(Some(&named), list.as_ref()).is_some());
        }
        assert_eq!(refusals.units.len(), MOST_UNITS);
        assert_eq!(
            said,
            MOST_UNITS - 3 + 1,
            "each kept unit once, the rest once"
        );
        assert_eq!(refusals.others, 8);
        let minute = refusals.take_minute().unwrap();
        assert!(
            minute.contains("and 8 refused from callers past the first 16"),
            "{minute}"
        );
    }
}
