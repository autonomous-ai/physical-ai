//! Who is at the lamp, on `--faces=who`: the eyes' own recogniser (SFace), print store and who service, on the lamp's picture. The voice
//! asks it on the run's bus as it asks the eyes on a lamp (#10152): `eyes/who` for each ask, `eyes/known` for its waits on who is known.
//! Both are private services that take the developer's own processes (`pai_bus::Writer::same_user`; on a Mac, where no kernel names a
//! caller, by the caller's reply socket, `docs/bus.md` "On a developer's machine").
//!
//! This is the one part of `--faces` that keeps anything about a person, so it is the only one that needs its own word. With it, the real
//! voice's `remember_my_face` and `forget_my_face` work as they do on a lamp: the person asks, the lamp takes a few prints of the one face
//! in front of it (128 numbers each, never a picture: no camera frame is written anywhere), and says who it is. Without it nothing is kept.
//! The prints are in `DIR/faces/people.json` (0600), on the developer's own computer, and `pai-sim forget-faces DIR` removes them (and the
//! rest of `DIR/faces`) with one command. The pictures are read from `sight.jpg`, which the camera already keeps and removes as it always has.
use pai_bus::{
    Bus, Writer,
    service::{Request, Server},
};
use pai_eyes::bus_out::Ids;
use pai_eyes::who::{
    Ask, Held, NEAR_ENOUGH, NotTaken, People, RECOGNISE_EVERY, REFOUND_RETRY, Refused, Remembered,
    Taking, ask_of, plain_name,
};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// The voice's word that it has eyes to ask (`pai-voice`'s `known_faces::ENVIRONMENT`; the simulator does not link the voice): its
/// presence turns the face asks on, and its value, the old socket's path, is no longer read (#10152).
pub const ENVIRONMENT: &str = "PAI_EYES_WHO_SOCKET";

/// The voice's environment without the eyes, for a run where recognition did not start: told of eyes nothing serves, the voice would
/// offer `remember_my_face`, `forget_my_face` and "who is there" and each would fail.
pub fn not_told(set: &mut Vec<(String, String)>) {
    set.retain(|(name, _)| name != ENVIRONMENT);
}

/// The folder the prints are in, under the lamp's folder.
pub fn folder(dir: &Path) -> PathBuf {
    dir.join("faces")
}

/// What the voice is told in [`ENVIRONMENT`]: the old socket's path, which nothing serves; the voice asks the run's bus.
pub fn socket_of(dir: &Path) -> PathBuf {
    folder(dir).join("who.sock")
}

/// `pai-sim forget-faces DIR`: removes every print, name and file `--faces=who` kept. Nothing else of the lamp's folder is touched.
pub fn forget_all(dir: &Path) -> std::io::Result<bool> {
    let folder = folder(dir);
    match std::fs::remove_dir_all(&folder) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// How long a known face is said to be at the lamp after the last match, as the eyes say it.
const KNOWN_FOR: Duration = Duration::from_secs(3);

/// What one look gives the recognition: the faces' heights as shares of the picture's, which of them is the largest and, only if
/// asked for, its print.
pub struct Seen<'a> {
    pub heights: &'a [f32],
    pub nearest: Option<usize>,
    pub print: &'a mut dyn FnMut() -> Option<Vec<f32>>,
}

/// The most calls taken from each service in a turn, as the eyes take them.
const MOST_CALLS: usize = 16;

pub struct Recognition {
    people: People,
    /// `eyes/who`: each ask, as on a lamp.
    asks: Server,
    /// `eyes/known`: the voice's waits for who is known.
    waits: Server,
    /// The one known, as the eyes answer `{"known":true}` (`pai_eyes::known_now`), in memory only.
    known: pai_eyes::known_now::KnownNow,
    /// The waits held (`{"known_wait":REV}`), each answered at a change or the heartbeat, as the eyes answer them.
    waiters: pai_eyes::known_now::Waiters<Request>,
    /// Whether the one known was in view all along since their print was read, as the eyes judge it.
    held: Held,
    taking: Option<(Taking, Request)>,
    here: Option<(String, f32, Instant)>,
    printed_at: Option<Instant>,
}

impl Recognition {
    /// The folder made 0700, the people file opened (made on the first print), `eyes/who` and `eyes/known` bound on the bus at
    /// `bus_root`.
    pub fn open(dir: &Path, bus_root: &Path) -> Result<Recognition, String> {
        use std::os::unix::fs::DirBuilderExt;
        let folder = folder(dir);
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?;
        let people = People::open(folder.join("people.json"))
            .map_err(|e| e.to_string())?
            .with_stable_ids(true);
        let bus = Bus::new(bus_root).map_err(|error| format!("{}: {error}", bus_root.display()))?;
        let bind = |service, type_name| {
            Server::bind_private(&bus, service, type_name, "eyes", &[Writer::same_user()])
                .map_err(|error| format!("{service} on {}: {error}", bus_root.display()))
        };
        Ok(Recognition {
            people,
            asks: bind(pai_msgs::known::WHO_SERVICE, pai_msgs::known::WHO_TYPE)?,
            waits: bind(pai_msgs::known::KNOWN_SERVICE, pai_msgs::known::KNOWN_TYPE)?,
            known: pai_eyes::known_now::KnownNow::default(),
            waiters: pai_eyes::known_now::Waiters::default(),
            held: Held::new(true),
            taking: None,
            here: None,
            printed_at: None,
        })
    }

    /// Whether a print is wanted from this look (to remember someone, or to say who is there again).
    pub fn wants_print(&self) -> bool {
        // As the eyes: sooner while the name is held by the place alone.
        let every = match self.held.by_place() {
            true => REFOUND_RETRY,
            false => RECOGNISE_EVERY,
        };
        self.taking.is_some() || self.printed_at.is_none_or(|at| at.elapsed() >= every)
    }

    /// One turn, every tick: the calls that came in, then the look (`None`: no new picture) and whether the camera is open. `ids`
    /// has the passing ids of that look, and the prints of those who are or were here.
    pub fn turn(&mut self, ids: &mut Ids, look: Option<Seen<'_>>, camera_open: bool) {
        if !camera_open {
            ids.forget_prints();
            // As the eyes: nobody is known, and no name held, while they can't see.
            if self.here.take().is_some() {
                self.held.let_go();
                self.known.keep(None, None, None);
            }
        }
        for _ in 0..MOST_CALLS {
            let Ok(Some(call)) = self.asks.recv(Duration::ZERO) else {
                break;
            };
            self.asked(call, ids);
        }
        for _ in 0..MOST_CALLS {
            let Ok(Some(call)) = self.waits.recv(Duration::ZERO) else {
                break;
            };
            self.wait(call);
        }
        if let Some(look) = look {
            self.looked(look, ids);
        } else if let Some((taking, call)) = self.taking.take() {
            if !camera_open {
                reply(
                    &mut self.asks,
                    call,
                    serde_json::json!({"error": "eyes_shut"}),
                );
            } else if let Some(why) = taking.given_up(pai_ipc::monotonic_us()) {
                reply(
                    &mut self.asks,
                    call,
                    serde_json::json!({"error": why.code()}),
                );
            } else {
                self.taking = Some((taking, call));
            }
        }
        if self
            .here
            .as_ref()
            .is_some_and(|(_, _, at)| at.elapsed() >= KNOWN_FOR)
        {
            self.here = None;
            self.held.let_go();
            self.known.keep(None, None, None);
        }
        self.known.goes_by_place(self.held.by_place());
        let waits = &mut self.waits;
        self.waiters
            .turn(&self.known, Instant::now(), &mut |call, said| {
                reply(waits, call, answered(&said));
            });
        // No answer is given again: who is known may have changed since.
        self.asks.forget_kept();
        self.waits.forget_kept();
    }

    /// A wait for who is known (`{"known_wait":REV}`), held as the eyes hold it; anything else on `eyes/known` is not understood.
    fn wait(&mut self, call: Request) {
        let ask = serde_json::to_vec(&call.body)
            .ok()
            .and_then(|line| ask_of(&line));
        let Some(Ask::KnownWait(after)) = ask else {
            reply(
                &mut self.waits,
                call,
                serde_json::json!({"error": "not_understood"}),
            );
            return;
        };
        let waits = &mut self.waits;
        if let Err(call) = self.waiters.add(
            call,
            pai_eyes::known_now::Of::Voice,
            after,
            &self.known,
            Instant::now(),
            &mut |call, said| reply(waits, call, answered(&said)),
        ) {
            reply(&mut self.waits, call, serde_json::json!({"error": "busy"}));
        }
    }

    fn looked(&mut self, look: Seen<'_>, ids: &mut Ids) {
        let near = look.heights.iter().filter(|h| **h >= NEAR_ENOUGH).count();
        let in_view = |id: &str| {
            let number = id.strip_prefix('f').and_then(|number| number.parse().ok());
            number.is_some_and(|number| ids.index_of(number).is_some())
        };
        self.held.looked(in_view, near > 0);
        let due = [ids.unprinted(look.heights), ids.may_speak(look.heights)];
        let is_due = look.nearest.is_some() && due.contains(&look.nearest);
        let print = if near >= 1 && (is_due || self.wants_print()) {
            self.printed_at = Some(Instant::now());
            (look.print)()
        } else {
            None
        };
        if let (Some(index), Some(print)) = (look.nearest, &print) {
            ids.printed_at(index, print);
        }
        if let Some((mut taking, call)) = self.taking.take() {
            taking.look(look.heights, print.clone());
            let now_us = pai_ipc::monotonic_us();
            if let Some(prints) = taking.taken() {
                let now = unix_now();
                let kept = match taking.one_face {
                    None => self
                        .people
                        .remember(&taking.name, prints, now)
                        .map(Remembered::plain)
                        .map_err(|error| Refused::Store(error.to_string())),
                    Some(replace) if taking.known_only => self.people.remember_one_known_only(
                        &taking.name,
                        prints,
                        now,
                        replace,
                        taking.apart,
                    ),
                    Some(replace) => self.people.remember_one_replacing(
                        &taking.name,
                        prints,
                        now,
                        replace,
                        taking.apart,
                    ),
                };
                reply(&mut self.asks, call, kept_reply(kept));
                self.printed_at = None;
            } else if let Some(why) = taking.given_up(now_us) {
                reply(
                    &mut self.asks,
                    call,
                    serde_json::json!({"error": why.code()}),
                );
            } else {
                self.taking = Some((taking, call));
            }
        }
        // Who is there: the near face's print against the kept ones, answered to `{"known":true}` as the eyes answer it.
        if near == 1
            && let Some(print) = print
        {
            match self.people.who(&print) {
                Some((name, likeness)) => {
                    let id = self.people.id_of(&name);
                    let face = look.nearest.and_then(|index| ids.id_at(index));
                    let face = face.map(|id| format!("f{id}"));
                    self.known.keep(Some(&name), id.as_deref(), face.as_deref());
                    self.held.matched_print(Instant::now(), face, &print);
                    self.here = Some((name, likeness, Instant::now()));
                }
                None => {
                    self.here = None;
                    self.held.let_go();
                    self.known.keep(None, None, None);
                }
            }
        }
        // Nobody near, or two: a known name already said is held for [`KNOWN_FOR`], then let go, in `turn`.
    }

    /// One call on `eyes/who`: its body as a line of the old socket, answered at once or, for a remember, when the prints are taken.
    fn asked(&mut self, call: Request, ids: &mut Ids) {
        let ask = serde_json::to_vec(&call.body)
            .ok()
            .and_then(|line| ask_of(&line));
        let ask = match ask.map(|ask| ask.of_theirs(&self.people)).transpose() {
            Ok(ask) => ask,
            Err(answer) => return reply(&mut self.asks, call, answer),
        };
        let answer = match ask {
            Some(Ask::Who) => match &self.here {
                Some((name, likeness, _)) => serde_json::json!({"who": name, "likeness": likeness}),
                None => serde_json::json!({"who": null}),
            },
            Some(Ask::List) => serde_json::json!({"people": self.people.names()}),
            // The one known, as the eyes answer the voice (#10152).
            Some(Ask::Known) => answered(&self.known.answer(Instant::now())),
            Some(Ask::Forget(name)) => match self.people.forget(&name) {
                Ok(forgot) if forgot.forgot => {
                    ids.forget_prints();
                    self.here = None;
                    self.held.let_go();
                    self.known.keep(None, None, None);
                    serde_json::json!({"forgot": true})
                }
                Ok(_) => serde_json::json!({"error": "not_known"}),
                Err(error) => serde_json::json!({"error": error.to_string()}),
            },
            Some(Ask::Remember(_) | Ask::RememberOne { .. }) if self.taking.is_some() => {
                serde_json::json!({"error": "busy"})
            }
            Some(Ask::Remember(name)) => return self.take(name, None, false, call),
            Some(Ask::RememberOne {
                name,
                replace,
                apart,
                known_only,
                of,
            }) => match of.map(|said| ids.print_of(&said)) {
                // As the eyes answer: no print of theirs from before they said it.
                Some(None) => serde_json::json!({"error": NotTaken::NotThem.code()}),
                of => {
                    return self.take(name, Some((replace, known_only, of.flatten())), apart, call);
                }
            },
            // The waits are `eyes/known`'s, as on a lamp.
            Some(Ask::KnownWait(_)) => serde_json::json!({"error": "not_understood"}),
            // The speaker-bound, photo and visits asks are the product's; the simulator keeps none of them.
            Some(_) | None => serde_json::json!({"error": "not_in_the_simulator"}),
        };
        reply(&mut self.asks, call, answer);
    }

    fn take(
        &mut self,
        name: String,
        one_face: Option<(bool, bool, Option<Vec<f32>>)>,
        apart: bool,
        call: Request,
    ) {
        let Some(name) = plain_name(&name) else {
            reply(
                &mut self.asks,
                call,
                serde_json::json!({"error": "not_a_name"}),
            );
            return;
        };
        let mut taking = Taking::new(name, pai_ipc::monotonic_us());
        if let Some((replace, known_only, of)) = one_face {
            taking.one_face = Some(replace);
            (taking.known_only, taking.of) = (known_only, of);
        }
        taking.apart = apart;
        self.taking = Some((taking, call));
    }
}

/// `value` as the reply to `call`; a caller gone changes nothing here.
fn reply(service: &mut Server, call: Request, value: serde_json::Value) {
    let _ = service.reply(call, Ok(value));
}

/// A wait's answer as the voice reads it.
fn answered(said: &pai_msgs::known::KnownAnswer) -> serde_json::Value {
    serde_json::to_value(said).unwrap_or_else(|_| serde_json::json!({"error": "not_understood"}))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// The eyes' reply for a remembering, in the words the voice reads.
fn kept_reply(kept: Result<Remembered, Refused>) -> serde_json::Value {
    match kept {
        Ok(kept) => kept.answer(false),
        Err(Refused::KnownAs(known)) => serde_json::json!({"error": "known_as", "known_as": known}),
        Err(Refused::NearTo(near)) => serde_json::json!({"error": "near_to", "near_to": near}),
        Err(Refused::NotLikeThem) => serde_json::json!({"error": "not_like_them"}),
        Err(Refused::NotAName) => serde_json::json!({"error": "not_a_name"}),
        Err(Refused::Store(error)) => serde_json::json!({"error": error}),
        Err(Refused::NotKnown) => serde_json::json!({"error": "not_known"}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A synthetic print (no face, no picture): 128 numbers from a seed, of length one as a recogniser's are.
    fn print_of(seed: f32) -> Vec<f32> {
        let raw: Vec<f32> = (0..128).map(|i| ((i as f32 + 1.0) * seed).sin()).collect();
        let length = raw.iter().map(|v| v * v).sum::<f32>().sqrt();
        raw.iter().map(|v| v / length).collect()
    }

    fn lamp(name: &str) -> PathBuf {
        let dir = crate::test_root().join(format!("lsm-who-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A bus root of the test's own, short enough for a socket's whole path on a Mac.
    fn bus_root() -> PathBuf {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let root = crate::test_root().join(format!(
            "lsw{}_{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    thread_local! {
        /// The eyes' ids of a test's own looks, from one ask to the next.
        static IDS: std::cell::Cell<Ids> = std::cell::Cell::default();
    }

    /// The recognition's turns run here, the look giving the print of `seed`, until `asked` (on its own thread) is done.
    fn turned<T>(recognition: &mut Recognition, seed: f32, asked: std::thread::JoinHandle<T>) -> T {
        let mut give = move || Some(print_of(seed));
        // One face, in one place: its passing id is `f1`, whoever's it is.
        let mut ids = IDS.take();
        // The test does not wait the two seconds between recognitions.
        recognition.printed_at = None;
        for _ in 0..1_000 {
            ids.of(&[[0.4, 0.3, 0.6, 0.6]], pai_ipc::monotonic_us());
            recognition.turn(
                &mut ids,
                Some(Seen {
                    heights: &[0.3],
                    nearest: Some(0),
                    print: &mut give,
                }),
                true,
            );
            if asked.is_finished() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        IDS.set(ids);
        asked.join().unwrap()
    }

    /// Asks as the voice asks, on the bus's `eyes/who` (`pai_ipc::eyes_who::ask`), the recognition's turns running here.
    fn ask(recognition: &mut Recognition, root: &Path, line: &str, seed: f32) -> String {
        let (root, body) = (
            root.to_owned(),
            serde_json::from_str::<serde_json::Value>(line).unwrap(),
        );
        let client = std::thread::spawn(move || {
            pai_ipc::eyes_who::ask(&root, "voice", &body, Duration::from_secs(5)).map_or_else(
                |error| format!("error {error}"),
                |answer| answer.to_string(),
            )
        });
        turned(recognition, seed, client)
    }

    /// As `pai-act` asks, for the face that said the line and for memory's id of who did.
    #[test]
    fn a_face_is_kept_and_forgotten_for_whoever_said_the_line() {
        let (dir, root) = (lamp("whose"), bus_root());
        let mut recognition = Recognition::open(&dir, &root).unwrap();
        // She is seen, and says it as `f1`.
        let remember = |from_us: u64, to_us: u64| {
            serde_json::json!({"remember": "Ada", "one_face": true,
                "of": {"face": "f1", "from_us": from_us, "to_us": to_us}})
            .to_string()
        };
        let began_us = pai_ipc::monotonic_us();
        let not_seen = ask(&mut recognition, &root, &remember(1, 2), 0.37);
        assert!(not_seen.contains(r#""error":"not_them""#), "{not_seen}");
        let said = remember(began_us, pai_ipc::monotonic_us());
        // Another in her place, with her passing id, isn't kept under her name.
        let another = ask(&mut recognition, &root, &said, 2.9);
        assert!(another.contains(r#""error":"not_them""#), "{another}");
        // She says it again, there herself.
        let began_us = pai_ipc::monotonic_us();
        ask(&mut recognition, &root, r#"{"who":true}"#, 0.37);
        let said = remember(began_us, pai_ipc::monotonic_us());
        let kept = ask(&mut recognition, &root, &said, 0.37);
        assert!(kept.contains(r#""remembered":"Ada""#), "{kept}");
        let theirs = pai_msgs::known::person_id("Ada");
        let forget = format!(r#"{{"theirs":"{theirs}","do":"forget"}}"#);
        let said = ask(&mut recognition, &root, &forget, 0.37);
        assert!(said.contains(r#""forgot":true"#), "{said}");
    }

    /// On every computer the simulator runs on, a Mac too (where the bus takes the developer's own process by its reply socket,
    /// `pai_bus::service::GUESSES_SAME_USER_CALLERS`): the voice's asks and its wait on who is known reach the stand-in, so the voice
    /// knows a face remembered there.
    #[test]
    fn a_face_asked_to_be_remembered_is_known_again_and_forgotten_on_one_command() {
        let (dir, root) = (lamp("round"), bus_root());
        let mut recognition = Recognition::open(&dir, &root).unwrap();
        let said = ask(&mut recognition, &root, r#"{"remember":"Ada"}"#, 0.37);
        assert!(said.contains(r#""remembered":"Ada""#), "{said}");
        let who: serde_json::Value =
            serde_json::from_str(&ask(&mut recognition, &root, r#"{"who":true}"#, 0.37)).unwrap();
        assert_eq!(who["who"], "Ada");
        assert!(who["likeness"].as_f64().unwrap() > 0.99);
        // Asked as the voice asks it, never written to a file (#10152).
        let known = pai_msgs::known::known_answer(&ask(
            &mut recognition,
            &root,
            pai_msgs::known::KNOWN_ASK,
            0.37,
        ))
        .expect("an answer");
        assert_eq!(known.name.as_deref(), Some("Ada"));
        assert!(!folder(&dir).join("known").exists());
        // Waited for as the voice waits (`eyes/known`): the answer at once for a first wait.
        let waiting = root.clone();
        let first = turned(
            &mut recognition,
            0.37,
            std::thread::spawn(move || {
                pai_ipc::eyes_who::wait(&waiting, "voice", None, Duration::from_secs(5)).unwrap()
            }),
        );
        let first = pai_msgs::known::known_answer(&first.to_string()).expect("an answer");
        assert_eq!(first.name.as_deref(), Some("Ada"));
        // Somebody else's print is nobody, and the next wait hears the let-go.
        assert_eq!(
            ask(&mut recognition, &root, r#"{"who":true}"#, 2.9),
            r#"{"who":null}"#
        );
        let waiting = root.clone();
        let rev = first.rev;
        let next = turned(
            &mut recognition,
            2.9,
            std::thread::spawn(move || {
                pai_ipc::eyes_who::wait(&waiting, "voice", rev, Duration::from_secs(5)).unwrap()
            }),
        );
        assert!(
            pai_msgs::known::known_answer(&next.to_string())
                .expect("an answer")
                .name
                .is_none(),
            "{next}"
        );
        assert_eq!(
            ask(&mut recognition, &root, r#"{"list":true}"#, 2.9),
            r#"{"people":["Ada"]}"#
        );
        // Kept on this computer only, owner-only, and numbers only: nothing in the folder is a picture.
        let people = folder(&dir).join("people.json");
        assert_eq!(
            std::fs::metadata(&people).unwrap().permissions().mode() & 0o777,
            0o600
        );
        for entry in std::fs::read_dir(folder(&dir)).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().to_lowercase();
            assert!(!name.ends_with(".jpg") && !name.ends_with(".png"), "{name}");
        }
        drop(recognition);
        assert!(forget_all(&dir).unwrap());
        assert!(!folder(&dir).exists());
        assert!(!forget_all(&dir).unwrap());
        let _ = std::fs::remove_dir_all(root);
    }

    /// Contract 0.374: somebody known goes out of view, and whoever is there next with their passing id is nobody known until a
    /// print says so. The voice is told why.
    #[test]
    fn a_name_goes_with_the_face_and_never_with_the_place() {
        let (dir, root) = (lamp("place"), bus_root());
        let mut recognition = Recognition::open(&dir, &root).unwrap();
        ask(&mut recognition, &root, r#"{"remember":"Ada"}"#, 0.37);
        ask(&mut recognition, &root, r#"{"who":true}"#, 0.37);
        let mut ids = IDS.take();
        // The other's print isn't read in this look: only that a face is there, with her id.
        let mut look = |recognition: &mut Recognition, there: bool| {
            let boxes: &[[f32; 4]] = if there { &[[0.4, 0.3, 0.6, 0.6]] } else { &[] };
            ids.of(boxes, pai_ipc::monotonic_us());
            let seen = Seen {
                heights: if there { &[0.3] } else { &[] },
                nearest: there.then_some(0),
                print: &mut || None,
            };
            recognition.turn(&mut ids, Some(seen), true);
            recognition.known.answer(Instant::now())
        };
        let known = look(&mut recognition, true);
        assert_eq!(
            (known.name.as_deref(), known.by_place),
            (Some("Ada"), false)
        );
        assert_eq!(known.for_world().face.as_deref(), Some("f1"));
        look(&mut recognition, false);
        let known = look(&mut recognition, true);
        assert_eq!((known.name.as_deref(), known.by_place), (Some("Ada"), true));
        assert_eq!(known.for_world().face, None);
        // Her own print: hers again.
        IDS.set(ids);
        ask(&mut recognition, &root, r#"{"who":true}"#, 0.37);
        assert!(!recognition.known.answer(Instant::now()).by_place);
        // The camera shuts: nobody is known, and whoever is there as it opens is nobody either.
        let mut ids = IDS.take();
        recognition.turn(&mut ids, None, false);
        assert_eq!(recognition.known.answer(Instant::now()).name, None);
        ids.of(&[[0.4, 0.3, 0.6, 0.6]], pai_ipc::monotonic_us());
        let seen = Seen {
            heights: &[0.3],
            nearest: Some(0),
            print: &mut || None,
        };
        recognition.turn(&mut ids, Some(seen), true);
        assert_eq!(recognition.known.answer(Instant::now()).name, None);
    }

    /// Rebrand, #12964: the name goes on the face the print is of, by its place among all that were found, and never on one
    /// beside it that `humans/faces/tracked` has already.
    #[test]
    fn a_name_goes_on_the_face_that_was_printed_also_when_it_is_new() {
        let (dir, root) = (lamp("beside"), bus_root());
        let mut recognition = Recognition::open(&dir, &root).unwrap();
        ask(&mut recognition, &root, r#"{"remember":"Ada"}"#, 0.37);
        recognition.turn(&mut Ids::default(), None, false);
        // Somebody small and far for two looks, and then Ada, near and new, first in the list.
        let mut ids = Ids::default();
        let far = [0.7, 0.4, 0.75, 0.48];
        let near = [0.3, 0.2, 0.6, 0.7];
        let now = pai_ipc::monotonic_us();
        for look in 0..2 {
            ids.of(&[far], now + look * 200_000);
        }
        ids.of(&[near, far], now + 400_000);
        let seen = Seen {
            heights: &[0.5, 0.08],
            nearest: Some(0),
            print: &mut || Some(print_of(0.37)),
        };
        recognition.turn(&mut ids, Some(seen), true);
        let known = recognition.known.answer(Instant::now());
        assert_eq!(
            (known.name.as_deref(), known.face.as_deref()),
            (Some("Ada"), Some("f2"))
        );
    }

    #[test]
    fn a_name_that_is_not_one_and_a_busy_lamp_are_refused_and_the_products_other_asks_are_not_here()
    {
        let (dir, root) = (lamp("refused"), bus_root());
        let mut recognition = Recognition::open(&dir, &root).unwrap();
        assert!(
            ask(&mut recognition, &root, r#"{"remember":"1234!!"}"#, 0.5).contains("not_a_name")
        );
        assert!(
            ask(&mut recognition, &root, r#"{"photo_here":true}"#, 0.5)
                .contains("not_in_the_simulator")
        );
        assert!(ask(&mut recognition, &root, r#"{"forget":"Nobody"}"#, 0.5).contains("not_known"));
        // A wait is `eyes/known`'s alone, as on a lamp.
        assert!(
            ask(&mut recognition, &root, r#"{"known_wait":null}"#, 0.5).contains("not_understood")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_voice_whose_recognition_did_not_start_is_not_told_of_a_socket() {
        let pair = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        let mut set = vec![
            pair("PAI_BUS", "on"),
            pair(ENVIRONMENT, "/d/faces/who.sock"),
            pair("PAI_SAY", "on"),
        ];
        not_told(&mut set);
        assert_eq!(set, vec![pair("PAI_BUS", "on"), pair("PAI_SAY", "on")]);
    }

    #[test]
    fn with_no_picture_a_remembering_ends_with_the_eyes_shut() {
        let (dir, root) = (lamp("shut"), bus_root());
        let mut recognition = Recognition::open(&dir, &root).unwrap();
        let asking = root.clone();
        let client = std::thread::spawn(move || {
            pai_ipc::eyes_who::ask(
                &asking,
                "voice",
                &serde_json::json!({"remember": "Ada"}),
                Duration::from_secs(5),
            )
            .map_or_else(
                |error| format!("error {error}"),
                |answer| answer.to_string(),
            )
        });
        for _ in 0..1_000 {
            recognition.turn(&mut Ids::default(), None, false);
            if client.is_finished() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(client.join().unwrap().contains("eyes_shut"));
        let _ = std::fs::remove_dir_all(root);
    }
}
