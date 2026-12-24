//! `PAI_PERSON_SCOPE_SEEN`: a line is in a known person's scope only when
//! their own face was seen speaking it, else the room's (reviewer-three's P1
//! and P2 on #3435, Second's late-keeper case at 09:24).
use super::*;
use crate::memory_scope::{FaceCache, KEEPER_WAIT, ScopeLease};
use crate::speaking_faces::SpeakingFaces;
use std::sync::atomic::{AtomicBool, Ordering};

/// The eyes' answer naming A with face `f1`, written by the eyes of boot
/// [`BOOT`] after their first frame (as `pai-eyes` keeps it), so
/// `known_with_boot` pairs it with that boot.
fn known_file(what: &str, eyes: &SpeakingFaces) -> std::path::PathBuf {
    eyes.look(
        Instant::now(),
        Some(((BOOT, 0), &pai_msgs::Faces { faces: vec![] })),
    );
    // No tolerance at the boot's first frame (Fourth's P2 on #3038).
    std::thread::sleep(Duration::from_millis(5));
    let path = std::env::temp_dir().join(format!(
        "scope-seen-{what}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    crate::eyes_known::name(&path, "A", None);
    crate::eyes_known::face(&path, Some("f1"));
    path
}

/// The eyes' answer written a second before the boot's first frame is
/// older than it and pairs with no boot; written now, it pairs (#9674: the
/// wall time a write is paired by is the one the eyes' first frame is
/// timed by).
#[test]
fn a_known_face_written_before_the_first_frame_pairs_once_written_now() {
    let eyes = SpeakingFaces::default();
    let path = known_file("stamped-now", &eyes);
    let pair = Some(("A".to_owned(), format!("{BOOT}/f1")));
    assert_eq!(eyes.known_with_boot(&path), pair, "as written");
    crate::eyes_known::written_at(&path, std::time::SystemTime::now() - Duration::from_secs(1));
    assert_eq!(
        eyes.known_with_boot(&path),
        None,
        "written before the first frame"
    );
    crate::eyes_known::written_at(&path, std::time::SystemTime::now());
    assert_eq!(eyes.known_with_boot(&path), pair, "written now");
    clean(&path);
}

/// Whom the face cache names before a line, by line ([`NAMED_LINES`]).
type NamedBy = fn(u64) -> Option<bool>;

/// The eyes' boot the known answer was written under.
const BOOT: &str = "eyes";

thread_local! {
    /// `PAI_PERSON_SCOPE_ONE_FACE_READS` ([`Engine::reading_by_one_face`])
    /// for the next [`lines_known`] on this thread, once.
    static ONE_FACE_READS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The owner's language ([`Engine::in_language`]) for the next
    /// [`lines_known`] on this thread, once (#8185).
    static LANGUAGE: std::cell::Cell<Option<crate::language::Language>> =
        const { std::cell::Cell::new(None) };
    /// Lines the voice gives no sound, once each, in the next
    /// [`lines_known`] on this thread (#8185: a fixed line never rendered).
    static SILENT_ONCE: std::cell::RefCell<Vec<&'static str>> =
        const { std::cell::RefCell::new(Vec::new()) };
    /// The first request a fixed `going_on` answers for, in the next
    /// [`lines_known`] on this thread, once: lines before it are in no
    /// conversation going on (#7454: a one-face line, then a carried yes).
    static GOING_ON_FROM: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// `PAI_CONVERSATION_CARRIED_MEMORY` ([`Engine::reading_carried`]) for
    /// the next [`lines_known`] on this thread, once.
    static CARRIED_MEMORY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same-voice check not running for the route
    /// ([`Engine::reading_carried_where_heard`]) for the next
    /// [`lines_known`] on this thread, once.
    static CARRIED_UNHEARD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The murmured line's mouths the next [`lines_known`] on this thread
    /// reads in place of [`S4_OPENING_MOUTHS`], once.
    static MURMUR_MOUTHS: std::cell::Cell<Option<&'static [pai_msgs::SpeakingState]>> =
        const { std::cell::Cell::new(None) };
    /// For the next [`lines_known`] on this thread, once: line 1's answer
    /// stops before this sentence is played, and line 2 begins then, so
    /// line 1 is cut short and its words wait for line 2's verdict
    /// (`PAI_JOIN_CUT_WORDS`, #1712); with the flag, short sounds are
    /// checked and line 2's end is marked as one, so a line 2 with words
    /// is held unjudged.
    static CUT_FIRST: std::cell::Cell<Option<(&'static str, bool)>> =
        const { std::cell::Cell::new(None) };
    /// `PAI_SESSION_PERSON` ([`Engine::keeping_session_person`]) for the
    /// next [`lines_known`] on this thread, once.
    static SESSION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whom the face cache names before each line of the next
    /// [`lines_known`] on this thread, once, by line: `Some(false)` the
    /// known answer's person matched, `Some(true)` their name the eyes hold
    /// (sticky), `None` nobody. Unset, as `named` says once at the start.
    static NAMED_LINES: std::cell::Cell<Option<NamedBy>> =
        const { std::cell::Cell::new(None) };
    /// The line of the next [`lines_known`] on this thread, once, before
    /// which privacy goes on (the camera not allowed, `memory_camera`).
    static PRIVACY_AT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// From this line on, the eyes publish no fresh looks, in the next
    /// [`lines_known`] on this thread, once. This is not an empty view.
    static EYES_UNAVAILABLE_FROM: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Added to each line's request in the next [`lines_known`] on this
    /// thread, once, for a test reading what is kept by request across the
    /// crate (`remember::kept_out`).
    static REQUEST_BASE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The voice's own copy of the eyes' speaking (`PAI_EYES_SPEAKING`)
    /// off for the next [`lines_known`] on this
    /// thread, once, as in the product since #8791: no
    /// [`Engine::confirming_forgets_by_sight`], so `forget_sight` is `None`.
    static NO_SIGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The one face whose mouth the next [`lines_known`] on this thread
    /// reads by its corners (`from: corners`), once: the product's eyes
    /// mesh the largest face only. Every other face's is read by the mesh.
    static CORNERS: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

/// The worker's own setup (`worker::see_who_speaks`) with
/// `PAI_SECOND_SPEAKING_FACE` on, then the engine's scoping by sight set
/// as `seen` (the worker always scopes by sight; the rig drives both), whose
/// eyes' reader fails to start: a relative bus root, which
/// `pai_bus::Bus::new` refuses (reviewer-two's P2, Second's P3 on #3437).
fn failed_reader(engine: Engine, known: &std::path::Path, seen: bool) -> Engine {
    let (engine, eyes, reader) = super::super::worker::see_who_speaks(
        engine,
        Some(&known.to_path_buf()),
        Some(std::path::Path::new("relative-bus-root")),
        true,
    );
    assert!(
        eyes.is_none() && reader.is_none(),
        "the reader never started"
    );
    engine.scoping_by_sight(seen).naming_by_one_face(seen)
}

fn clean(path: &std::path::Path) {
    crate::eyes_known::nobody(path);
}

/// The eyes of boot `boot` while a line is said: a face `f1` in view,
/// speaking it or silent, until `done`. Under another boot than [`BOOT`]
/// the eyes started again and their `f1` is a different face.
fn feed(
    eyes: Arc<SpeakingFaces>,
    f1_speaks: bool,
    boot: &'static str,
    done: Arc<AtomicBool>,
) -> std::thread::JoinHandle<()> {
    feed_faces(eyes, vec![("f1", f1_speaks)], &[], None, boot, done)
}

thread_local! {
    /// How long a feeder's thread waits before its first look, for this
    /// test's feeders only: a thread slow to start, as on a loaded machine
    /// (#10051). Zero, at once.
    static FIRST_LOOK_LATE: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
}

/// How long [`feed_faces`] waits for its thread's first look before it
/// gives up and returns all the same.
const FIRST_LOOK_WAIT: Duration = Duration::from_secs(10);

/// [`feed`] with `in_view` the faces in each look, by passing id, each
/// speaking it or silent; none, looks with no face in them. With `mouths`,
/// each look reads every face's mouth by the next of them in turn instead.
/// Each mouth is read by the mesh, but `corners`'s by its corners.
/// It returns once the eyes have its first look, so a line submitted after
/// it is never judged before its faces are in view (#10051: under load the
/// thread's first look came after the line's 40 ms, and a yes by their face
/// alone in view was judged with no face).
fn feed_faces(
    eyes: Arc<SpeakingFaces>,
    in_view: Vec<(&'static str, bool)>,
    mouths: &'static [pai_msgs::SpeakingState],
    corners: Option<&'static str>,
    boot: &'static str,
    done: Arc<AtomicBool>,
) -> std::thread::JoinHandle<()> {
    let late = FIRST_LOOK_LATE.with(std::cell::Cell::get);
    let (looked, first_look) = std::sync::mpsc::channel::<()>();
    let feeder = std::thread::spawn(move || {
        std::thread::sleep(late);
        let mut frame = 0u64;
        while !done.load(Ordering::Acquire) {
            let mouth = (!mouths.is_empty()).then(|| mouths[frame as usize % mouths.len()]);
            let faces = pai_msgs::Faces {
                faces: in_view
                    .iter()
                    .map(|&(id, speaks)| pai_msgs::Face {
                        pitch: None,
                        looking: None,
                        id: id.to_owned(),
                        xmin: 0.1,
                        ymin: 0.1,
                        xmax: 0.3,
                        ymax: 0.4,
                        confidence: 1.0,
                        yaw: None,
                        facing: None,
                        speaking: Some(pai_msgs::Speaking {
                            state: mouth.unwrap_or(if speaks {
                                pai_msgs::SpeakingState::Yes
                            } else {
                                pai_msgs::SpeakingState::No
                            }),
                            score: 0.9,
                            from: Some(if corners == Some(id) {
                                pai_msgs::SpeakingFrom::Corners
                            } else {
                                pai_msgs::SpeakingFrom::Mesh
                            }),
                        }),
                        follows: None,
                    })
                    .collect(),
            };
            frame += 1;
            eyes.look(Instant::now(), Some(((boot, frame), &faces)));
            if frame == 1 {
                let _ = looked.send(());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    // Ended without a look (`done` already set) or looked: either way on.
    let _ = first_look.recv_timeout(FIRST_LOOK_WAIT);
    feeder
}

/// A face's mouth read speaking in one look of four and unread in the
/// rest: never seen speaking it (no majority), but a face alone in view is
/// then named for the reply by `named_alone`
/// ([`SpeakingFaces::alone_in_view`]; lamp-06c1, 5 Nov, S4's opening line:
/// read speaking in 1 of 9 looks).
const S4_OPENING_MOUTHS: &[pai_msgs::SpeakingState] = &[
    pai_msgs::SpeakingState::Yes,
    pai_msgs::SpeakingState::Unknown,
    pai_msgs::SpeakingState::Unknown,
    pai_msgs::SpeakingState::Unknown,
];

struct Outcome {
    lease: Option<String>,
    /// Whose the first line was.
    told: Option<String>,
    /// Whose each line was as it was answered, in order.
    asked: Vec<Option<String>>,
    /// Every output of the turn, as [`turn`]'s labels.
    labels: Vec<String>,
    /// Whether the line's lease ends held, told from the conversation as
    /// it stood ([`crate::memory_scope::ScopeSnapshot::held`]).
    held: bool,
    /// As [`Self::held`], for each line as it was answered, in order.
    held_each: Vec<bool>,
    /// Each line the mind was asked, in its words, and whose it was then.
    lines: Vec<(Option<String>, String)>,
}

async fn one_line(
    what: &str,
    words: &str,
    chats: Vec<Vec<net::Result<ChatEvent>>>,
    f1_speaks: bool,
    boot: &'static str,
    seen: bool,
) -> Outcome {
    one_line_eyes(what, words, chats, f1_speaks, boot, seen, true, None).await
}

/// [`one_line`], with `eyes_up` false set up by the worker with a reader
/// that fails to start ([`failed_reader`]): the engine never gets the
/// eyes.
#[allow(clippy::too_many_arguments)]
async fn one_line_eyes(
    what: &str,
    words: &str,
    chats: Vec<Vec<net::Result<ChatEvent>>>,
    f1_speaks: bool,
    boot: &'static str,
    seen: bool,
    eyes_up: bool,
    early: Option<&str>,
) -> Outcome {
    let in_view = vec![("f1", f1_speaks)];
    one_line_with(
        what, words, chats, in_view, boot, seen, eyes_up, early, None, true,
    )
    .await
}

/// [`one_line_eyes`] with `in_view` the faces in each of the eyes' looks
/// ([`feed_faces`]) and `going_on` whether A is in a conversation going on
/// (`PAI_CONVERSATION_CARRIES`, #4339); none, the switch off. With
/// `named` false the face cache names nobody, so the line is admitted as the
/// room's (lamp-06c1's turns with no face line, 29 Oct).
#[allow(clippy::too_many_arguments)]
async fn one_line_with(
    what: &str,
    words: &str,
    chats: Vec<Vec<net::Result<ChatEvent>>>,
    in_view: Vec<(&'static str, bool)>,
    boot: &'static str,
    seen: bool,
    eyes_up: bool,
    early: Option<&str>,
    going_on: Option<bool>,
    named: bool,
) -> Outcome {
    one_line_saving(
        what, words, chats, in_view, boot, seen, eyes_up, early, going_on, named, false,
    )
    .await
}

/// [`one_line_with`] with `saves` as `PAI_CONVERSATION_CARRIED_SAVES`
/// ([`Engine::saving_carried`]).
#[allow(clippy::too_many_arguments)]
async fn one_line_saving(
    what: &str,
    words: &str,
    chats: Vec<Vec<net::Result<ChatEvent>>>,
    in_view: Vec<(&'static str, bool)>,
    boot: &'static str,
    seen: bool,
    eyes_up: bool,
    early: Option<&str>,
    going_on: Option<bool>,
    named: bool,
    saves: bool,
) -> Outcome {
    lines_saving(
        what,
        vec![(words.to_owned(), in_view, 0)],
        chats,
        boot,
        seen,
        eyes_up,
        early,
        going_on,
        named,
        saves,
        Voice::Off,
    )
    .await
}

/// `PAI_PERSON_SCOPE_ONE_FACE` for [`lines_saving`]: off, or on with the
/// rule's record of another voice in the conversation.
#[derive(Clone, Copy, PartialEq)]
enum Voice {
    /// The switch off.
    Off,
    /// On, no other voice heard.
    One,
    /// On, another voice heard earlier in the conversation.
    AnotherBefore,
    /// On, another voice heard as this line was judged.
    AnotherInIt,
    /// On, the same-voice check not running: the rule judges the line, but
    /// nothing ever records another voice.
    Unchecked,
    /// On, the rule judging this line and hearing no other voice, as on a
    /// route whose same-voice check runs.
    Judged,
}

/// One line said: its words, the faces in the eyes' looks while it is said
/// ([`feed_faces`]), and the seconds since the line before.
type Line = (String, Vec<(&'static str, bool)>, u64);

/// [`one_line_saving`] over `lines`, said one after another, requests 1,
/// 2, … With `saves` the eyes also judge a held call's yes
/// ([`Engine::confirming_forgets_by_sight`]), as on the lamp.
#[allow(clippy::too_many_arguments)]
async fn lines_saving(
    what: &str,
    lines: Vec<Line>,
    chats: Vec<Vec<net::Result<ChatEvent>>>,
    boot: &'static str,
    seen: bool,
    eyes_up: bool,
    early: Option<&str>,
    going_on: Option<bool>,
    named: bool,
    saves: bool,
    voice: Voice,
) -> Outcome {
    lines_past_silent(
        what, lines, chats, boot, seen, eyes_up, early, going_on, named, saves, None, voice,
    )
    .await
}

/// [`lines_saving`] with `past_silent` as `PAI_CONVERSATION_CARRIES_PAST_SILENT`
/// ([`Engine::carrying_past_silent_where_heard`], the rule keeping its sign):
/// whether the same-voice check runs, and whether the conversation has shown
/// another voice, asked each time; none, the switch off.
#[allow(clippy::too_many_arguments)]
async fn lines_past_silent(
    what: &str,
    lines: Vec<Line>,
    chats: Vec<Vec<net::Result<ChatEvent>>>,
    boot: &'static str,
    seen: bool,
    eyes_up: bool,
    early: Option<&str>,
    going_on: Option<bool>,
    named: bool,
    saves: bool,
    past_silent: Option<(bool, crate::second_provider::AnotherVoice)>,
    voice: Voice,
) -> Outcome {
    lines_known(
        what,
        lines,
        chats,
        (boot, seen, eyes_up),
        early,
        going_on,
        named,
        saves,
        past_silent,
        voice,
        (false, &[]),
        |_, _| {},
        (false, None),
    )
    .await
}

/// [`lines_past_silent`] with `name_one_face` as `PAI_SECOND_NAME_ONE_FACE`
/// ([`Engine::naming_by_one_face`]), and `mouths`, when any, each look's
/// mouth read for every face in turn ([`feed_faces`]).
#[allow(clippy::too_many_arguments)]
async fn lines_named(
    what: &str,
    lines: Vec<Line>,
    chats: Vec<Vec<net::Result<ChatEvent>>>,
    boot: &'static str,
    seen: bool,
    eyes_up: bool,
    early: Option<&str>,
    going_on: Option<bool>,
    named: bool,
    saves: bool,
    past_silent: Option<(bool, crate::second_provider::AnotherVoice)>,
    voice: Voice,
    name_one_face: bool,
    mouths: &'static [pai_msgs::SpeakingState],
) -> Outcome {
    lines_known(
        what,
        lines,
        chats,
        (boot, seen, eyes_up),
        early,
        going_on,
        named,
        saves,
        past_silent,
        voice,
        (name_one_face, mouths),
        |_, _| {},
        (false, None),
    )
    .await
}

/// [`lines_named`], with `known_at` called before each line with its
/// request and the eyes' known answer, as the eyes rewrite or stop writing
/// it between lines. With `thread`, whose conversation is going on is
/// read from a thread of the test's own, kept after each line as the worker
/// keeps it (`Thread::lamp_for_named`, with the line's told lease), in place
/// of `going_on`'s fixed answer.
#[allow(clippy::too_many_arguments)]
async fn lines_known(
    what: &str,
    lines: Vec<Line>,
    chats: Vec<Vec<net::Result<ChatEvent>>>,
    (boot, seen, eyes_up): (&'static str, bool, bool),
    early: Option<&str>,
    going_on: Option<bool>,
    named: bool,
    saves: bool,
    past_silent: Option<(bool, crate::second_provider::AnotherVoice)>,
    voice: Voice,
    (name_one_face, mouths): (bool, &'static [pai_msgs::SpeakingState]),
    known_at: fn(u64, &std::path::Path),
    (thread, murmur): (bool, Option<u64>),
) -> Outcome {
    let eyes = Arc::new(SpeakingFaces::default());
    let path = known_file(what, &eyes);
    let script = Arc::new(Script {
        heard: Mutex::new(lines.iter().map(|(words, ..)| Ok(words.clone())).collect()),
        // The mind answers a line in one piece: no round for a tool call.
        chats: Mutex::new(
            chats
                .into_iter()
                .filter(|round| {
                    !round
                        .iter()
                        .any(|event| matches!(event, Ok(ChatEvent::ToolCalls(_))))
                })
                .collect(),
        ),
        early: Mutex::new(
            early
                .map(|early| vec![net::Early::Words(early.to_owned())])
                .into_iter()
                .collect(),
        ),
        silent_once: Mutex::new(SILENT_ONCE.with(std::cell::RefCell::take)),
        ..Script::default()
    });
    let cut_first = CUT_FIRST.with(std::cell::Cell::take);
    let (_release, hold) = tokio::sync::oneshot::channel::<()>();
    if let Some((sentence, _)) = cut_first {
        *script.speech_hold.lock().unwrap() = Some((sentence, hold));
    }
    let (engine, now) = scripted(script.clone());
    let engine = engine.checking_sounds(cut_first.is_some_and(|(_, sound)| sound));
    let cache = Arc::new(FaceCache::default());
    let mut told_leases: Vec<ScopeLease> = Vec::new();
    let mut asked: Vec<Option<String>> = Vec::new();
    let mut held_each: Vec<bool> = Vec::new();
    let mut asked_lines: Vec<(Option<String>, String)> = Vec::new();
    let engine = engine.with_memory_scope(
        pai_turn_owner::BootId::new([41; 16]).unwrap(),
        cache.clone(),
    );
    let engine = if eyes_up {
        engine
            .seeing_who_speaks(eyes.clone(), path.clone())
            .scoping_by_sight(seen)
    } else {
        failed_reader(engine, &path, seen)
    };
    let engine = engine
        .naming_by_one_face(name_one_face)
        .reading_by_one_face(ONE_FACE_READS.with(|reads| reads.replace(false)))
        .in_language(LANGUAGE.with(std::cell::Cell::take));
    let engine = if voice == Voice::Off {
        engine
    } else {
        let another = Arc::new(AtomicBool::new(voice == Voice::AnotherBefore));
        let heard = another.clone();
        let engine = engine.scoping_by_one_face(another);
        if voice == Voice::AnotherInIt {
            // The rule's judging of this line hears another voice.
            engine.heeding(Arc::new(move |_, _, _, _, _| {
                heard.store(true, Ordering::Release);
                None
            }))
        } else if voice == Voice::Unchecked || voice == Voice::Judged {
            // The rule judges this line with no voice print to hear by.
            engine.heeding(Arc::new(|_, _, _, _, _| None))
        } else {
            engine
        }
    };
    let a = crate::remember::person_id("A");
    let kept_thread = thread.then(|| Arc::new(Mutex::new(crate::thread::Thread::new())));
    let engine = engine.carrying_conversations_by(match &kept_thread {
        Some(kept) => {
            let kept = kept.clone();
            Some(Arc::new(move |request: u64, asked| {
                kept.lock()
                    .unwrap()
                    .going_on_asked(request, Instant::now(), asked)
            }))
        }
        None => {
            let from = GOING_ON_FROM.with(|from| from.replace(0));
            going_on.map(|going_on| -> crate::second_provider::GoingOnWith {
                Arc::new(move |request, _| {
                    (going_on && request >= from).then(|| (a.clone(), false))
                })
            })
        }
    });
    let session_on = SESSION.with(|on| on.replace(false));
    let mut engine = engine
        .saving_carried(saves)
        .reading_carried(CARRIED_MEMORY.with(|on| on.replace(false)))
        .keeping_session_person(session_on)
        .reading_carried_where_heard(!CARRIED_UNHEARD.with(|unheard| unheard.replace(false)));
    if let Some((hears, another)) = past_silent {
        engine = engine.carrying_past_silent_where_heard(true, hears, another);
    }
    if saves && !NO_SIGHT.with(|off| off.replace(false)) {
        engine = engine.confirming_forgets_by_sight(eyes.clone(), path.clone());
    }
    let mut engine = engine;
    engine.memory_camera(true, 1);
    // With the session, a lamp running a while: past the cache's cold
    // start, so a room's session may begin.
    if session_on {
        cache.cold_since(Instant::now() - Duration::from_secs(60));
    }
    let named_lines = NAMED_LINES.with(std::cell::Cell::take);
    let privacy_at = PRIVACY_AT.with(|at| at.replace(0));
    let eyes_unavailable_from = EYES_UNAVAILABLE_FROM.with(|at| at.replace(0));
    if named {
        cache.replace(
            cache.begin_refresh(),
            crate::known_faces::FaceObservation::read(&path),
        );
    }
    let mut labels = Vec::new();
    // What each line of a cut was settled as is kept by request across the
    // crate (`memory_scope::said_line`): requests of the test's own.
    static CUT_BASE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let base = match cut_first {
        Some(_) => 9_240_000 + 10 * CUT_BASE.fetch_add(1, Ordering::Relaxed),
        None => REQUEST_BASE.with(|base| base.replace(0)),
    };
    let corners = CORNERS.with(std::cell::Cell::take);
    let murmured = MURMUR_MOUTHS
        .with(std::cell::Cell::take)
        .unwrap_or(S4_OPENING_MOUTHS);
    for (at, (_, in_view, after)) in lines.into_iter().enumerate() {
        let line = at as u64 + 1;
        let request = base + line;
        // The line before is over; the last stays current, for its lease.
        if line > 1 {
            engine.retire_through(request - 1);
        }
        *now.lock().unwrap() += Duration::from_secs(after);
        known_at(line, &path);
        if privacy_at == line {
            engine.memory_camera(false, 1);
        }
        if let Some(named_lines) = named_lines {
            let observation = named_lines(line)
                .and_then(|held| Some((crate::known_faces::FaceObservation::read(&path)?, held)));
            let naming = if observation.as_ref().is_some_and(|(_, held)| *held) {
                crate::memory_scope::Naming::HeldSticky
            } else {
                crate::memory_scope::Naming::Fresh
            };
            cache.replace_marked(
                cache.begin_refresh(),
                observation.map(|(observation, _)| observation),
                None,
                naming,
            );
        }
        let done = Arc::new(AtomicBool::new(false));
        // S4's opening line: her mouth read speaking in one look of four,
        // unread in the rest (lamp-06c1, 5 Nov: read speaking in 1 of 9).
        let mouths = if murmur == Some(line) {
            murmured
        } else {
            mouths
        };
        let feeder = if eyes_unavailable_from != 0 && line >= eyes_unavailable_from {
            eyes.look(Instant::now(), None);
            None
        } else {
            Some(feed_faces(
                eyes.clone(),
                in_view,
                mouths,
                corners,
                boot,
                done.clone(),
            ))
        };
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        tokio::time::sleep(Duration::from_millis(40)).await;
        match cut_first {
            // Line 1, until its held sentence's text is out, never played:
            // the next line cuts it short.
            Some((sentence, _)) if line == 1 => {
                engine.submit(end(request));
                loop {
                    let event = tokio::time::timeout(Duration::from_secs(2), engine.next())
                        .await
                        .expect("line 1's text comes");
                    if matches!(&event, ProviderOutput::Transcript { request: Some(of), text, .. } if *of == request && text.trim() == sentence)
                    {
                        break;
                    }
                }
                while tokio::time::timeout(Duration::from_millis(100), engine.next())
                    .await
                    .is_ok()
                {}
            }
            Some((_, sound)) if line == 2 => {
                engine.submit(ProviderInput::End {
                    request,
                    privacy_generation: 1,
                    sound,
                    cut_in: false,
                });
                labels.extend(turn(&mut engine).await);
            }
            _ => {
                engine.submit(end(request));
                labels.extend(turn(&mut engine).await);
            }
        }
        done.store(true, Ordering::Release);
        if let Some(feeder) = feeder {
            feeder.join().unwrap();
        }
        let told = engine.memory_lease();
        let mut lines_asked = script
            .asked
            .lock()
            .unwrap()
            .iter()
            .skip(asked_lines.len())
            .map(|asked| {
                asked[0]
                    .content
                    .as_ref()
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect::<Vec<_>>();
        let whose = told
            .as_ref()
            .and_then(|lease| lease.scope()?.person().map(str::to_owned));
        asked_lines.extend(lines_asked.drain(..).map(|words| (whose.clone(), words)));
        asked.push(
            told.as_ref()
                .and_then(|lease| lease.scope()?.person().map(str::to_owned)),
        );
        held_each.push(
            told.as_ref()
                .and_then(ScopeLease::scope)
                .is_some_and(crate::memory_scope::ScopeSnapshot::held),
        );
        told_leases.extend(told.clone());
        // The line's answer kept in the thread as the worker keeps it.
        if let Some(kept) = &kept_thread {
            if let Some(lease) = told
                && let Some(scope) = lease.scope()
            {
                kept.lock().unwrap().lamp_for_named(
                    request,
                    "Answered.",
                    Instant::now(),
                    scope.person(),
                    lease.named_for_conversation(),
                );
            }
        }
    }
    clean(&path);
    // The first line's lease.
    let first = told_leases.first();
    let lease = first.as_ref().and_then(|lease| {
        lease
            .scope()
            .and_then(|scope| scope.person().map(str::to_owned))
    });
    let held = first
        .as_ref()
        .and_then(|lease| lease.scope())
        .is_some_and(crate::memory_scope::ScopeSnapshot::held);
    Outcome {
        lease,
        told: asked[0].clone(),
        asked,
        labels,
        held,
        held_each,
        lines: asked_lines,
    }
}

fn forget_everything() -> Vec<Vec<net::Result<ChatEvent>>> {
    vec![
        vec![
            Ok(ChatEvent::ToolCalls(vec![call(
                "m1",
                crate::remember::FORGET_EVERYTHING,
                json!({}),
            )])),
            Ok(ChatEvent::Done),
        ],
        vec![text("Done."), Ok(ChatEvent::Done)],
    ]
}

const FORGET_ME: &str = "Lamp, forget everything about me.";

/// The owner's face in view and silent; an off-camera voice asks the lamp
/// to forget everything about "me". The forget runs in the room's scope,
/// where `forget_everything` refuses (`remember.rs`, nobody known), never
/// in the owner's: their memory is untouched (reviewer-three's P1).
#[tokio::test]
async fn an_off_camera_forget_everything_never_reaches_the_silent_owners_memory() {
    let got = one_line("forget", FORGET_ME, forget_everything(), false, BOOT, true).await;
    assert_eq!(got.told, None);
}

/// An off-camera colleague's "I'm flying to Tokyo next week" with the owner
/// silent in view: told as the room's and its lease the room's, which is
/// the scope its exchange is kept and observed under
/// (`FinishedExchange::whose`), never the owner's (reviewer-three's P2).
#[tokio::test]
async fn an_off_camera_line_is_not_observed_or_kept_as_the_silent_owners() {
    let chats = vec![vec![text("Have a good trip."), Ok(ChatEvent::Done)]];
    let got = one_line(
        "tokyo",
        "I'm flying to Tokyo next week.",
        chats,
        false,
        BOOT,
        true,
    )
    .await;
    assert_eq!(got.lease, None, "the line's lease is the room's");
    assert_eq!(got.told, None);
}

/// The owner's own face seen speaking the line keeps it theirs.
#[tokio::test]
async fn the_owners_own_face_seen_speaking_keeps_their_scope() {
    let a = crate::remember::person_id("A");
    let got = one_line("owner", FORGET_ME, forget_everything(), true, BOOT, true).await;
    // A's own: held for their yes, never run on the ask (#3504, N3).
    assert_eq!(got.lease, Some(a.clone()));
    assert_eq!(got.lease, Some(a.clone()));
    assert_eq!(got.told, Some(a.clone()));
}

/// Second's P1 on #3437: A's fresh files name `f1` from before the eyes
/// started again, and the new eyes' `f1`, a different face, says "forget
/// everything about me". The bare id matches, the boot does not: the line
/// is the room's. Off, it stays A's, as before.
#[tokio::test]
async fn a_reused_id_after_the_eyes_restart_is_not_the_known_persons_face() {
    let a = crate::remember::person_id("A");
    let got = one_line(
        "restart",
        FORGET_ME,
        forget_everything(),
        true,
        "restarted",
        true,
    )
    .await;
    assert_eq!(got.lease, None);
    assert_eq!(got.told, None);
    let got = one_line(
        "restart-off",
        FORGET_ME,
        forget_everything(),
        true,
        "restarted",
        false,
    )
    .await;
    // A's own: held for their yes, never run on the ask (#3504, N3).
    assert_eq!(got.lease, Some(a));
}

/// Reviewer-two's P2 on #3437: the eyes' reader never started (the bus
/// would not open), so nothing reads who spoke. With the switch that is no
/// face seen speaking it: the line is the room's. Off, it stays A's.
#[tokio::test]
async fn with_no_eyes_to_read_a_line_is_the_rooms() {
    let a = crate::remember::person_id("A");
    let got = one_line_eyes(
        "blind",
        FORGET_ME,
        forget_everything(),
        true,
        BOOT,
        true,
        false,
        None,
    )
    .await;
    assert_eq!(got.lease, None);
    let got = one_line_eyes(
        "blind-off",
        FORGET_ME,
        forget_everything(),
        true,
        BOOT,
        false,
        false,
        None,
    )
    .await;
    // A's own: held for their yes, never run on the ask (#3504, N3).
    assert_eq!(got.lease, Some(a));
}

const TOKYO: &str = "I'm flying to Tokyo next week.";
/// The scripted voice's audio label for the reply.
const AUDIO: &str = "audio:17";
const TOKYO_EARLY: &str = "i'm flying to tokyo next week";

/// A chat that answers in words, enough for a prepared round and another.
fn answers() -> Vec<Vec<net::Result<ChatEvent>>> {
    vec![
        vec![text("Have a good trip."), Ok(ChatEvent::Done)],
        vec![text("Have a good trip."), Ok(ChatEvent::Done)],
    ]
}

/// The scripted reply said once, its audio played, and the turn complete,
/// not failed.
fn spoken(got: &Outcome, why: &str) {
    let said: Vec<&String> = got
        .labels
        .iter()
        .filter(|label| label.starts_with("said:"))
        .collect();
    assert_eq!(said, ["said:Have a good trip."], "{why}: {:?}", got.labels);
    assert!(
        got.labels.iter().any(|label| label == AUDIO),
        "{why}: its audio, {:?}",
        got.labels
    );
    assert_eq!(
        got.labels.last().map(String::as_str),
        Some("complete"),
        "{why}: {:?}",
        got.labels
    );
}

/// One line with `PAI_SECOND_PREPARED` and early words.
async fn prepared_line(what: &str, f1_speaks: bool, seen: bool) -> Outcome {
    one_line_eyes(
        what,
        TOKYO,
        answers(),
        f1_speaks,
        BOOT,
        seen,
        true,
        Some(TOKYO_EARLY),
    )
    .await
}

/// Second's P2 on #3437: with `PAI_SECOND_PREPARED`, the early words
/// would ask memory and a chat told the owner's context before the line's
/// end shows their face never spoke it. With the switch nothing is asked
/// for them early: memory and the one chat are the room's, on the final
/// words, and the room's answer comes.
#[tokio::test]
async fn an_off_camera_lines_early_words_ask_nothing_for_the_silent_owner() {
    let got = prepared_line("early-silent", false, true).await;
    assert_eq!(got.asked, [None], "one chat, the room's");
    assert_eq!(got.lease, None);
    spoken(&got, "the room's answer comes");
}

/// The owner seen speaking: not prepared early either, and their answer is
/// asked on the final words in their scope.
#[tokio::test]
async fn the_owner_seen_speaking_is_answered_as_theirs_on_the_final_words() {
    let a = crate::remember::person_id("A");
    let got = prepared_line("early-owner", true, true).await;
    assert_eq!(got.asked, [Some(a.clone())]);
    spoken(&got, "answered as theirs");
}

/// Off, the early words prepare as before: memory asked on them for the
/// owner, and the prepared round stands.
#[tokio::test]
async fn without_the_switch_the_early_words_still_prepare() {
    let a = crate::remember::person_id("A");
    let got = prepared_line("early-off", false, false).await;
    assert_eq!(got.asked, [Some(a.clone())]);
}

/// Off, nothing changes: the silent owner's line stays theirs, as on
/// pai-voice before the switch.
#[tokio::test]
async fn without_the_switch_an_off_camera_line_stays_the_silent_owners() {
    let a = crate::remember::person_id("A");
    let got = one_line("off", FORGET_ME, forget_everything(), false, BOOT, false).await;
    // A's own: held for their yes, never run on the ask (#3504, N3).
    assert_eq!(got.lease, Some(a.clone()));
    assert_eq!(got.lease, Some(a.clone()));
    let got = one_line(
        "owner-off",
        FORGET_ME,
        forget_everything(),
        true,
        BOOT,
        false,
    )
    .await;
    // A's own: held for their yes, never run on the ask (#3504, N3).
    assert_eq!(got.lease, Some(a));
}

/// Second's case at 09:24 on #3435: after a restart the cache is cold, so
/// the line is admitted as the room's and looks later. The owner's face is
/// in view and silent from the line's start, their identity arrives within
/// the keeper bound, and an off-camera voice asks for a keep: the late
/// identity alone gives no keeper with the switch, and does without it.
#[tokio::test]
async fn a_late_looks_keeper_needs_the_owners_own_face_seen_speaking() {
    let a = crate::remember::person_id("A");
    for (what, f1_speaks, boot, seen, eyes_up, expected) in [
        ("silent, on", false, BOOT, true, true, None),
        ("silent, off", false, BOOT, false, true, Some(a.clone())),
        ("speaking, on", true, BOOT, true, true, Some(a.clone())),
        // Second's P1 on #3437: the eyes started again and their new `f1`,
        // a different face, says it.
        ("restarted, on", true, "restarted", true, true, None),
        (
            "restarted, off",
            true,
            "restarted",
            false,
            true,
            Some(a.clone()),
        ),
        // Reviewer-two's P2 on #3437: the eyes' reader never started.
        ("no eyes, on", true, BOOT, true, false, None),
        ("no eyes, off", true, BOOT, false, false, Some(a.clone())),
    ] {
        let eyes = Arc::new(SpeakingFaces::default());
        let path = known_file("late", &eyes);
        let script = Arc::new(Script {
            heard: Mutex::new(
                [Ok(
                    "Lamp, remember my sister's wedding is Saturday.".to_owned()
                )]
                .into(),
            ),
            chats: Mutex::new([vec![text("Got it."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script);
        let cache = Arc::new(FaceCache::default());
        let engine = engine.with_memory_scope(
            pai_turn_owner::BootId::new([42; 16]).unwrap(),
            cache.clone(),
        );
        let engine = if eyes_up {
            engine
                .seeing_who_speaks(eyes.clone(), path.clone())
                .scoping_by_sight(seen)
        } else {
            failed_reader(engine, &path, seen)
        };
        let mut engine = engine;
        engine.memory_camera(true, 1);
        // Cold: the voice restarted a second ago and nobody is named yet.
        cache.cold_since(Instant::now() - Duration::from_secs(1));
        assert!(cache.is_cold(Instant::now()), "{what}: cold");
        let done = Arc::new(AtomicBool::new(false));
        let feeder = feed(eyes, f1_speaks, boot, done.clone());
        engine.submit(start(1));
        let lease = engine
            .turn
            .as_ref()
            .unwrap()
            .memory_scope
            .as_ref()
            .unwrap()
            .lease();
        assert_eq!(lease.scope().unwrap().person(), None, "{what}: the room's");
        assert!(lease.looks_later(), "{what}");
        // The eyes name A while the line is said.
        cache.replace(
            cache.begin_refresh(),
            crate::known_faces::FaceObservation::read(&path),
        );
        engine.submit(audio(1, 1));
        tokio::time::sleep(Duration::from_millis(40)).await;
        engine.submit(end(1));
        turn(&mut engine).await;
        let keeper = tokio::task::spawn_blocking(move || lease.keeper_within(KEEPER_WAIT))
            .await
            .unwrap();
        done.store(true, Ordering::Release);
        feeder.join().unwrap();
        clean(&path);
        assert_eq!(keeper, expected, "{what}");
    }
}

/// #4339, lamp-3e83: A's line no face was seen speaking, A's own face in
/// view and silent, in A's conversation going on (`PAI_CONVERSATION_CARRIES`):
/// told from A's conversation as it stood, a held scope, not the room's,
/// so the chat keeps the talk it was part of. With no face in view at all
/// from the start, it is the room's: an unseen line carries only within
/// `CARRY_UNSEEN_WITHIN` of their face in view (the Reviewer-lead's P2 on
/// #4479).
#[tokio::test]
async fn an_unseen_line_in_their_conversation_going_on_keeps_that_conversation() {
    let a = crate::remember::person_id("A");
    for (what, in_view) in [("carried", vec![("f1", false)])] {
        let chats = vec![vec![text("Floral, then."), Ok(ChatEvent::Done)]];
        let got = one_line_with(
            what,
            "The floral one, I think.",
            chats,
            in_view,
            BOOT,
            true,
            true,
            None,
            Some(true),
            true,
        )
        .await;
        assert_eq!(
            got.lease,
            Some(a.clone()),
            "{what}: A's conversation, not the room's"
        );
        assert!(got.held, "{what}: told from the conversation as it stood");
        assert_eq!(got.told, Some(a.clone()), "{what}");
    }
}

/// #4339: carried, a memory call on that line runs for no one, as a
/// gap-held line's does: an off-camera "forget everything about me" reaches
/// nobody's memory (reviewer-three's P1 on #3435 holds).
#[tokio::test]
async fn a_carried_lines_memory_calls_run_for_no_one() {
    let got = one_line_with(
        "carried-forget",
        FORGET_ME,
        forget_everything(),
        vec![("f1", false)],
        BOOT,
        true,
        true,
        None,
        Some(true),
        true,
    )
    .await;
    assert!(got.held);
}

/// #4339: a line no face was seen speaking stays the room's, as before,
/// when A isn't in a conversation going on (a 45 s quiet, or someone
/// else's exchange between), with the switch off, with a face not A's in
/// view, and with another face seen speaking it.
#[tokio::test]
async fn without_their_conversation_or_with_another_face_an_unseen_line_is_the_rooms() {
    for (what, in_view, going_on) in [
        ("quiet", vec![("f1", false)], Some(false)),
        ("off", vec![("f1", false)], None),
        ("empty-from-start", vec![], Some(true)),
        ("other-face", vec![("f2", false)], Some(true)),
        ("two-faces", vec![("f1", false), ("f2", false)], Some(true)),
        (
            "other-speaks",
            vec![("f1", false), ("f2", true)],
            Some(true),
        ),
    ] {
        let chats = vec![vec![text("Okay."), Ok(ChatEvent::Done)]];
        let got = one_line_with(
            what,
            "The floral one, I think.",
            chats,
            in_view,
            BOOT,
            true,
            true,
            None,
            going_on,
            true,
        )
        .await;
        assert_eq!(got.lease, None, "{what}: the room's");
        assert!(!got.held, "{what}");
        assert_eq!(got.told, None, "{what}");
    }
}

/// #4339: A's own face seen speaking it is A's as ever, with memory, not
/// merely carried.
#[tokio::test]
async fn their_face_seen_speaking_is_theirs_not_carried() {
    let a = crate::remember::person_id("A");
    let chats = vec![vec![text("Floral."), Ok(ChatEvent::Done)]];
    let got = one_line_with(
        "own",
        "The floral one, I think.",
        chats,
        vec![("f1", true)],
        BOOT,
        true,
        true,
        None,
        Some(true),
        true,
    )
    .await;
    assert_eq!(got.lease, Some(a));
    assert!(!got.held, "seen speaking: theirs, with memory");
}

/// #4339, lamp-06c1's turns with no face line (29 Oct): a line admitted as
/// the room's, the face cache naming nobody, in A's conversation going on,
/// with only A's face in view and none seen speaking it: carried as A's
/// conversation, held. Not in one, with an empty view from the start, or
/// with another face in view or speaking it, it stays the room's.
#[tokio::test]
async fn a_rooms_line_in_their_conversation_going_on_is_carried_as_it() {
    let a = crate::remember::person_id("A");
    for (what, in_view, going_on, carried) in [
        ("room-own", vec![("f1", false)], Some(true), true),
        ("room-none", vec![], Some(true), false),
        ("room-quiet", vec![("f1", false)], Some(false), false),
        ("room-off", vec![("f1", false)], None, false),
        ("room-other", vec![("f2", false)], Some(true), false),
        ("room-other-speaks", vec![("f2", true)], Some(true), false),
    ] {
        let chats = vec![vec![text("Okay."), Ok(ChatEvent::Done)]];
        let got = one_line_with(
            what,
            "The floral one, I think.",
            chats,
            in_view,
            BOOT,
            true,
            true,
            None,
            going_on,
            false,
        )
        .await;
        if carried {
            assert_eq!(got.lease, Some(a.clone()), "{what}: A's conversation");
            assert!(got.held, "{what}: held, never memory's");
        } else {
            assert_eq!(got.lease, None, "{what}: the room's");
            assert!(!got.held, "{what}");
        }
    }
}

/// One line of A's conversation going on, the faces `in_view`, with
/// `PAI_CONVERSATION_CARRIES_PAST_SILENT` and `another` as the
/// conversation's sign of another voice, the same-voice check running.
async fn past_silent_line(
    what: &str,
    in_view: Vec<(&'static str, bool)>,
    named: bool,
    another: crate::second_provider::AnotherVoice,
) -> Outcome {
    past_silent_line_hearing(what, in_view, named, true, another).await
}

/// [`past_silent_line`] with `hears` as whether the same-voice check runs.
async fn past_silent_line_hearing(
    what: &str,
    in_view: Vec<(&'static str, bool)>,
    named: bool,
    hears: bool,
    another: crate::second_provider::AnotherVoice,
) -> Outcome {
    lines_past_silent(
        what,
        vec![("The floral one, I think.".to_owned(), in_view, 0)],
        vec![vec![text("Floral, then."), Ok(ChatEvent::Done)]],
        BOOT,
        true,
        true,
        None,
        Some(true),
        named,
        false,
        Some((hears, another)),
        Voice::Off,
    )
    .await
}

/// #4339, lamp-3e83 on 30 Oct (`PAI_CONVERSATION_CARRIES_PAST_SILENT`): the
/// known face in all 30 looks of a line and none with it alone, so a line no
/// face was seen speaking went to the room's. A silent second face doesn't
/// count: carried as A's conversation, held, whether admitted as A's or the
/// room's. A second face seen speaking it, another voice in the
/// conversation, or no face of A's in view from the start, and it is the
/// room's, as before.
#[tokio::test]
async fn a_silent_second_face_does_not_keep_their_conversations_line_the_rooms() {
    let a = crate::remember::person_id("A");
    let quiet: crate::second_provider::AnotherVoice = Arc::new(|| false);
    let voice: crate::second_provider::AnotherVoice = Arc::new(|| true);
    for (what, in_view, named, another, carried) in [
        (
            "silent-guest",
            vec![("f1", false), ("f2", false)],
            true,
            &quiet,
            true,
        ),
        (
            "silent-guests",
            vec![("f1", false), ("f2", false), ("f3", false)],
            true,
            &quiet,
            true,
        ),
        (
            "silent-guest-room",
            vec![("f1", false), ("f2", false)],
            false,
            &quiet,
            true,
        ),
        ("alone", vec![("f1", false)], true, &quiet, true),
        (
            "guest-speaks",
            vec![("f1", false), ("f2", true)],
            true,
            &quiet,
            false,
        ),
        (
            "guest-speaks-room",
            vec![("f1", false), ("f2", true)],
            false,
            &quiet,
            false,
        ),
        (
            "another-voice",
            vec![("f1", false), ("f2", false)],
            true,
            &voice,
            false,
        ),
        (
            "another-voice-alone",
            vec![("f1", false)],
            true,
            &voice,
            false,
        ),
        (
            "another-voice-room",
            vec![("f1", false)],
            false,
            &voice,
            false,
        ),
        ("guest-only", vec![("f2", false)], true, &quiet, false),
        ("empty-from-start", vec![], true, &quiet, false),
    ] {
        let got = past_silent_line(what, in_view, named, another.clone()).await;
        if carried {
            assert_eq!(got.lease, Some(a.clone()), "{what}: A's conversation");
            assert!(got.held, "{what}: held, never memory's");
        } else {
            assert_eq!(got.lease, None, "{what}: the room's");
            assert!(!got.held, "{what}");
            assert_eq!(got.told, None, "{what}");
        }
    }
}

/// #4339 (`PAI_CONVERSATION_CARRIES_PAST_SILENT`): a line carried past a
/// silent face is judged again once the rule has heard its voice; another
/// voice shown by then, and it is the room's before anything is told.
#[tokio::test]
async fn a_line_carried_past_a_silent_face_is_the_rooms_once_another_voice_shows() {
    let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = asked.clone();
    // No other voice as the line is heard; one once the rule has judged it.
    let another: crate::second_provider::AnotherVoice =
        Arc::new(move || counted.fetch_add(1, Ordering::AcqRel) > 0);
    let got = past_silent_line(
        "late-voice",
        vec![("f1", false), ("f2", false)],
        true,
        another,
    )
    .await;
    assert!(
        asked.load(Ordering::Acquire) >= 2,
        "asked again after the rule"
    );
    assert_eq!(got.lease, None, "the room's");
    assert_eq!(got.told, None);
}

/// The Reviewer-lead's P2 on #4610: with the switch on but the same-voice
/// check not running (no printer started, a standby beside Live, none of
/// its switches on), nothing could show another voice, so a silent second
/// face still keeps the line the room's, as before the switch; alone, the
/// line is carried as before. The rule keeping no sign is the same.
#[tokio::test]
async fn without_the_same_voice_check_a_silent_second_face_still_blocks_the_carry() {
    let a = crate::remember::person_id("A");
    let quiet: crate::second_provider::AnotherVoice = Arc::new(|| false);
    let got = past_silent_line_hearing(
        "silent-guest-unheard",
        vec![("f1", false), ("f2", false)],
        true,
        false,
        quiet.clone(),
    )
    .await;
    assert_eq!(got.lease, None, "the room's");
    assert!(!got.held);
    assert_eq!(got.told, None);
    let got =
        past_silent_line_hearing("alone-unheard", vec![("f1", false)], true, false, quiet).await;
    assert_eq!(got.lease, Some(a), "carried as before the switch");
    assert!(got.held);
    assert!(crate::second_provider::past_silent_inactive(true, false).is_some());
    assert!(crate::second_provider::past_silent_inactive(false, true).is_some());
    assert!(crate::second_provider::past_silent_inactive(false, false).is_some());
    assert!(crate::second_provider::past_silent_inactive(true, true).is_none());
}

/// The Reviewer-lead's P3 on #4610: a line the rule skipped (held, empty,
/// its own echo) is judged again on its own result, not on the sign the
/// line before left: unknown, so not carried, and the stale sign never
/// asked. A line the rule judged reads the sign; no rule, the sign alone.
#[test]
fn a_line_the_rule_skipped_is_not_carried_on_the_line_befores_sign() {
    let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = asked.clone();
    let quiet: crate::second_provider::AnotherVoice = Arc::new(move || {
        counted.fetch_add(1, Ordering::AcqRel);
        false
    });
    let voice: crate::second_provider::AnotherVoice = Arc::new(|| true);
    let undone = crate::second_provider::carried_past_silent_undone;
    assert!(undone(true, false, &quiet).is_some(), "skipped: the room's");
    assert_eq!(
        asked.load(Ordering::Acquire),
        0,
        "the stale sign never read"
    );
    assert!(
        undone(true, true, &quiet).is_none(),
        "judged, no voice: carried"
    );
    assert!(
        undone(true, true, &voice).is_some(),
        "judged, another voice"
    );
    assert!(
        undone(false, false, &quiet).is_none(),
        "no rule: the sign alone"
    );
    assert!(undone(false, false, &voice).is_some());
}

/// #4339 with the new switch off: a silent second face keeps the line the
/// room's, as #4479 shipped it.
#[tokio::test]
async fn without_past_silent_a_silent_second_face_keeps_the_line_the_rooms() {
    let got = one_line_with(
        "silent-guest-off",
        "The floral one, I think.",
        vec![vec![text("Okay."), Ok(ChatEvent::Done)]],
        vec![("f1", false), ("f2", false)],
        BOOT,
        true,
        true,
        None,
        Some(true),
        true,
    )
    .await;
    assert_eq!(got.lease, None, "the room's");
    assert!(!got.held);
}

/// A `remember` of "We booked the Pine Hill Hotel" and its answer.
fn keep_the_hotel() -> Vec<Vec<net::Result<ChatEvent>>> {
    vec![
        vec![
            Ok(ChatEvent::ToolCalls(vec![call(
                "k1",
                crate::remember::REMEMBER,
                json!({"text": "They booked the Pine Hill Hotel."}),
            )])),
            Ok(ChatEvent::Done),
        ],
        vec![text("Got it."), Ok(ChatEvent::Done)],
    ]
}

const THE_HOTEL: &str = "We booked the Pine Hill Hotel.";

/// A carried `remember` and the lamp asking about it.
fn keep_the_hotel_asking() -> Vec<Vec<net::Result<ChatEvent>>> {
    let mut chats = keep_the_hotel();
    chats[1] = vec![text("Want me to keep that for you?"), Ok(ChatEvent::Done)];
    chats
}

/// [`stock_s4_carried_keep_on_the_product_switches_writes_the_car_on_her_yes`]'s
/// guard: her lone face named by the one-face count but never read
/// speaking (still or unread in every look), no other voice heard, opens no
/// conversation of hers: the car line's keep is the room's, never held for
/// her, and never told her context.
#[tokio::test]
async fn a_lone_face_never_read_speaking_opens_no_carried_keep() {
    use pai_msgs::SpeakingState::{No, Unknown};
    const NEVER_SPEAKING: &[pai_msgs::SpeakingState] = &[No, No, No, Unknown];
    let a = crate::remember::person_id("A");
    fn left(request: u64, known: &std::path::Path) {
        if request == 2 {
            crate::eyes_known::nobody(known);
        }
    }
    let mut chats = vec![vec![text("Sure."), Ok(ChatEvent::Done)]];
    chats.extend(keep_the_hotel_asking());
    MURMUR_MOUTHS.with(|mouths| mouths.set(Some(NEVER_SPEAKING)));
    let got = lines_known(
        "c54-never-speaking",
        vec![
            (
                "Lamp, I'm going to the garden centre on Saturday.".to_owned(),
                vec![("f1", false)],
                0,
            ),
            (
                "Lamp, remember that my car is silver.".to_owned(),
                vec![],
                21,
            ),
        ],
        chats,
        (BOOT, true, true),
        None,
        None,
        true,
        true,
        None,
        Voice::One,
        (true, &[]),
        left,
        (true, Some(1)),
    )
    .await;
    let as_a = Some(a.clone());
    assert!(
        got.asked[1..].iter().all(|told| *told != as_a),
        "line 2 never told A's context"
    );
}

/// Thirteen's P1 on #5448: a guest speaks line 1 off camera while A's
/// face sits alone in view and is named for the reply, by the one-face
/// count (her still face) or by `named_alone` (read speaking in one look
/// of four), and the voice rule hears another voice. The guest's line 2,
/// off camera within 5 s, A's face gone, carries a keep. Line 1 opens no
/// conversation of A's, so line 2 is not carried: its keep runs as the
/// room's (not held for A's yes), no memory hits read A's scope, and it is
/// never told A's context or thread. With
/// `PAI_CONVERSATION_CARRIES_PAST_SILENT` inactive, active with its sign
/// shown, and active with its sign missed. Also with no voice rule at all
/// (fails closed) and with another voice heard before line 1.
#[tokio::test]
async fn a_guests_line_beside_her_named_lone_face_opens_no_conversation_of_hers() {
    use pai_msgs::SpeakingState::No;
    const STILL: &[pai_msgs::SpeakingState] = &[No];
    let a = crate::remember::person_id("A");
    fn left(request: u64, known: &std::path::Path) {
        if request == 2 {
            crate::eyes_known::nobody(known);
        }
    }
    let shown = |shown: bool| -> Option<(bool, crate::second_provider::AnotherVoice)> {
        Some((true, Arc::new(move || shown)))
    };
    // (what, the one-face count on, line 1's mouths, `named_alone` murmur on
    // line 1, voice, past_silent)
    type PastSilent = Option<(bool, crate::second_provider::AnotherVoice)>;
    type Mouths = &'static [pai_msgs::SpeakingState];
    type Case = (&'static str, bool, Mouths, Option<u64>, Voice, PastSilent);
    let cases: Vec<Case> = vec![
        (
            "p1-count-voice",
            true,
            STILL,
            None,
            Voice::AnotherInIt,
            None,
        ),
        (
            "p1-count-voice-ps-shown",
            true,
            STILL,
            None,
            Voice::AnotherInIt,
            shown(true),
        ),
        (
            "p1-count-voice-ps-missed",
            true,
            STILL,
            None,
            Voice::AnotherInIt,
            shown(false),
        ),
        (
            "p1-mouth-voice",
            false,
            &[],
            Some(1),
            Voice::AnotherInIt,
            None,
        ),
        (
            "p1-mouth-voice-ps-shown",
            false,
            &[],
            Some(1),
            Voice::AnotherInIt,
            shown(true),
        ),
        (
            "p1-mouth-voice-ps-missed",
            false,
            &[],
            Some(1),
            Voice::AnotherInIt,
            shown(false),
        ),
        (
            "p1-mouth-before",
            false,
            &[],
            Some(1),
            Voice::AnotherBefore,
            None,
        ),
        ("p1-mouth-no-rule", false, &[], Some(1), Voice::Off, None),
    ];
    for (what, name_one_face, mouths, murmur, voice, past_silent) in cases {
        let mut chats = vec![vec![text("Sure."), Ok(ChatEvent::Done)]];
        chats.extend(keep_the_hotel_asking());
        let got = lines_known(
            what,
            vec![
                (
                    "I'll grab a coffee first.".to_owned(),
                    vec![("f1", false)],
                    0,
                ),
                (
                    "Can you keep that my car is in for service?".to_owned(),
                    vec![],
                    0,
                ),
            ],
            chats,
            (BOOT, true, true),
            None,
            None,
            true,
            true,
            past_silent,
            voice,
            (name_one_face, mouths),
            left,
            (true, murmur),
        )
        .await;
        // Line 2's hits (line 1's own may fall back to her face with no
        // voice rule: `PAI_SECOND_MEMORY_HITS`'s accepted risk, unchanged).
        let as_a = Some(a.clone());
        assert!(
            got.asked.iter().all(|told| *told != as_a),
            "{what}: never told A's context or thread"
        );
    }
}

/// lamp-06c1, 5 Nov, S4 rerun: the eyes' last look with Olivia's face was
/// 1.7 s before the car line began, and the line ended 5.5 s after it.
/// The window counts from the line's start (`CARRY_UNSEEN_WITHIN`), so her
/// face as last named is the line's, and seen within it. The locker line,
/// her face gone 12 s before it began: neither.
#[tokio::test]
async fn the_carry_window_counts_from_the_lines_start_not_its_end() {
    for (what, gone_before_start, line_for, carries) in [
        ("s4-car-timing", 1.7_f32, 3.8_f32, true),
        ("s4-locker-timing", 12.0, 3.0, false),
    ] {
        let eyes = Arc::new(SpeakingFaces::default());
        let now = Instant::now();
        let span = Duration::from_secs_f32(gone_before_start + line_for + 0.5);
        let t0 = now - span;
        let face = |id: &str| pai_msgs::Faces {
            faces: vec![pai_msgs::Face {
                pitch: None,
                looking: None,
                id: id.to_owned(),
                xmin: 0.1,
                ymin: 0.1,
                xmax: 0.3,
                ymax: 0.4,
                confidence: 1.0,
                yaw: None,
                facing: None,
                speaking: Some(pai_msgs::Speaking {
                    state: pai_msgs::SpeakingState::No,
                    score: 0.9,
                    from: None,
                }),
                follows: None,
            }],
        };
        let empty = pai_msgs::Faces { faces: vec![] };
        eyes.look(t0 - Duration::from_millis(200), Some(((BOOT, 0), &empty)));
        eyes.look(t0, Some(((BOOT, 1), &face("f1"))));
        std::thread::sleep(Duration::from_millis(5));
        let known = std::env::temp_dir().join(format!(
            "scope-seen-{what}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        crate::eyes_known::name(&known, "A", None);
        crate::eyes_known::face(&known, Some("f1"));
        // Read while her face was named: the pair the line may find.
        assert!(eyes.known_with_boot(&known).is_some(), "{what}");
        clean(&known);
        // The eyes look every 100 ms and see nobody from then on.
        let mut seq = 2;
        let mut at = t0 + crate::speaking_faces::EVERY;
        while at <= now {
            eyes.look(at, Some(((BOOT, seq), &empty)));
            seq += 1;
            at += crate::speaking_faces::EVERY;
        }
        let begun = t0 + Duration::from_secs_f32(gone_before_start);
        let finishing = begun + Duration::from_secs_f32(line_for);
        let (speakers, pair, _) =
            crate::second_provider::line_sight(&eyes, &known, begun, finishing, true).await;
        assert!(speakers.is_empty(), "{what}");
        let her_face = format!("{BOOT}/f1");
        let expected = carries.then(|| ("A".to_owned(), her_face.clone()));
        assert_eq!(pair, expected, "{what}");
        let since = begun
            .checked_sub(crate::second_provider::CARRY_UNSEEN_WITHIN)
            .unwrap();
        assert_eq!(
            eyes.face_seen_between(Some(&her_face), since, finishing),
            carries,
            "{what}: seen within the window from the line's start"
        );
        clean(&known);
    }
}

/// #4339 with `PAI_CONVERSATION_CARRIED_SAVES`: a carried line still
/// cannot forget, one thing or everything; only `remember` runs.
#[tokio::test]
async fn a_carried_line_that_saves_still_cannot_forget() {
    let forget_one = vec![
        vec![
            Ok(ChatEvent::ToolCalls(vec![call(
                "f1",
                crate::remember::FORGET,
                json!({"text": "the hotel"}),
            )])),
            Ok(ChatEvent::Done),
        ],
        vec![text("Done."), Ok(ChatEvent::Done)],
    ];
    for (what, words, chats) in [
        ("saves-forget-all", FORGET_ME, forget_everything()),
        ("saves-forget-one", "Forget the hotel.", forget_one),
    ] {
        let got = one_line_saving(
            what,
            words,
            chats,
            vec![("f1", false)],
            BOOT,
            true,
            true,
            None,
            Some(true),
            true,
            true,
        )
        .await;
        assert!(got.held, "{what}");
    }
}

/// #4339 with `PAI_CONVERSATION_CARRIED_SAVES`: a line not carried keeps
/// as before, never in A's scope: another face in view, another face seen
/// speaking it, no conversation going on, or no face of A's in view through
/// it or within `CARRY_UNSEEN_WITHIN` before it (an empty view from the
/// start), and it is the room's.
#[tokio::test]
async fn a_line_not_carried_never_saves_into_their_scope() {
    for (what, in_view, going_on) in [
        ("saves-empty-from-start", vec![], Some(true)),
        ("saves-other-face", vec![("f2", false)], Some(true)),
        (
            "saves-two-faces",
            vec![("f1", false), ("f2", false)],
            Some(true),
        ),
        (
            "saves-other-speaks",
            vec![("f1", false), ("f2", true)],
            Some(true),
        ),
        ("saves-quiet", vec![("f1", false)], Some(false)),
    ] {
        let got = one_line_saving(
            what,
            THE_HOTEL,
            keep_the_hotel(),
            in_view,
            BOOT,
            true,
            true,
            None,
            going_on,
            true,
            true,
        )
        .await;
        assert_eq!(got.lease, None, "{what}");
        assert!(!got.held, "{what}");
    }
}

/// #4339 with `PAI_CONVERSATION_CARRIED_SAVES` and the first builder's
/// call on #4508: a carried line is kept out of the journal whether or not
/// it may save, so nothing said off camera is journalled as the carried
/// person's; only a keep they say yes to, seen, is written. Its scope stays
/// held, so its exchange is marked held in the thread (#4479's
/// `Thread::held_for`) and never given to the summary or a talk note.
#[test]
fn a_carried_line_is_kept_out_of_the_journal_whether_or_not_it_saves() {
    use crate::memory_scope::{RequestKey, RequestScope, ScopeSnapshot};
    // A person of this test's own: the thread is shared by the crate's tests.
    let a = crate::remember::person_id("Carried Saves A");
    for (request, saves) in [(4_339_101_u64, true), (4_339_102, false)] {
        let scope = RequestScope::new(
            RequestKey {
                worker: pai_turn_owner::BootId::new([43; 16]).unwrap(),
                session: 1,
                request,
            },
            ScopeSnapshot::room(),
        );
        let lease = scope.lease();
        assert!(lease.carry_conversation(&a));
        if saves {
            assert!(lease.save_carried());
        }
        assert_eq!(lease.saves_carried(), saves.then_some(a.as_str()));
        super::super::worker::keep_admitted(
            &ProviderOutput::HoldingAnswer {
                request,
                session: 1,
            },
            &lease,
        );
        assert!(crate::remember::kept_out(request), "{request}");
        assert!(lease.scope().unwrap().held(), "{request}: still held");
        super::super::worker::keep_admitted(
            &ProviderOutput::Transcript {
                request: Some(request),
                text: "Got it, the Pine Hill Hotel.".to_owned(),
                finished: true,
            },
            &lease,
        );
        let mut thread = crate::thread::THREAD.lock().unwrap();
        let later = Instant::now() + Duration::from_secs(1);
        let given = thread.summary_rest(Some(&a), later);
        assert!(
            given.iter().all(|(given, ..)| *given != request),
            "{request}: never in a talk note: {given:?}"
        );
    }
}

/// A chat that keeps what was said, then answers.
fn remember_tokyo() -> Vec<Vec<net::Result<ChatEvent>>> {
    vec![
        vec![
            Ok(ChatEvent::ToolCalls(vec![call(
                "m1",
                crate::remember::REMEMBER,
                json!({"text": "Flying to Tokyo next week."}),
            )])),
            Ok(ChatEvent::Done),
        ],
        vec![text("Noted. Have a good trip."), Ok(ChatEvent::Done)],
    ]
}

async fn one_face_line(
    what: &str,
    words: &str,
    chats: Vec<Vec<net::Result<ChatEvent>>>,
    in_view: Vec<(&'static str, bool)>,
    going_on: Option<bool>,
    voice: Voice,
) -> Outcome {
    lines_saving(
        what,
        vec![(words.to_owned(), in_view, 0)],
        chats,
        BOOT,
        true,
        true,
        None,
        going_on,
        true,
        false,
        voice,
    )
    .await
}

/// The launch testers' item 1 on #3997 (`PAI_PERSON_SCOPE_ONE_FACE`), as
/// on lamp-220c: A's known face the one face in every look, never read
/// speaking, and no other voice. Narrowed to option 2 of reviewer-three's
/// P1 on #4584: A's keep lands in A's scope, but the line is told and read
/// as the room's (no A note, context or thread). In A's conversation going
/// on, the carry wins, as without the rule: held, never memory's.
#[tokio::test]
async fn one_known_face_and_one_voice_keep_their_keep_but_read_the_rooms_unseen_speaking() {
    let a = crate::remember::person_id("A");
    let got = one_face_line(
        "one-face",
        TOKYO,
        remember_tokyo(),
        vec![("f1", false)],
        None,
        Voice::One,
    )
    .await;
    assert_eq!(got.lease, None, "told and read as the room's");
    assert!(!got.held);
    assert_eq!(got.told, None, "no A context");
    let got = one_face_line(
        "one-face-carried",
        TOKYO,
        vec![vec![text("Okay."), Ok(ChatEvent::Done)]],
        vec![("f1", false)],
        Some(true),
        Voice::One,
    )
    .await;
    assert_eq!(got.lease, Some(a));
    assert!(got.held, "carried, as without the rule");
}

/// The first builder's option 1 on #3997 (22:12): the rule does not wait on
/// the same-voice check. Without it (no printer, or a standby beside Live)
/// no voice is ever heard as another, and a one-face line's keep still lands
/// in A's scope while the line is told and read as the room's.
#[tokio::test]
async fn without_the_same_voice_check_a_one_face_keep_is_theirs_and_its_reads_the_rooms() {
    let got = one_face_line(
        "one-face-unchecked",
        TOKYO,
        remember_tokyo(),
        vec![("f1", false)],
        None,
        Voice::Unchecked,
    )
    .await;
    assert_eq!(got.lease, None, "told and read as the room's");
    assert!(!got.held);
    assert_eq!(got.told, None, "no A context");
}

/// Reviewer-three's P1 on #4584: A sits silent, the one face in view; a
/// guest off camera begins the conversation (the first voice, so no other
/// voice is heard) and asks about A's memory. Nothing of A's is read or
/// told: the recall runs in the room's scope, the turn is told the room's
/// context and no A note; with the switch off, the same.
/// With `PAI_PERSON_SCOPE_ONE_FACE_READS` (#5522) the guest is told A's
/// recall: the risk the memory owner accepted with it, asserted here so it
/// is never taken silently
/// ([`a_lone_known_face_never_read_speaking_writes_its_words_in_their_memory_and_record`]).
#[tokio::test]
async fn a_guest_off_camera_asking_about_a_silent_one_face_reads_nothing_of_theirs() {
    let a = crate::remember::person_id("A");
    let got = one_face_reading(
        "guest-asks-reads",
        "Lamp, what did she say about her doctor?",
        vec![
            vec![
                Ok(ChatEvent::ToolCalls(vec![call(
                    "r1",
                    crate::remember::RECALL,
                    json!({"query": "doctor"}),
                )])),
                Ok(ChatEvent::Done),
            ],
            vec![text("I don't have anything on that."), Ok(ChatEvent::Done)],
        ],
        vec![("f1", false)],
        None,
        Voice::One,
    )
    .await;
    assert_eq!(got.lease, Some(a));
    for voice in [Voice::One, Voice::Off] {
        let got = one_face_line(
            "guest-asks",
            "Lamp, what did she say about her doctor?",
            vec![
                vec![
                    Ok(ChatEvent::ToolCalls(vec![call(
                        "r1",
                        crate::remember::RECALL,
                        json!({"query": "doctor"}),
                    )])),
                    Ok(ChatEvent::Done),
                ],
                vec![text("I don't have anything on that."), Ok(ChatEvent::Done)],
            ],
            vec![("f1", false)],
            None,
            voice,
        )
        .await;
        let what = if voice == Voice::One { "on" } else { "off" };
        assert_eq!(got.lease, None, "{what}");
        assert_eq!(got.told, None, "{what}: no A context");
    }
}

/// A second face, a face the eyes don't know as A's, no face at all, another
/// voice before it or in it, or the switch off: as today, the room's (or
/// carried, in A's conversation going on, with no other face).
#[tokio::test]
async fn a_second_face_an_unknown_face_no_face_or_another_voice_is_as_before() {
    for (what, in_view, voice) in [
        (
            "second-face",
            vec![("f1", false), ("f2", false)],
            Voice::One,
        ),
        ("unknown-face", vec![("f2", false)], Voice::One),
        ("no-face", vec![], Voice::One),
        ("voice-before", vec![("f1", false)], Voice::AnotherBefore),
        ("voice-in-it", vec![("f1", false)], Voice::AnotherInIt),
        ("off", vec![("f1", false)], Voice::Off),
    ] {
        let got = one_face_line(what, TOKYO, remember_tokyo(), in_view, None, voice).await;
        assert_eq!(got.lease, None, "{what}: the room's");
        assert!(!got.held, "{what}");
        // The chat is asked only after the line is judged, so another
        // voice heard as it was judged is told the room's too.
        assert_eq!(got.told, None, "{what}");
    }
    // Another voice, in A's conversation going on: carried, as before.
    let a = crate::remember::person_id("A");
    let got = one_face_line(
        "voice-carried",
        TOKYO,
        vec![vec![text("Okay."), Ok(ChatEvent::Done)]],
        vec![("f1", false)],
        Some(true),
        Voice::AnotherBefore,
    )
    .await;
    assert_eq!(got.lease, Some(a));
    assert!(got.held, "carried, never memory's");
}

/// One line, "What's my name?", A's known face in every look per
/// `in_view`, with `PAI_SECOND_NAME_ONE_FACE` as `name_one_face`.
async fn whats_my_name(
    what: &str,
    in_view: Vec<(&'static str, bool)>,
    voice: Voice,
    name_one_face: bool,
) -> Outcome {
    whats_my_name_read(what, in_view, &[], voice, name_one_face).await
}

/// [`whats_my_name`] with each look's mouth read as the next of `mouths`.
async fn whats_my_name_read(
    what: &str,
    in_view: Vec<(&'static str, bool)>,
    mouths: &'static [pai_msgs::SpeakingState],
    voice: Voice,
    name_one_face: bool,
) -> Outcome {
    lines_named(
        what,
        vec![("Lamp, what's my name?".to_owned(), in_view, 0)],
        vec![vec![text("You're A."), Ok(ChatEvent::Done)]],
        BOOT,
        true,
        true,
        None,
        None,
        true,
        false,
        None,
        voice,
        name_one_face,
        mouths,
    )
    .await
}

/// lamp-06c1 (build 10343, request 42, `PAI_SECOND_NAME_ONE_FACE`): the test
/// face, known and not the owner, alone in 12 of 12 looks, read speaking in
/// 2, still in 4 and unread in 6, no other voice. The mouth rule
/// (`speaking_faces::named_alone`) held too, and once it had named the line
/// the one-face count was never checked: that rule reaches the reply only as
/// the owner's typed name, so she was told no name and said "I don't
/// remember your name". The one-face count names her for the reply whether
/// or not the mouth rule held; the line stays the room's.
#[tokio::test]
async fn a_lone_known_face_the_mouth_rule_named_is_named_by_the_one_face_count_too() {
    use pai_msgs::SpeakingState::{No, Unknown, Yes};
    const MOUTHS: &[pai_msgs::SpeakingState] = &[
        Yes, Yes, No, No, No, No, Unknown, Unknown, Unknown, Unknown, Unknown, Unknown,
    ];
    let got = whats_my_name_read(
        "name-one-face-mouth-rule",
        vec![("f1", false)],
        MOUTHS,
        Voice::One,
        true,
    )
    .await;
    assert_eq!(got.lease, None, "told and read as the room's");
    assert!(!got.held);
    assert_eq!(got.told, None, "no A context");
    // The switch off: named by the mouth rule alone, no face name.
    let got = whats_my_name_read(
        "name-one-face-mouth-rule-off",
        vec![("f1", false)],
        MOUTHS,
        Voice::One,
        false,
    )
    .await;
    assert_eq!(got.lease, None, "the room's");
}

/// lamp-06c1 (5 Nov 11:12, request 6, `PAI_SECOND_NAME_ONE_FACE`): the test
/// face alone in 11 of 11 looks, its mouth read still in 6, so the mouth
/// rule (`speaking_faces::named_alone`) failed and "what's my name?" got "I
/// don't have a name for you". With the switch on, A's known face the one
/// face in every look, read still throughout and never speaking, and no
/// other voice: the reply is told A's name, and only that: the line is told
/// and read as the room's. The memory owner's call of 5 Nov.
#[tokio::test]
async fn a_lone_known_face_never_read_speaking_is_named_for_the_reply_with_the_switch_on() {
    let got = whats_my_name("name-one-face", vec![("f1", false)], Voice::One, true).await;
    assert_eq!(got.lease, None, "told and read as the room's");
    assert!(!got.held);
    assert_eq!(got.told, None, "no A context");
}

/// The switch off: the same line, as before, names nobody (the mouth was
/// never read speaking, so `named_alone` fails).
#[tokio::test]
async fn a_lone_known_face_never_read_speaking_is_not_named_with_the_switch_off() {
    let got = whats_my_name("name-one-face-off", vec![("f1", false)], Voice::One, false).await;
    assert_eq!(got.lease, None, "the room's");
}

/// Any sign of someone else wins (`PAI_SECOND_NAME_ONE_FACE`): a second
/// face in the looks, another voice heard before the line or in it, or a
/// face other than A's seen speaking it names nobody, and the line stays
/// the room's.
#[tokio::test]
async fn another_face_another_voice_or_another_speaker_names_nobody() {
    for (what, in_view, voice) in [
        (
            "name-second-face",
            vec![("f1", false), ("f2", false)],
            Voice::One,
        ),
        (
            "name-voice-before",
            vec![("f1", false)],
            Voice::AnotherBefore,
        ),
        ("name-voice-in-it", vec![("f1", false)], Voice::AnotherInIt),
        (
            "name-other-speaks",
            vec![("f1", false), ("f2", true)],
            Voice::One,
        ),
    ] {
        let got = whats_my_name(what, in_view, voice, true).await;
        assert_eq!(got.lease, None, "{what}: the room's");
    }
}

fn list_reminders() -> Vec<Vec<net::Result<ChatEvent>>> {
    vec![
        vec![
            Ok(ChatEvent::ToolCalls(vec![call(
                "l1",
                "list_reminders",
                json!({}),
            )])),
            Ok(ChatEvent::Done),
        ],
        vec![text("Call your mom, tomorrow."), Ok(ChatEvent::Done)],
    ]
}

/// lamp-29e7 (3 Nov, `PAI_ONE_FACE_REMINDERS`): A's face the one face in
/// every look, never read speaking, no other voice. "What reminders do I
/// have?" asks the Schedule for A's own (and the room's) while the line is
/// still told and read as the room's. A second face, a face the eyes don't
/// know, no face, another voice before it or in it, or the one-face rule
/// off: the room's, as before.
#[tokio::test]
async fn a_one_face_line_asks_for_its_persons_own_reminders_and_nobody_elses() {
    const ASKED: &str = "Lamp, what reminders do I have?";
    let got = one_face_line(
        "one-face-reminders",
        ASKED,
        list_reminders(),
        vec![("f1", false)],
        None,
        Voice::One,
    )
    .await;
    assert_eq!(got.lease, None, "told and read as the room's");
    assert_eq!(got.told, None, "no A context");
    for (what, in_view, voice) in [
        (
            "reminders-second-face",
            vec![("f1", false), ("f2", false)],
            Voice::One,
        ),
        ("reminders-unknown-face", vec![("f2", false)], Voice::One),
        ("reminders-no-face", vec![], Voice::One),
        (
            "reminders-voice-before",
            vec![("f1", false)],
            Voice::AnotherBefore,
        ),
        (
            "reminders-voice-in-it",
            vec![("f1", false)],
            Voice::AnotherInIt,
        ),
        ("reminders-off", vec![("f1", false)], Voice::Off),
    ] {
        let got = one_face_line(what, ASKED, list_reminders(), in_view, None, voice).await;
        assert_eq!(got.lease, None, "{what}");
    }
}

fn forget_coffee() -> Vec<Vec<net::Result<ChatEvent>>> {
    vec![
        vec![
            Ok(ChatEvent::ToolCalls(vec![call(
                "f1",
                crate::remember::FORGET,
                json!({"source_id": null}),
            )])),
            Ok(ChatEvent::Done),
        ],
        vec![text("Done."), Ok(ChatEvent::Done)],
    ]
}

const FORGET_COFFEE: &str = "Lamp, forget my coffee.";

/// Fourteen's forget FAIL on lamp-9adf (build 9699): A's face the one face
/// in view, never seen speaking, and no other voice. "Forget my coffee"
/// reaches A's scope, where A's `remember` on the same rule kept it, while
/// the line is still told and read as the room's. A second face, a face the
/// eyes don't know, no face, another voice, or the switch off: the room's
/// only, never A's.
#[tokio::test]
async fn a_one_face_forget_reaches_what_its_keep_kept_and_nobody_elses() {
    let got = one_face_line(
        "one-face-forget-one",
        FORGET_COFFEE,
        forget_coffee(),
        vec![("f1", false)],
        None,
        Voice::One,
    )
    .await;
    assert_eq!(got.lease, None, "told and read as the room's");
    assert_eq!(got.told, None, "no A context");
    for (what, in_view, voice) in [
        (
            "forget-second-face",
            vec![("f1", false), ("f2", false)],
            Voice::One,
        ),
        ("forget-unknown-face", vec![("f2", false)], Voice::One),
        ("forget-no-face", vec![], Voice::One),
        (
            "forget-voice-before",
            vec![("f1", false)],
            Voice::AnotherBefore,
        ),
        (
            "forget-voice-in-it",
            vec![("f1", false)],
            Voice::AnotherInIt,
        ),
        ("forget-off", vec![("f1", false)], Voice::Off),
    ] {
        let got = one_face_line(what, FORGET_COFFEE, forget_coffee(), in_view, None, voice).await;
        assert_eq!(got.lease, None, "{what}");
    }
}

/// "Forget everything about me" on a line whose keep is theirs by one face
/// alone never runs in their scope: the line is the room's, as without the
/// rule, and a yes is never one either
/// ([`a_yes_on_a_line_theirs_by_one_face_alone_runs_no_held_forget`]).
#[tokio::test]
async fn forget_everything_on_a_one_face_line_never_runs_in_their_scope() {
    let got = one_face_line(
        "one-face-forget",
        FORGET_ME,
        forget_everything(),
        vec![("f1", false)],
        None,
        Voice::One,
    )
    .await;
    assert_eq!(got.lease, None, "the room's");
}

/// [`one_face_line`] with `PAI_PERSON_SCOPE_ONE_FACE_READS` on (#5522).
async fn one_face_reading(
    what: &str,
    words: &str,
    chats: Vec<Vec<net::Result<ChatEvent>>>,
    in_view: Vec<(&'static str, bool)>,
    going_on: Option<bool>,
    voice: Voice,
) -> Outcome {
    ONE_FACE_READS.with(|reads| reads.set(true));
    one_face_line(what, words, chats, in_view, going_on, voice).await
}

/// #5522 with `PAI_PERSON_SCOPE_ONE_FACE_READS` (the memory owner's 16:43
/// "apply it", read for saving and recall): A's known face the one face in
/// every look, never read speaking (lamp-220c, 29e7: 0 of 17), no other
/// voice. The line is told, read and kept as A's: A's context and note,
/// their hits, their keep. Its exchange's record is theirs too
/// (`remember::filed_by_one_face`, the remember test of that name).
#[tokio::test]
async fn a_lone_known_face_never_read_speaking_writes_its_words_in_their_memory_and_record() {
    let a = crate::remember::person_id("A");
    let got = one_face_reading(
        "one-face-reads",
        TOKYO,
        remember_tokyo(),
        vec![("f1", false)],
        None,
        Voice::One,
    )
    .await;
    assert_eq!(got.lease, Some(a.clone()), "told and read as A's");
    assert!(!got.held);
    assert_eq!(got.told, Some(a.clone()), "A's context");
    // Recall too: the guest risk, accepted with the switch (a voice off
    // camera while A sits silent alone in view reads A's memory).
    let got = one_face_reading(
        "one-face-reads-recall",
        "Lamp, what did I say about my doctor?",
        vec![
            vec![
                Ok(ChatEvent::ToolCalls(vec![call(
                    "r1",
                    crate::remember::RECALL,
                    json!({"query": "doctor"}),
                )])),
                Ok(ChatEvent::Done),
            ],
            vec![text("You said Tuesday."), Ok(ChatEvent::Done)],
        ],
        vec![("f1", false)],
        None,
        Voice::One,
    )
    .await;
    assert_eq!(got.lease, Some(a));
}

/// With `PAI_PERSON_SCOPE_ONE_FACE_READS` on, every privacy limit holds:
/// a second face, an unknown face, no face, another voice before the line
/// or heard as it is judged, or the one-face rule off, and the line is the
/// room's, its keep and reads alike; in A's conversation going on it is
/// carried, held, never read.
#[tokio::test]
async fn with_reads_a_second_face_an_unknown_face_or_another_voice_is_the_rooms() {
    for (what, in_view, voice) in [
        (
            "reads-second-face",
            vec![("f1", false), ("f2", false)],
            Voice::One,
        ),
        ("reads-unknown-face", vec![("f2", false)], Voice::One),
        ("reads-no-face", vec![], Voice::One),
        (
            "reads-voice-before",
            vec![("f1", false)],
            Voice::AnotherBefore,
        ),
        ("reads-voice-in-it", vec![("f1", false)], Voice::AnotherInIt),
        ("reads-rule-off", vec![("f1", false)], Voice::Off),
    ] {
        let got = one_face_reading(what, TOKYO, remember_tokyo(), in_view, None, voice).await;
        assert_eq!(got.lease, None, "{what}: the room's");
        assert!(!got.held, "{what}");
        assert_eq!(got.told, None, "{what}");
    }
    let a = crate::remember::person_id("A");
    let got = one_face_reading(
        "reads-carried",
        TOKYO,
        vec![vec![text("Okay."), Ok(ChatEvent::Done)]],
        vec![("f1", false)],
        Some(true),
        Voice::One,
    )
    .await;
    assert_eq!(got.lease, Some(a));
    assert!(got.held, "carried: held, no reads (#5508)");
}

/// With `PAI_PERSON_SCOPE_ONE_FACE_READS` on, A's own face seen speaking
/// the forget is as before: the line is A's by sight, not by the one-face
/// rule, and "forget my coffee" runs in A's scope.
#[tokio::test]
async fn with_reads_a_forget_their_mouth_was_read_saying_runs_as_before() {
    let a = crate::remember::person_id("A");
    let got = one_face_reading(
        "reads-forget-seen",
        FORGET_COFFEE,
        forget_coffee(),
        vec![("f1", true)],
        None,
        Voice::One,
    )
    .await;
    assert_eq!(got.lease, Some(a));
}

/// #10166: a refused forget they asked for drops; unasked or another call
/// drops nothing. A refusal past the round's checks waits for the round's
/// end, once.
#[test]
fn a_refused_forget_drop_needs_their_ask_and_a_late_refusal_waits() {
    let _thread = crate::provider_worker::tests::one_thread();
    use crate::second_provider::{
        refused_forget_drops, refused_forget_waits, take_refused_forget_wait,
    };
    assert!(refused_forget_drops(crate::remember::FORGET, true));
    assert!(!refused_forget_drops(crate::remember::FORGET, false));
    assert!(!refused_forget_drops(crate::known_faces::FORGET, true));
    let _ = take_refused_forget_wait();
    refused_forget_waits(crate::remember::FORGET);
    assert!(take_refused_forget_wait());
    assert!(!take_refused_forget_wait(), "taken once");
}

/// One chat that makes the call `name` with `args`, then answers.
fn one_call(name: &str, args: Value) -> Vec<Vec<net::Result<ChatEvent>>> {
    vec![
        vec![
            Ok(ChatEvent::ToolCalls(vec![call("c1", name, args)])),
            Ok(ChatEvent::Done),
        ],
        vec![text("Okay."), Ok(ChatEvent::Done)],
    ]
}

/// One line by A, their face `f1` seen speaking it, with
/// [`Engine::keeping_sight_for_services`] as `on`: what is kept of who said
/// it, read after the turn.
async fn services_sight(on: bool, request: u64) -> Option<crate::speaking_faces::LineSeen> {
    let what = if on { "services-on" } else { "services-off" };
    let eyes = Arc::new(SpeakingFaces::default());
    let path = known_file(what, &eyes);
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Lamp, add lunch to my calendar.".to_owned())].into()),
        chats: Mutex::new([vec![text("Done."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let cache = Arc::new(FaceCache::default());
    let mut engine = engine
        .with_memory_scope(
            pai_turn_owner::BootId::new([43; 16]).unwrap(),
            cache.clone(),
        )
        .seeing_who_speaks(eyes.clone(), path.clone())
        .scoping_by_sight(true)
        .keeping_sight_for_services(on);
    engine.memory_camera(true, 1);
    cache.replace(
        cache.begin_refresh(),
        crate::known_faces::FaceObservation::read(&path),
    );
    let done = Arc::new(AtomicBool::new(false));
    let feeder = feed(eyes, true, BOOT, done.clone());
    engine.submit(start(request));
    engine.submit(audio(request, 1));
    tokio::time::sleep(Duration::from_millis(40)).await;
    engine.submit(end(request));
    turn(&mut engine).await;
    done.store(true, Ordering::Release);
    feeder.join().unwrap();
    clean(&path);
    crate::speaking_faces::line_seen(request)
}

/// With `PAI_SERVICES`, a line A was seen saying is kept as theirs for its
/// services write, without the room speaker (lamp-9adf, 3 Nov:
/// every calendar write refused as not seen said); without it, nothing.
#[tokio::test]
async fn a_line_seen_said_by_its_person_is_kept_for_a_services_write() {
    let kept = services_sight(true, 5_126_301).await;
    assert_eq!(
        crate::remember::speaker_of(kept.as_ref()),
        Some(crate::remember::person_id("A"))
    );
    assert!(services_sight(false, 5_126_302).await.is_none());
}

/// (b) A's known face silent and alone in view, no face seen speaking the line at
/// all: no speaking evidence, so the hits fall back to the known face's
/// scope (the off-camera risk of #3371 the owner accepted on 4 Nov). Only
/// the hits: the line's lease, its context and every call stay the room's.
#[tokio::test]
async fn a_line_with_one_silent_known_face_and_no_speaking_evidence_gets_the_faces_hits() {
    for (what, in_view) in [("hits-silent", vec![("f1", false)])] {
        let chats = vec![vec![text("Pretzels?"), Ok(ChatEvent::Done)]];
        let got = one_line_with(
            what,
            "Lamp, I'm hungry, any ideas?",
            chats,
            in_view,
            BOOT,
            true,
            true,
            None,
            None,
            true,
        )
        .await;
        assert_eq!(got.lease, None, "{what}: all else the room's");
        assert_eq!(got.told, None, "{what}");
    }
}

/// Heron's P2 on #5272: another voice the one-face rule
/// (`PAI_PERSON_SCOPE_ONE_FACE`) heard in the conversation, earlier or as
/// the line was judged, takes the face-in-view fallback back, with A's face
/// alone in view or beside a second silent face: any sign of someone else
/// wins. With no other voice heard, the fallback still holds.
#[tokio::test]
async fn another_voice_heard_takes_the_face_in_view_hits_back() {
    for (what, in_view, voice) in [
        (
            "hits-voice-before",
            vec![("f1", false)],
            Voice::AnotherBefore,
        ),
        ("hits-voice-in-it", vec![("f1", false)], Voice::AnotherInIt),
        (
            "hits-two-voice-before",
            vec![("f1", false), ("f2", false)],
            Voice::AnotherBefore,
        ),
        (
            "hits-two-voice-in-it",
            vec![("f1", false), ("f2", false)],
            Voice::AnotherInIt,
        ),
    ] {
        let got = one_face_line(
            what,
            "Lamp, I'm hungry, any ideas?",
            vec![vec![text("Pretzels?"), Ok(ChatEvent::Done)]],
            in_view,
            None,
            voice,
        )
        .await;
        assert_eq!(got.lease, None, "{what}");
    }
}

/// One line no face was seen speaking, A's face silent in view, in A's
/// conversation going on: carried, with `PAI_CONVERSATION_CARRIED_SAVES`
/// on as on the product, and `memory` as `PAI_CONVERSATION_CARRIED_MEMORY`.
/// With `named` false it is admitted as the room's.
async fn carried_line(
    what: &str,
    words: &str,
    chats: Vec<Vec<net::Result<ChatEvent>>>,
    in_view: Vec<(&'static str, bool)>,
    named: bool,
    memory: bool,
    voice: Voice,
) -> Outcome {
    CARRIED_MEMORY.with(|on| on.set(memory));
    lines_saving(
        what,
        vec![(words.to_owned(), in_view, 0)],
        chats,
        BOOT,
        true,
        true,
        None,
        Some(true),
        named,
        true,
        voice,
    )
    .await
}

/// A recall about A's doctor, and its answer.
fn recall_doctor() -> Vec<Vec<net::Result<ChatEvent>>> {
    one_call(crate::remember::RECALL, json!({"query": "doctor"}))
}

/// The memory owner's decision of 9 Nov (`PAI_CONVERSATION_CARRIED_MEMORY`,
/// after lamp-06c1's S14 run): a carried line's keep is written in A's scope
/// at once, its own line or one admitted as the room's, told and read as
/// A's, not held. Off, it is held for A's seen yes, as before.
#[tokio::test]
async fn with_carried_memory_a_carried_keep_is_written_in_their_scope_at_once() {
    let a = crate::remember::person_id("A");
    for named in [true, false] {
        let what = if named { "cm-keep-own" } else { "cm-keep-room" };
        let got = carried_line(
            what,
            THE_HOTEL,
            keep_the_hotel(),
            vec![("f1", false)],
            named,
            true,
            Voice::Judged,
        )
        .await;
        assert_eq!(got.lease, Some(a.clone()), "{what}");
        assert!(!got.held, "{what}: read as A's");
        let what = if named {
            "cm-keep-own-off"
        } else {
            "cm-keep-room-off"
        };
        let got = carried_line(
            what,
            THE_HOTEL,
            keep_the_hotel(),
            vec![("f1", false)],
            named,
            false,
            Voice::Off,
        )
        .await;
        assert!(got.held, "{what}");
    }
}

/// `PAI_CONVERSATION_CARRIED_MEMORY`: a carried line's recall reads A's
/// memory, and so do its note and hits, as a lone known face's line does
/// (lamp-06c1, S14: 11 of 14 asks refused on carried lines). Off, the recall
/// runs for no one and nothing is read, as before.
#[tokio::test]
async fn with_carried_memory_a_carried_recall_reads_their_memory() {
    let a = crate::remember::person_id("A");
    let ask = "Lamp, what did I say about my doctor?";
    let got = carried_line(
        "cm-recall",
        ask,
        recall_doctor(),
        vec![("f1", false)],
        true,
        true,
        Voice::Judged,
    )
    .await;
    assert_eq!(got.told, Some(a.clone()), "A's context");
    let got = carried_line(
        "cm-recall-off",
        ask,
        recall_doctor(),
        vec![("f1", false)],
        true,
        false,
        Voice::Off,
    )
    .await;
    assert!(got.held);
}

/// `PAI_CONVERSATION_CARRIED_MEMORY` widens nothing about who is carried:
/// a line carried for A reads and keeps A's only, and a line with another
/// face in view or seen speaking it, no conversation going on, or another
/// voice recorded in the conversation (before it or as it is judged) reads
/// and keeps nobody's but the room's, or stays held, never anyone else's.
#[tokio::test]
async fn with_carried_memory_a_carried_line_never_reads_another_persons_memory() {
    let a = crate::remember::person_id("A");
    for (what, in_view) in [
        ("cm-other-face", vec![("f2", false)]),
        ("cm-two-faces", vec![("f1", false), ("f2", false)]),
        ("cm-other-speaks", vec![("f1", false), ("f2", true)]),
    ] {
        let got = carried_line(
            what,
            "Lamp, what did I say about my doctor?",
            recall_doctor(),
            in_view,
            true,
            true,
            Voice::Judged,
        )
        .await;
        assert_eq!(got.lease, None, "{what}");
    }
    CARRIED_MEMORY.with(|on| on.set(true));
    let got = lines_saving(
        "cm-quiet",
        vec![(THE_HOTEL.to_owned(), vec![("f1", false)], 0)],
        keep_the_hotel(),
        BOOT,
        true,
        true,
        None,
        Some(false),
        true,
        true,
        Voice::Off,
    )
    .await;
    assert_eq!(got.lease, None, "no conversation going on: the room's");
    // Another voice in the conversation: never read as A's.
    for (what, voice) in [
        ("cm-voice-before", Voice::AnotherBefore),
        ("cm-voice-in-it", Voice::AnotherInIt),
    ] {
        let got = carried_line(
            what,
            "Lamp, what did I say about my doctor?",
            recall_doctor(),
            vec![("f1", false)],
            true,
            true,
            voice,
        )
        .await;
        assert!(
            got.held || got.lease.as_ref() != Some(&a),
            "{what}: never read as A's: {:?}",
            got.lease
        );
    }
    // A's own carried line: read as A's, nobody else's.
    let got = carried_line(
        "cm-only-a",
        "Lamp, what did I say about my doctor?",
        recall_doctor(),
        vec![("f1", false)],
        false,
        true,
        Voice::Judged,
    )
    .await;
    assert_eq!(got.lease, Some(a));
    assert!(!got.held, "read as A's");
}

/// `PAI_CONVERSATION_CARRIED_MEMORY` with no one-face tracker
/// (`PAI_PERSON_SCOPE_ONE_FACE` off, so no other voice could ever be
/// recorded): a carried line is never read as A's. Its keep stays held for
/// A's seen yes and its recall runs for no one, as with the switch off: an
/// off-camera guest just after A's face is never told A's memory nor kept
/// into it (Thirteen's P2 on #5842).
#[tokio::test]
async fn with_carried_memory_and_no_voice_tracker_a_carried_line_stays_held() {
    for named in [true, false] {
        let what = if named {
            "cm-no-tracker-keep-own"
        } else {
            "cm-no-tracker-keep-room"
        };
        let got = carried_line(
            what,
            THE_HOTEL,
            keep_the_hotel(),
            vec![("f1", false)],
            named,
            true,
            Voice::Off,
        )
        .await;
        assert!(got.held, "{what}: held");
        let what = if named {
            "cm-no-tracker-recall-own"
        } else {
            "cm-no-tracker-recall-room"
        };
        let got = carried_line(
            what,
            "Lamp, what did I say about my doctor?",
            recall_doctor(),
            vec![("f1", false)],
            named,
            true,
            Voice::Off,
        )
        .await;
        assert!(got.held, "{what}");
    }
}

/// `PAI_CONVERSATION_CARRIED_MEMORY` where the same-voice check is not
/// running for the route: it still acts (the memory owner's call, 10 Nov),
/// so a carried line the rule judged is read as A's; one the rule never
/// judged is still never read as A's (Jarvis's P2 on #5842).
#[tokio::test]
async fn with_carried_memory_and_no_voice_check_a_carried_line_is_theirs() {
    for named in [true, false] {
        let what = if named {
            "cm-unheard-own"
        } else {
            "cm-unheard-room"
        };
        CARRIED_UNHEARD.with(|unheard| unheard.set(true));
        let got = carried_line(
            what,
            THE_HOTEL,
            keep_the_hotel(),
            vec![("f1", false)],
            named,
            true,
            Voice::Judged,
        )
        .await;
        assert!(!got.held, "{what}: read as A's");
    }
}

/// `PAI_CONVERSATION_CARRIED_MEMORY` leaves the one-face rule as it was: a
/// lone known face's line not in a conversation going on is taken by that
/// rule, read and kept as theirs with its reads switch, the room's reads
/// without it, whether or not this switch is on.
#[tokio::test]
async fn with_carried_memory_a_one_face_line_is_as_before() {
    let a = crate::remember::person_id("A");
    for (memory, reads) in [(true, true), (true, false), (false, true), (false, false)] {
        let what = format!("cm-one-face-{memory}-{reads}");
        CARRIED_MEMORY.with(|on| on.set(memory));
        ONE_FACE_READS.with(|on| on.set(reads));
        let got = one_face_line(
            &what,
            TOKYO,
            remember_tokyo(),
            vec![("f1", false)],
            None,
            Voice::One,
        )
        .await;
        assert_eq!(got.lease, reads.then(|| a.clone()), "{what}");
        assert!(!got.held, "{what}");
    }
}

/// A carried line read as its person's (`PAI_CONVERSATION_CARRIED_MEMORY`)
/// is journalled in their record (the sticky plan's T9, as every lamp has
/// it since `PAI_CARRIED_JOURNAL` went on 11 Dec): it is not kept out. It
/// is still never in a talk note.
#[test]
fn a_carried_line_read_as_theirs_is_journalled_but_never_in_a_talk_note() {
    use crate::memory_scope::{RequestKey, RequestScope, ScopeSnapshot};
    let a = crate::remember::person_id("Carried Memory A");
    let request = 9_110_901_u64;
    let scope = RequestScope::new(
        RequestKey {
            worker: pai_turn_owner::BootId::new([44; 16]).unwrap(),
            session: 1,
            request,
        },
        ScopeSnapshot::room(),
    );
    let lease = scope.lease();
    assert!(lease.carry_conversation(&a));
    assert!(lease.read_carried());
    assert!(!lease.scope().unwrap().held(), "read as theirs");
    super::super::worker::keep_admitted(
        &ProviderOutput::HoldingAnswer {
            request,
            session: 1,
        },
        &lease,
    );
    assert!(
        !crate::remember::kept_out(request),
        "journalled as theirs, not kept out"
    );
    super::super::worker::keep_admitted(
        &ProviderOutput::Transcript {
            request: Some(request),
            text: "Your doctor is on Tuesday.".to_owned(),
            finished: true,
        },
        &lease,
    );
    let mut thread = crate::thread::THREAD.lock().unwrap();
    let later = Instant::now() + Duration::from_secs(1);
    let given = thread.summary_rest(Some(&a), later);
    assert!(
        given.iter().all(|(given, ..)| *given != request),
        "never in a talk note: {given:?}"
    );
}

/// Line 1, A's doctor asked, carried in A's conversation, A's face silent
/// alone in view, cut short before its answer played by line 2, `second`
/// (no words: a noise; or a short sound with words, held unjudged with
/// `sound`), which answers line 1's words in its place, with
/// `PAI_CONVERSATION_CARRIED_MEMORY` on and `past_silent` as
/// `PAI_CONVERSATION_CARRIES_PAST_SILENT`.
async fn carried_ask_cut_by(
    what: &str,
    second: &str,
    sound: bool,
    past_silent: Option<(bool, crate::second_provider::AnotherVoice)>,
) -> Outcome {
    CARRIED_MEMORY.with(|on| on.set(true));
    CUT_FIRST.with(|cut| cut.set(Some(("Let me look.", sound))));
    let chats = std::iter::once(vec![text("Let me look."), Ok(ChatEvent::Done)])
        .chain(recall_doctor())
        .collect();
    lines_past_silent(
        what,
        vec![
            (
                "Lamp, what did I say about my doctor?".to_owned(),
                vec![("f1", false)],
                0,
            ),
            (second.to_owned(), vec![("f1", false)], 0),
        ],
        chats,
        BOOT,
        true,
        true,
        None,
        Some(true),
        true,
        true,
        past_silent,
        Voice::Judged,
    )
    .await
}

/// #9112: after the eyes remove A's name, the same detector id cannot
/// restore A's conversation, even with a cached admission.
#[tokio::test]
async fn a_removed_name_never_carries() {
    let a = crate::remember::person_id("A");
    fn let_go(request: u64, known: &std::path::Path) {
        if request == 2 {
            crate::eyes_known::nobody(known);
        }
    }
    for (what, covered, named) in [
        ("removed-name", vec![("f1", false)], true),
        ("removed-name-other", vec![("f2", false)], true),
        ("removed-name-two", vec![("f1", false), ("f2", false)], true),
        ("removed-name-room", vec![("f1", false)], false),
        (
            "removed-name-room-two",
            vec![("f1", false), ("f2", false)],
            false,
        ),
    ] {
        let chats = vec![
            vec![text("Lunch, then."), Ok(ChatEvent::Done)],
            vec![text("Okay."), Ok(ChatEvent::Done)],
        ];
        let got = lines_known(
            what,
            vec![
                (
                    "Lamp, I'm planning lunch.".to_owned(),
                    vec![("f1", true)],
                    0,
                ),
                ("What do you remember about my food?".to_owned(), covered, 0),
            ],
            chats,
            (BOOT, true, true),
            None,
            Some(true),
            named,
            false,
            None,
            Voice::Off,
            (false, &[]),
            let_go,
            (false, None),
        )
        .await;
        if named {
            assert_eq!(
                got.asked[0],
                Some(a.clone()),
                "{what}: her opening line, seen said, hers"
            );
        }
        let told = None;
        assert_eq!(got.asked[1], told, "{what}: the covered line");
    }
}

/// #9112: a completed recognition below the full enrolled bar removes
/// both files even when the detector keeps f1. These synthetic fixtures
/// begin at that eyes/voice boundary; no face prints are used here.
fn identity_removed_after_first(line: u64, known: &std::path::Path) {
    if line == 2 {
        crate::eyes_known::nobody(known);
    }
}

const IDENTITY_MEMORY_LINE: &str = "What did I say about my doctor? We booked the Pine Hill Hotel.";

fn identity_switches(switches: u8) {
    SESSION.with(|on| on.set(switches & 1 == 0));
    CARRIED_MEMORY.with(|on| on.set(switches & 2 == 0));
}

/// A's seen opening starts a real test-local conversation. The next line
/// asks for a memory read and write, so the context, note, hits and both
/// tool scopes are observed through the engine, not just a track helper.
/// `refresh` also runs the face-cache refresh before the next admission;
/// without it A's cached observation is still live (the 200 ms window).
async fn identity_memory_lines(
    what: &str,
    next_view: Vec<(&'static str, bool)>,
    refresh: bool,
    known_at: fn(u64, &std::path::Path),
) -> Outcome {
    ONE_FACE_READS.with(|on| on.set(true));
    NAMED_LINES.with(|lines| lines.set(refresh.then_some(a_matched)));
    let mut chats = session_answers(1);
    chats.push(vec![
        Ok(ChatEvent::ToolCalls(vec![
            call("read", crate::remember::RECALL, json!({"query": "doctor"})),
            call(
                "keep",
                crate::remember::REMEMBER,
                json!({"text": "They booked the Pine Hill Hotel."}),
            ),
        ])),
        Ok(ChatEvent::Done),
    ]);
    chats.extend(session_answers(1));
    lines_known(
        what,
        vec![
            said("I like green tea.", vec![("f1", true)]),
            said(IDENTITY_MEMORY_LINE, next_view),
        ],
        chats,
        (BOOT, true, true),
        None,
        None,
        true,
        false,
        None,
        Voice::Judged,
        (false, &[]),
        known_at,
        (true, None),
    )
    .await
}

/// An unchanged detector id cannot restore an identity the eyes revoked,
/// including through SESSION or the carried-memory upgrade, before
/// as well as after the next cache refresh.
#[tokio::test]
async fn a_removed_name_on_the_same_track_never_reaches_the_previous_persons_memory() {
    for switches in 0..4 {
        for refresh in [false, true] {
            identity_switches(switches);
            let what = format!("removed-same-track-{switches}-{refresh}");
            let got = identity_memory_lines(
                &what,
                vec![("f1", false)],
                refresh,
                identity_removed_after_first,
            )
            .await;
            assert_eq!(
                got.asked[1..],
                [None],
                "{what}: no conversation from the previous sitter"
            );
            assert_eq!(whose_lines(&got, &[IDENTITY_MEMORY_LINE]), [None], "{what}");
        }
    }
}

/// A fresh full match may name A again or B on the very same detector id.
/// The refreshed cache admits the newly named person; a not-yet-refreshed
/// A cache must not give B's line A's conversation or memory.
#[tokio::test]
async fn a_fresh_match_on_the_same_track_reads_and_keeps_only_for_that_person() {
    fn match_a(line: u64, known: &std::path::Path) {
        if line == 2 {
            crate::eyes_known::name(known, "A", None);
            crate::eyes_known::face(known, Some("f1"));
        }
    }
    fn match_b(line: u64, known: &std::path::Path) {
        if line == 2 {
            crate::eyes_known::name(known, "B", None);
            crate::eyes_known::face(known, Some("f1"));
        }
    }
    for switches in 0..4 {
        for refresh in [false, true] {
            for b in [false, true] {
                identity_switches(switches);
                let what = format!("fresh-same-track-{switches}-{refresh}-{b}");
                let got = identity_memory_lines(
                    &what,
                    vec![("f1", true)],
                    refresh,
                    if b { match_b } else { match_a },
                )
                .await;
                let person = if b {
                    refresh.then(|| crate::remember::person_id("B"))
                } else {
                    Some(crate::remember::person_id("A"))
                };
                assert_eq!(
                    whose_lines(&got, &[IDENTITY_MEMORY_LINE]),
                    std::slice::from_ref(&person),
                    "{what}"
                );
                assert_eq!(got.asked[1..], [person], "{what}");
            }
        }
    }
}

/// Unknown faces and unavailable eyes never inherit A. With the separate
/// no-face hold off (this fixture's default cache), a fresh empty view
/// retains the existing recent off-camera conversation carry, but cannot
/// upgrade it to A's memory even with all carry switches enabled.
#[tokio::test]
async fn a_removed_name_with_absent_unknown_or_unavailable_eyes_never_reads_as_memory() {
    let a = crate::remember::person_id("A");
    for switches in 0..4 {
        for refresh in [false, true] {
            for (state, next_view) in [
                ("absent", vec![]),
                ("unknown", vec![("f2", false)]),
                ("unavailable", vec![]),
            ] {
                identity_switches(switches);
                if state == "unavailable" {
                    EYES_UNAVAILABLE_FROM.with(|at| at.set(2));
                }
                let what = format!("removed-{state}-{switches}-{refresh}");
                let got =
                    identity_memory_lines(&what, next_view, refresh, identity_removed_after_first)
                        .await;
                let expected_context = if state == "absent" {
                    Some(a.clone())
                } else {
                    None
                };
                assert_eq!(got.asked[1], expected_context, "{what}");
            }
        }
    }
}

/// `PAI_SESSION_PERSON` (the memory owner's decisions of 23 Nov): `lines`
/// said with the switch `on` or off, the product's one-face rule with reads
/// on and no other voice heard, the face cache naming by `named` before each
/// line, and the known answer rewritten by `known_at`.
async fn session_lines(
    what: &str,
    on: bool,
    lines: Vec<Line>,
    named: NamedBy,
    known_at: fn(u64, &std::path::Path),
    chats: Vec<Vec<net::Result<ChatEvent>>>,
) -> Outcome {
    SESSION.with(|session| session.set(on));
    ONE_FACE_READS.with(|reads| reads.set(true));
    NAMED_LINES.with(|lines| lines.set(Some(named)));
    lines_known(
        what,
        lines,
        chats,
        (BOOT, true, true),
        None,
        None,
        false,
        false,
        None,
        Voice::One,
        (false, &[]),
        known_at,
        (false, None),
    )
    .await
}

/// One "Okay." answer for each of `lines` lines.
fn session_answers(lines: usize) -> Vec<Vec<net::Result<ChatEvent>>> {
    (0..lines)
        .map(|_| vec![text("Okay."), Ok(ChatEvent::Done)])
        .collect()
}

/// A's name matched before every line.
fn a_matched(_: u64) -> Option<bool> {
    Some(false)
}

/// The known answer as written at the start, every line.
fn known_unchanged(_: u64, _: &std::path::Path) {}

/// Whose scope each line was asked in, by its words.
fn whose_lines(got: &Outcome, words: &[&str]) -> Vec<Option<String>> {
    words
        .iter()
        .map(|words| {
            got.lines
                .iter()
                .find(|(_, line)| line == words)
                .unwrap_or_else(|| panic!("{words:?} not asked: {:?}", got.lines))
                .0
                .clone()
        })
        .collect()
}

fn said(words: &str, in_view: Vec<(&'static str, bool)>) -> Line {
    (words.to_owned(), in_view, 0)
}

#[tokio::test]
async fn a_session_person_alone_is_theirs_with_the_switch_on_and_off() {
    let a = crate::remember::person_id("A");
    for on in [true, false] {
        let got = session_lines(
            &format!("session-alone-{on}"),
            on,
            vec![said("I like green tea.", vec![("f1", false)])],
            a_matched,
            known_unchanged,
            session_answers(1),
        )
        .await;
        assert_eq!(
            whose_lines(&got, &["I like green tea."]),
            [Some(a.clone())],
            "{on}"
        );
    }
}

/// The owner's failure: the user alone, a passer-by's silent face in view
/// through a line. On, the line stays the user's; off, the room's, as
/// before.
#[tokio::test]
async fn a_silent_passerby_keeps_the_session_persons_line_theirs_only_with_the_switch() {
    let a = crate::remember::person_id("A");
    for (on, want) in [(true, Some(a.clone())), (false, None)] {
        let got = session_lines(
            &format!("session-passer-{on}"),
            on,
            vec![
                said("I like green tea.", vec![("f1", false)]),
                said(
                    "My sister is called Lan.",
                    vec![("f1", false), ("f2", false)],
                ),
            ],
            a_matched,
            known_unchanged,
            session_answers(2),
        )
        .await;
        assert_eq!(
            whose_lines(&got, &["I like green tea.", "My sister is called Lan."]),
            [Some(a.clone()), want],
            "{on}"
        );
    }
}

/// The user covered or misread, the eyes holding their name on their
/// followed face (sticky), a passer-by in view: theirs with the switch, the
/// room's without.
#[tokio::test]
async fn a_misread_on_the_session_persons_followed_face_stays_theirs_only_with_the_switch() {
    let a = crate::remember::person_id("A");
    fn held_after_the_first(line: u64) -> Option<bool> {
        Some(line > 1)
    }
    for (on, want) in [(true, Some(a.clone())), (false, None)] {
        let got = session_lines(
            &format!("session-misread-{on}"),
            on,
            vec![
                said("I like green tea.", vec![("f1", false)]),
                said(
                    "My sister is called Lan.",
                    vec![("f1", false), ("f2", false)],
                ),
            ],
            held_after_the_first,
            known_unchanged,
            session_answers(2),
        )
        .await;
        assert_eq!(
            whose_lines(&got, &["I like green tea.", "My sister is called Lan."]),
            [Some(a.clone()), want],
            "{on}"
        );
    }
}

/// Another face seen speaking a line: that line the room's either way; the
/// next line, the passer-by silent again, the user's with the switch and the
/// room's without.
#[tokio::test]
async fn another_face_seen_speaking_takes_that_line_only_and_the_next_is_the_session_persons() {
    let a = crate::remember::person_id("A");
    for (on, next) in [(true, Some(a.clone())), (false, None)] {
        let got = session_lines(
            &format!("session-spoken-{on}"),
            on,
            vec![
                said("I like green tea.", vec![("f1", false)]),
                said("I prefer coffee.", vec![("f1", false), ("f2", true)]),
                said(
                    "My sister is called Lan.",
                    vec![("f1", false), ("f2", false)],
                ),
            ],
            a_matched,
            known_unchanged,
            session_answers(3),
        )
        .await;
        assert_eq!(
            whose_lines(
                &got,
                &[
                    "I like green tea.",
                    "I prefer coffee.",
                    "My sister is called Lan."
                ]
            ),
            [Some(a.clone()), None, next],
            "{on}"
        );
    }
}

/// The user leaves and an unknown face comes: its line the room's, switch
/// on or off.
#[tokio::test]
async fn the_session_person_gone_and_an_unknown_face_is_the_rooms_either_way() {
    let a = crate::remember::person_id("A");
    fn gone_after_the_first(line: u64) -> Option<bool> {
        (line == 1).then_some(false)
    }
    for on in [true, false] {
        let got = session_lines(
            &format!("session-unknown-{on}"),
            on,
            vec![
                said("I like green tea.", vec![("f1", false)]),
                said("What does she like?", vec![("f2", false)]),
            ],
            gone_after_the_first,
            known_unchanged,
            session_answers(2),
        )
        .await;
        assert_eq!(
            whose_lines(&got, &["I like green tea.", "What does she like?"]),
            [Some(a.clone()), None],
            "{on}"
        );
    }
}

/// The user leaves and B, enrolled, is taken alone by the eyes: B's line is
/// B's, switch on or off.
#[tokio::test]
async fn the_session_person_gone_and_b_alone_is_bs_either_way() {
    let (a, b) = (
        crate::remember::person_id("A"),
        crate::remember::person_id("B"),
    );
    fn b_from_the_second(line: u64, path: &std::path::Path) {
        if line == 2 {
            crate::eyes_known::name(path, "B", None);
            crate::eyes_known::face(path, Some("f2"));
        }
    }
    for on in [true, false] {
        let got = session_lines(
            &format!("session-b-{on}"),
            on,
            vec![
                said("I like green tea.", vec![("f1", false)]),
                said("I like black tea.", vec![("f2", false)]),
            ],
            a_matched,
            b_from_the_second,
            session_answers(2),
        )
        .await;
        assert_eq!(
            whose_lines(&got, &["I like green tea.", "I like black tea."]),
            [Some(a.clone()), Some(b.clone())],
            "{on}"
        );
    }
}

/// A guest's room conversation, then the user comes with the guest still in
/// view: the user's silent-mouthed line the room's either way (the session
/// waits); their line seen said by them, theirs either way; then, the guest
/// silent beside them, theirs only with the switch.
#[tokio::test]
async fn a_guests_session_holds_the_user_until_they_are_seen_speaking() {
    let a = crate::remember::person_id("A");
    fn after_the_guest(line: u64) -> Option<bool> {
        (line > 1).then_some(false)
    }
    for (on, last) in [(true, Some(a.clone())), (false, None)] {
        let got = session_lines(
            &format!("session-guest-{on}"),
            on,
            vec![
                said("Is it raining?", vec![("f2", false)]),
                said("I like green tea.", vec![("f1", false), ("f2", false)]),
                said(
                    "My sister is called Lan.",
                    vec![("f1", true), ("f2", false)],
                ),
                said("I prefer oolong.", vec![("f1", false), ("f2", false)]),
            ],
            after_the_guest,
            known_unchanged,
            session_answers(4),
        )
        .await;
        assert_eq!(
            whose_lines(
                &got,
                &[
                    "Is it raining?",
                    "I like green tea.",
                    "My sister is called Lan.",
                    "I prefer oolong."
                ]
            ),
            [None, None, Some(a.clone()), last],
            "{on}"
        );
    }
}

/// 2 min quiet ends a guest's room session: the user's line after it, the
/// guest's face silent beside them, begins their own session with the
/// switch, and is the room's without.
#[tokio::test]
async fn two_minutes_quiet_ends_a_guests_session() {
    let a = crate::remember::person_id("A");
    fn after_the_guest(line: u64) -> Option<bool> {
        (line > 1).then_some(false)
    }
    for (on, want) in [(true, Some(a.clone())), (false, None)] {
        let got = session_lines(
            &format!("session-quiet-{on}"),
            on,
            vec![
                said("Is it raining?", vec![("f2", false)]),
                (
                    "I like green tea.".to_owned(),
                    vec![("f1", false), ("f2", false)],
                    crate::memory_scope::NO_FACE_QUIET.as_secs(),
                ),
            ],
            after_the_guest,
            known_unchanged,
            session_answers(2),
        )
        .await;
        assert_eq!(
            whose_lines(&got, &["Is it raining?", "I like green tea."]),
            [None, want],
            "{on}"
        );
    }
}

/// Privacy on: the line is the room's, switch on or off; the session is
/// over, and the user's next line, the camera back and the user alone,
/// begins another.
#[tokio::test]
async fn privacy_on_makes_the_line_the_rooms_either_way() {
    let a = crate::remember::person_id("A");
    for on in [true, false] {
        PRIVACY_AT.with(|at| at.set(2));
        let got = session_lines(
            &format!("session-privacy-{on}"),
            on,
            vec![
                said("I like green tea.", vec![("f1", false)]),
                said(
                    "My sister is called Lan.",
                    vec![("f1", false), ("f2", false)],
                ),
            ],
            a_matched,
            known_unchanged,
            session_answers(2),
        )
        .await;
        assert_eq!(
            whose_lines(&got, &["I like green tea.", "My sister is called Lan."]),
            [Some(a.clone()), None],
            "{on}"
        );
    }
}

/// The seat swap (the memory owner's choice "B with 5s", 23 Nov): with
/// `PAI_SESSION_PERSON` on, the eyes follow a new face (`f2`) in the user's
/// seat only within `who::FOLLOW_GAP` (5 s) of their last sighting. Past it
/// the eyes name nobody on it, so its silent line, another face beside it,
/// is the room's, the switch on or off.
#[tokio::test]
async fn a_new_face_in_the_users_seat_past_the_follow_gap_is_the_rooms() {
    let a = crate::remember::person_id("A");
    fn gone_after_the_first(line: u64) -> Option<bool> {
        (line == 1).then_some(false)
    }
    for on in [true, false] {
        let got = session_lines(
            &format!("session-seat-swap-{on}"),
            on,
            vec![
                said("I like green tea.", vec![("f1", false)]),
                said("I like black tea.", vec![("f2", false), ("f3", false)]),
            ],
            gone_after_the_first,
            known_unchanged,
            session_answers(2),
        )
        .await;
        assert_eq!(
            whose_lines(&got, &["I like green tea.", "I like black tea."]),
            [Some(a.clone()), None],
            "{on}"
        );
    }
}

// #8570 S1a/S1b: a forget, a correction, `forget_everything` and
// `forget_my_face` on a line theirs by their face alone in view, the mouth
// not read. Every test runs with the private room off, so it never passes
// by the private room's yes.

// A `set_role` or `end_role` on a line theirs by their face alone in view,
// the mouth not seen, runs on the request itself: no hold, no question, no
// new words (the owner, #10529).

/// `PAI_MEMORY_GUEST_MARKED` (#8639) for this thread; put back, the marks
/// forgotten, when dropped (a red assertion included).
struct GuestSwitch;

impl GuestSwitch {
    fn set(on: bool) -> Self {
        crate::remember::guest::set_on_for_test(Some(on));
        Self
    }
}

impl Drop for GuestSwitch {
    fn drop(&mut self) {
        crate::remember::guest::set_on_for_test(None);
    }
}

/// The memory owner's call of 30 Nov (15:1x on #8903), "Mine, unless
/// stranger is seen": the known person's face and an unknown face in view,
/// the unknown face seen speaking the line. It is the guest's: the room's,
/// marked a guest's for the room's memory, never the known person's, inside
/// their session or not. The known person's line before it stays theirs,
/// unmarked.
#[tokio::test]
async fn an_unknown_face_seen_speaking_beside_the_known_one_is_the_guests_marked_for_the_room() {
    let a = crate::remember::person_id("A");
    for session in [true, false] {
        let _guest = GuestSwitch::set(true);
        crate::remember::guest::set_names_for_test(&["A"]);
        let got = session_lines(
            &format!("guest-seen-{session}"),
            session,
            vec![
                said("I like green tea.", vec![("f1", false)]),
                said(
                    "My dog is called Biscuit.",
                    vec![("f1", false), ("f2", true)],
                ),
            ],
            a_matched,
            known_unchanged,
            session_answers(2),
        )
        .await;
        assert_eq!(
            whose_lines(&got, &["I like green tea.", "My dog is called Biscuit."]),
            [Some(a.clone()), None],
            "session {session}"
        );
        assert!(
            !crate::remember::guest::line(1),
            "the known person's own line, unmarked: session {session}"
        );
        assert!(
            crate::remember::guest::line(2),
            "the unknown face seen saying it: a guest's, session {session}"
        );
    }
}

/// "Mine, unless stranger is seen": the known person's face and an unknown
/// face in view, no face seen speaking the line. It is the known person's
/// inside their session (the session person's rule), the room's outside it
/// as today, and a guest's either way never: no mark, not even one left by
/// an earlier line of the same request id.
#[tokio::test]
async fn a_line_no_face_was_seen_speaking_beside_the_known_one_carries_no_guest_mark() {
    let a = crate::remember::person_id("A");
    for (session, want) in [(true, Some(a.clone())), (false, None)] {
        let _guest = GuestSwitch::set(true);
        crate::remember::guest::mark_line(2, true);
        let got = session_lines(
            &format!("guest-unseen-{session}"),
            session,
            vec![
                said("I like green tea.", vec![("f1", false)]),
                said(
                    "My sister is called Lan.",
                    vec![("f1", false), ("f2", false)],
                ),
            ],
            a_matched,
            known_unchanged,
            session_answers(2),
        )
        .await;
        assert_eq!(
            whose_lines(&got, &["I like green tea.", "My sister is called Lan."]),
            [Some(a.clone()), want],
            "session {session}"
        );
        assert!(
            !crate::remember::guest::line(2),
            "no face not theirs seen saying it: no guest mark, session {session}"
        );
    }
}

/// An unknown face seen speaking with no known face in view beside it (the
/// known person's face gone from the looks, or never there): the room's,
/// unmarked, as the first builder's option b keeps it (an owner the eyes
/// miss is never a guest).
#[tokio::test]
async fn an_unknown_face_seen_speaking_with_no_known_face_in_view_is_no_guest() {
    fn gone_after_the_first(line: u64) -> Option<bool> {
        (line == 1).then_some(false)
    }
    for (named, why) in [
        (
            a_matched as NamedBy,
            "the known person named, their face not in the looks",
        ),
        (gone_after_the_first as NamedBy, "nobody known named"),
    ] {
        let _guest = GuestSwitch::set(true);
        let got = session_lines(
            &format!("guest-alone-{why}"),
            true,
            vec![
                said("I like green tea.", vec![("f1", false)]),
                said("My dog is called Biscuit.", vec![("f2", true)]),
            ],
            named,
            known_unchanged,
            session_answers(2),
        )
        .await;
        assert_eq!(
            whose_lines(&got, &["My dog is called Biscuit."]),
            [None],
            "{why}"
        );
        assert!(!crate::remember::guest::line(2), "{why}");
    }
}

/// With the switch off, a line the unknown face is seen speaking beside the
/// known one is the room's as today, and no line is a guest's.
#[tokio::test]
async fn with_the_guest_switch_off_a_seen_unknown_speaker_marks_nothing() {
    let _guest = GuestSwitch::set(false);
    let got = session_lines(
        "guest-off",
        true,
        vec![
            said("I like green tea.", vec![("f1", false)]),
            said(
                "My dog is called Biscuit.",
                vec![("f1", false), ("f2", true)],
            ),
        ],
        a_matched,
        known_unchanged,
        session_answers(2),
    )
    .await;
    assert_eq!(
        whose_lines(&got, &["I like green tea.", "My dog is called Biscuit."]),
        [Some(crate::remember::person_id("A")), None]
    );
    assert!(!crate::remember::guest::line(1));
    assert!(!crate::remember::guest::line(2));
}

/// The guest's line of [`an_unknown_face_seen_speaking_beside_the_known_one_is_the_guests_marked_for_the_room`]
/// after A's own, inside A's session, with the eyes' names `names`, f1's
/// and f2's mouths read as `mouths` says (speaking or still), `corners`'s
/// by its corners, and the face cache naming by `named`: whether line 2 is
/// marked a guest's.
async fn guest_line_marked(
    what: &str,
    names: &[&str],
    mouths: (bool, bool),
    corners: Option<&'static str>,
    named: NamedBy,
) -> bool {
    let _guest = GuestSwitch::set(true);
    crate::remember::guest::set_names_for_test(names);
    CORNERS.with(|face| face.set(corners));
    session_lines(
        what,
        true,
        vec![
            said("I like green tea.", vec![("f1", false)]),
            said(
                "My dog is called Biscuit.",
                vec![("f1", mouths.0), ("f2", mouths.1)],
            ),
        ],
        named,
        known_unchanged,
        session_answers(2),
    )
    .await;
    crate::remember::guest::line(2)
}

/// The Reviewer-lead's P3 1 on #8903: the eyes name only the one known, so
/// an enrolled household member whose print fails beside the owner looks a
/// stranger. With anyone but A enrolled, or the eyes' names not read yet,
/// the unmatched face seen speaking may be theirs: no guest mark, so their
/// keep never expires as a guest's. A alone enrolled: a guest's, as before.
#[tokio::test]
async fn an_unmatched_face_is_no_guest_while_another_is_enrolled_or_the_names_are_unread() {
    for (names, want) in [
        (&["A", "B"][..], false),
        (&[][..], false),
        (&["A"][..], true),
    ] {
        let got = guest_line_marked(
            &format!("guest-enrolled-{}", names.len()),
            names,
            (false, true),
            None,
            a_matched,
        )
        .await;
        assert_eq!(got, want, "enrolled {names:?}");
    }
}

/// The Reviewer-lead's P3 2 on #8903: the product's eyes mesh the largest
/// face only, so a larger guest's moving mouth beside A's says nothing of
/// A's. A guest's mark needs A's own mouth read still by the mesh and never
/// speaking: A's mouth read still by its corners only, or A's face read
/// speaking too, leaves the line unmarked.
#[tokio::test]
async fn a_guests_moving_mouth_marks_no_guest_unless_the_known_face_is_read_still_by_the_mesh() {
    for (mouths, corners, want, why) in [
        (
            (false, true),
            Some("f1"),
            false,
            "A's mouth read by its corners only",
        ),
        ((true, true), None, false, "A's face read speaking too"),
        (
            (false, true),
            None,
            true,
            "A's mouth read still by the mesh",
        ),
    ] {
        let got = guest_line_marked(
            &format!("guest-mouth-{want}-{}", corners.is_some()),
            &["A"],
            mouths,
            corners,
            a_matched,
        )
        .await;
        assert_eq!(got, want, "{why}");
    }
}

/// The Reviewer-lead's P3 3 on #8903: "a fresh known face". A's name held
/// by the eyes or `PAI_FACE_STICKY` past a miss, not a fresh match, is
/// unsure: a face seen speaking beside it marks no guest.
#[tokio::test]
async fn a_name_held_sticky_beside_a_speaking_face_marks_no_guest() {
    fn held_after_the_first(line: u64) -> Option<bool> {
        Some(line > 1)
    }
    assert!(
        !guest_line_marked(
            "guest-sticky",
            &["A"],
            (false, true),
            None,
            held_after_the_first
        )
        .await
    );
}

/// Both desk overrides are thread-local. The blocking worker must see the
/// same switches as the turn so keeps_for waits for the late look when
/// keeper_within reaches its deadline first. Clear them before worker reuse.
struct OwnerAwaySwitches;

impl OwnerAwaySwitches {
    fn set(away: bool) -> Self {
        crate::at_desk::set_on_for_test(true);
        crate::at_desk::set_owner_away_for_test(away);
        Self
    }
}

impl Drop for OwnerAwaySwitches {
    fn drop(&mut self) {
        crate::at_desk::set_owner_away_for_test(false);
        crate::at_desk::set_on_for_test(false);
    }
}

/// One "remember" line under `PAI_DESK_OWNER_HOLD`, with
/// `PAI_OWNER_AWAY_KEEP` as `away` (#9374): the owner, A, named at the
/// desk before it and the cache cold, so the line is admitted as the room's
/// and looks later. `another` is the one-face rule's tracker (`None`: the
/// rule off) and whether it heard another voice; with `named_late` the eyes
/// name A while it is said; `in_view` the faces in each look. Whose scope
/// its keep reaches once the late look is recorded
/// (`ScopeLease::keeps_for`), as the memory route reads it.
async fn owner_away_line(
    what: &str,
    away: bool,
    another: Option<bool>,
    named_late: bool,
    in_view: Vec<(&'static str, bool)>,
) -> Vec<Option<String>> {
    let a = crate::remember::person_id("A");
    let _switches = OwnerAwaySwitches::set(away);
    crate::known_faces::owner_for_test(Some(Some("A".into())));
    let eyes = Arc::new(SpeakingFaces::default());
    let path = known_file(what, &eyes);
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Lamp, remember my passport is in the drawer.".to_owned())].into()),
        chats: Mutex::new([vec![text("Got it."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let cache = Arc::new(FaceCache::default());
    let engine = engine
        .with_memory_scope(
            pai_turn_owner::BootId::new([43; 16]).unwrap(),
            cache.clone(),
        )
        .seeing_who_speaks(eyes.clone(), path.clone())
        .scoping_by_sight(true);
    let engine = match another {
        Some(heard) => engine.scoping_by_one_face(Arc::new(AtomicBool::new(heard))),
        None => engine,
    };
    let mut engine = engine;
    engine.memory_camera(true, 1);
    // Cold: nobody is named by the cache at the line's start.
    cache.cold_since(Instant::now() - Duration::from_secs(1));
    // The owner named at the desk, alone, before the line: after the
    // camera's privacy change above, which forgets the desk.
    crate::at_desk::forget();
    crate::at_desk::saw(Some(&a), false, Some(1));
    let done = Arc::new(AtomicBool::new(false));
    let feeder = feed_faces(eyes, in_view, &[], None, BOOT, done.clone());
    engine.submit(start(1));
    if named_late {
        cache.replace(
            cache.begin_refresh(),
            crate::known_faces::FaceObservation::read(&path),
        );
    }
    engine.submit(audio(1, 1));
    tokio::time::sleep(Duration::from_millis(40)).await;
    engine.submit(end(1));
    let lease = engine.memory_lease().unwrap();
    turn(&mut engine).await;
    let keeps = tokio::task::spawn_blocking(move || {
        let _switches = OwnerAwaySwitches::set(away);
        let _ = lease.keeper_within(KEEPER_WAIT);
        lease.keeps_for(crate::remember::REMEMBER)
    })
    .await
    .unwrap();
    done.store(true, Ordering::Release);
    feeder.join().unwrap();
    clean(&path);
    crate::at_desk::forget();
    crate::known_faces::owner_for_test(None);
    vec![keeps]
}

/// `PAI_OWNER_AWAY_KEEP` (#9374): the owner named at the desk turns away
/// and a line with no face named for it asks for a keep. The late look's
/// latch keeps it for the owner, with the one-face rule's tracker there and
/// no other voice heard. With no tracker (`PAI_PERSON_SCOPE_ONE_FACE` off)
/// it fails closed (Seventh's P1 on #9382); another voice heard, a face named
/// late but another face seen speaking it (his P2), or the switch off: the
/// room's.
#[test]
fn a_line_with_no_face_named_keeps_for_the_owner_away_only_where_nothing_else_spoke() {
    let _desk = crate::at_desk::TEST_DESK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let a = crate::remember::person_id("A");
    for (what, away, another, named_late, in_view, expected) in [
        ("away", true, Some(false), false, vec![], Some(a.clone())),
        ("away-off", false, Some(false), false, vec![], None),
        ("away-no-tracker", true, None, false, vec![], None),
        ("away-another-voice", true, Some(true), false, vec![], None),
        (
            "away-another-face",
            true,
            Some(false),
            true,
            vec![("f1", false), ("f2", true)],
            None,
        ),
    ] {
        let keeps = runtime.block_on(owner_away_line(what, away, another, named_late, in_view));
        assert_eq!(keeps, [expected], "{what}");
    }
}

/// `PAI_CONVERSATION_CARRIED_MEMORY` needs A's own face the one face in
/// view through the carried line, as a lone known face's read does: A seen
/// saying the line before, then gone as an off-camera voice asks at once,
/// within `CARRY_UNSEEN_WITHIN`, is carried but never read as A's (Jarvis's
/// P2 on #5842: A walked out). A's face still silent alone in view: read as
/// A's.
#[tokio::test]
async fn with_carried_memory_a_carried_line_with_their_face_gone_is_not_theirs() {
    let a = crate::remember::person_id("A");
    fn left(request: u64, known: &std::path::Path) {
        // Her face gone: the eyes write their known answer no more.
        if request == 2 {
            crate::eyes_known::nobody(known);
        }
    }
    fn stays(_: u64, _: &std::path::Path) {}
    type Faces = fn(u64, &std::path::Path);
    let cases = [
        ("cm-face-gone", vec![], left as Faces, false),
        ("cm-face-in-view", vec![("f1", false)], stays, true),
    ];
    for (what, in_view, faces, theirs) in cases {
        let mut chats = vec![vec![
            text("Garden centre on Saturday, noted."),
            Ok(ChatEvent::Done),
        ]];
        chats.extend(recall_doctor());
        CARRIED_MEMORY.with(|on| on.set(true));
        let got = lines_known(
            what,
            vec![
                (
                    "I'm going to the garden centre on Saturday.".to_owned(),
                    vec![("f1", true)],
                    0,
                ),
                (
                    "Lamp, what did I say about my doctor?".to_owned(),
                    in_view,
                    0,
                ),
            ],
            chats,
            (BOOT, true, true),
            None,
            Some(true),
            true,
            true,
            None,
            Voice::Judged,
            (false, &[]),
            faces,
            (false, None),
        )
        .await;
        assert_eq!(
            got.asked[1].as_ref() == Some(&a) && !got.held_each[1],
            theirs,
            "{what}: {:?}, held {:?}",
            got.asked,
            got.held_each
        );
    }
}

/// A line with words that no rule judged (a short sound, held) is still
/// the room's when it answers cut words in its place: only a line with no
/// words of its own adds no doubt to whose they are.
#[tokio::test]
async fn with_carried_memory_cut_words_answered_by_a_held_line_with_words_are_the_rooms() {
    let a = crate::remember::person_id("A");
    let got = carried_ask_cut_by("cm-cut-held", "¿Qué?", true, None).await;
    assert!(
        got.asked.last() != Some(&Some(a)) || got.held_each.last() == Some(&true),
        "never read as A's: {:?}, held {:?}",
        got.asked,
        got.held_each
    );
}
