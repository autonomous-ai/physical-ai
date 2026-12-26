//! Real faces for the virtual lamp, on request (`pai-sim run --faces`): the lamp's own picture (`sight.jpg`: the host's webcam through `--camera=always`)
//! is read by the eyes' own code, as a lamp's eyes read their camera's, and what they find is said on the bus in the place of the stand-in's one
//! fixed face (people.rs).
//!
//! - the faces: the eyes' YuNet detector (CPU, pure Rust ONNX), passing ids, yaw and `facing` from the five marks, as `humans/faces/tracked`
//!   says them on a lamp (`pai_eyes::bus_out::message`, the same function);
//! - `mouth` (the default, with the faces): Face Mesh V2 on the largest face, whose inner lips the speaking judge reads (`speaking` on each face);
//! - `who` (never by default, and not implied by any other word): the eyes' SFace recogniser and print store, and the eyes on the run's bus (`eyes/who`, `eyes/known`), so that the real
//!   voice's `remember_my_face` and `forget_my_face` work (who_here.rs). It is the one word that keeps anything about a person, so it is its own.
//!
//! Without `who`, no picture, print or name is kept or said: a box, a number and a yes or no, as on a lamp. Nothing here steers the body: the head does not follow a
//! face in this version (the MuJoCo world's stand-in head still does, from its geometry; its capsule has no face for a detector to find).
//! The stand-ins stay the default: without the flag nothing here runs and people.rs says what it always did.
use crate::models;
use crate::who_here::{Recognition, Seen};
use pai_eyes::{
    bus_out::{self, Ids},
    faces::{Detector, Face as Found},
    mesh::{self, Mesh},
    picture::Picture,
    speaking::Mouths,
    who::{Recogniser, align},
};
use pai_msgs::Faces;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime},
};

/// How often the picture is looked at: a lamp's eyes look a few times a second.
const LOOK_EVERY: Duration = Duration::from_millis(200);
/// A look is good for this long, as the eyes' own list (`bus_out::LASTS`): older says nothing about who is there now.
const LASTS: Duration = bus_out::LASTS;

/// What `--faces[=LIST]` asked for: the detector always, and `mouth` (default), `who`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Switches {
    pub mouth: bool,
    /// Recognition: prints are kept, on the developer's own computer, only with this word.
    pub who: bool,
}

impl Switches {
    /// From the flag's value (`--faces` is `None`): a comma list of `mouth` and `who`; anything else is refused by name.
    /// `seems`, from before the read of how a face seems was taken out (24 Dec 2026), is `mouth`, which it always read too; main.rs says so.
    pub fn parse(list: Option<&str>) -> Result<Switches, String> {
        let mut switches = Switches {
            mouth: list.is_none(),
            who: false,
        };
        for word in list.into_iter().flat_map(|list| list.split(',')) {
            match word.trim() {
                "mouth" | "seems" => switches.mouth = true,
                // Prints are kept only for those who asked the lamp to remember them (who_here.rs).
                "who" => switches.who = true,
                "detect" | "" => {}
                other => {
                    return Err(format!("--faces takes mouth and who, not \"{other}\""));
                }
            }
        }
        Ok(switches)
    }
}

/// Whether `--faces=` names `who` (recognition): the one word that keeps prints.
pub fn who_asked(args: &[String]) -> bool {
    args.iter()
        .find_map(|a| a.strip_prefix("--faces="))
        .and_then(|list| Switches::parse(Some(list)).ok())
        .is_some_and(|switches| switches.who)
}

/// One look's outcome.
#[derive(Clone, Debug)]
pub struct Looked {
    pub faces: Faces,
    /// The largest face's height as a share of the picture's, for `eyes/near`; 0 with no face.
    pub near: f32,
    at: Instant,
}

impl Looked {
    pub fn fresh(&self) -> bool {
        self.at.elapsed() <= LASTS
    }
}

/// The models, loaded once.
struct Worker {
    detector: Detector,
    mesh: Option<Mesh>,
    ids: Ids,
    /// Recognition, with `who`: the recogniser and what the voice asks of it.
    who: Option<(Recogniser, Recognition)>,
}

impl Worker {
    fn load(
        folder: &Path,
        switches: Switches,
        who_dir: Option<(&Path, &Path)>,
    ) -> Result<Worker, String> {
        let detector = Detector::load(&models::ensure(folder, models::DETECTOR)?)
            .map_err(|error| format!("the face detector: {error}"))?;
        let mesh = if switches.mouth {
            Some(
                Mesh::load(&models::ensure(folder, models::MESH)?)
                    .map_err(|error| format!("the face mesh: {error}"))?,
            )
        } else {
            None
        };
        let who = match who_dir.filter(|_| switches.who) {
            Some((dir, bus_root)) => Some((
                Recogniser::load(&models::ensure(folder, models::SFACE)?)
                    .map_err(|error| format!("the face recogniser: {error}"))?,
                Recognition::open(dir, bus_root)?,
            )),
            None => None,
        };
        let mut ids = Ids::default();
        // The speaking judge, as `PAI_EYES_SPEAKING=on` makes it, when there is a mesh to read lips from.
        ids.mouths = mesh.is_some().then(Mouths::default);
        Ok(Worker {
            detector,
            mesh,
            ids,
            who,
        })
    }

    /// A turn with no new picture: the requests are answered, and a remembering waits for the next one or ends.
    fn idle(&mut self, camera_open: bool) {
        if let Some((_, recognition)) = self.who.as_mut() {
            recognition.turn(&mut self.ids, None, camera_open);
        }
    }

    /// One JPEG, looked at.
    fn look(&mut self, jpeg: &[u8], now_us: u64) -> Result<Looked, String> {
        let (picture, _frame) = Picture::from_jpeg_full(jpeg)?;
        let found = self
            .detector
            .find(&picture)
            .map_err(|error| error.to_string())?;
        let largest = found
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.height.total_cmp(&b.1.height))
            .map(|(index, _)| index);
        let mut opens = vec![None; found.len()];
        if let (Some(index), Some(mesh)) = (largest, self.mesh.as_mut()) {
            // A mesh that fails on a look is no read for that look, not the end of the faces.
            if let Ok(Some(landmarks)) = mesh.landmarks(&picture, &found[index]) {
                opens[index] = mesh::mouth_open(&landmarks);
            }
        }
        let faces = bus_out::message(&found, &opens, picture.filled, &mut self.ids, now_us);
        // These eyes have no ears: a mouth that moves stands for a voice.
        let talks = faces.faces.iter().any(|face| {
            (face.speaking.as_ref())
                .is_some_and(|mouth| mouth.state == pai_msgs::SpeakingState::Yes)
        });
        if let Some(mouths) = self.ids.mouths.as_mut() {
            mouths.set_span(talks.then(|| mouths.voice_began().unwrap_or(now_us)));
        }
        if let Some((recogniser, recognition)) = self.who.as_mut() {
            let heights: Vec<f32> = found
                .iter()
                .map(|face| near_share(face, picture.filled.1))
                .collect();
            let mut print = || {
                let face = &found[largest?];
                recogniser.print(&align(&picture, &face.marks)?).ok()
            };
            recognition.turn(
                &mut self.ids,
                Some(Seen {
                    heights: &heights,
                    nearest: largest,
                    face: largest
                        .and_then(|i| faces.faces.get(i))
                        .map(|face| face.id.as_str()),
                    print: &mut print,
                }),
                true,
            );
        }
        let near = largest.map_or(0.0, |index| near_share(&found[index], picture.filled.1));
        Ok(Looked {
            faces,
            near,
            at: Instant::now(),
        })
    }
}

/// A face's height as a share of the picture's (`eyes/near` says it).
fn near_share(face: &Found, picture_height: usize) -> f32 {
    (face.height / picture_height.max(1) as f32).clamp(0.0, 1.0)
}

/// The eyes' stand-in's reader: a thread that looks at the sight file about five times a second.
pub struct Eyes {
    latest: Arc<Mutex<Option<Looked>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Eyes {
    /// Loads the models (fetching the missing ones, once) and starts looking at `sight`; with `who`, recognition answers the voice on
    /// the run's bus at `bus_root`. An error says what is missing and how to have it.
    pub fn start(
        sight: &Path,
        models_folder: &Path,
        switches: Switches,
        lamp_dir: &Path,
        bus_root: &Path,
    ) -> Result<Eyes, String> {
        let mut worker = Worker::load(models_folder, switches, Some((lamp_dir, bus_root)))?;
        let latest = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let (sight, shared, flag) = (sight.to_owned(), Arc::clone(&latest), Arc::clone(&stop));
        let thread = std::thread::Builder::new()
            .name("sim faces".into())
            .spawn(move || {
                let mut seen: Option<SystemTime> = None;
                while !flag.load(Ordering::SeqCst) {
                    std::thread::sleep(LOOK_EVERY);
                    // Only a picture newer than the last one looked at: a closed camera (no file) leaves no faces, as the eyes say none then.
                    let modified = std::fs::metadata(&sight)
                        .and_then(|meta| meta.modified())
                        .ok();
                    let Some(modified) = modified else {
                        *lock(&shared) = None;
                        seen = None;
                        worker.idle(false);
                        continue;
                    };
                    if seen == Some(modified) {
                        worker.idle(true);
                        continue;
                    }
                    seen = Some(modified);
                    let Ok(jpeg) = std::fs::read(&sight) else {
                        worker.idle(true);
                        continue;
                    };
                    match worker.look(&jpeg, pai_ipc::monotonic_us()) {
                        Ok(looked) => *lock(&shared) = Some(looked),
                        Err(error) => eprintln!("pai-sim: faces: {error}"),
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(Eyes {
            latest,
            stop,
            thread: Some(thread),
        })
    }

    /// The newest look, if it is still good.
    pub fn latest(&self) -> Option<Looked> {
        lock(&self.latest).clone().filter(Looked::fresh)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Drop for Eyes {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What is said when `--faces` cannot be had: why, that the lamp runs on without it, and what to do.
pub fn off_line(why: &str, models: &Path, who: bool) -> String {
    format!(
        "pai-sim: --faces is OFF for this run: {why}. The lamp runs on with its stand-in face{}. The models are fetched on the first run: if a fetch failed, check the network and start again, or put them in {} by hand",
        if who {
            ", and `who` is off too: the voice has no face to remember or forget"
        } else {
            ""
        },
        models.display()
    )
}

/// Where the weights are kept: `--faces-models DIR`, else the lamp's folder's own `models`.
pub fn models_folder(dir: &Path, given: Option<String>) -> PathBuf {
    given.map_or_else(|| dir.join("models"), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_that_cannot_be_had_are_said_with_the_reason_and_the_folder() {
        let why = "curl could not fetch https://x/y.onnx";
        let line = off_line(why, Path::new("/d/models"), false);
        assert!(!line.contains("`who`"), "{line}");
        assert!(off_line(why, Path::new("/d/models"), true).contains("`who` is off too"));
        for part in [
            "--faces is OFF",
            "curl could not fetch",
            "stand-in",
            "/d/models",
        ] {
            assert!(line.contains(part), "{part}: {line}");
        }
    }

    #[test]
    fn the_flag_is_the_faces_and_their_mouths_unless_a_list_says_more() {
        assert_eq!(
            Switches::parse(None).unwrap(),
            Switches {
                mouth: true,
                who: false
            }
        );
        // The older word is the mouths alone.
        assert_eq!(Switches::parse(Some("seems")), Switches::parse(None));
        assert_eq!(
            Switches::parse(Some("detect")).unwrap(),
            Switches {
                mouth: false,
                who: false
            }
        );
        // Recognition is its own word: no other implies it, and it implies none.
        let who = Switches::parse(Some("who")).unwrap();
        assert!(who.who && !who.mouth);
        assert!(!Switches::parse(Some("mouth,seems")).unwrap().who);
        assert!(Switches::parse(Some("names")).is_err());
    }
}
