//! Whose face is in view, by memory's id (contract 0.159): the eyes say it on `eyes/known`, never on
//! a topic. One call is kept waiting there on a thread of its own, and answered as soon as it
//! changes. No name is asked for or kept: the eyes give `pai-world` none, and one that came is let
//! go here.
use crate::World;
use pai_msgs::PhotoAsk;
use pai_msgs::known::{FRESH, KnownAnswer, is_person_id, known_answer};
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// One face and whose it is, as the eyes last matched or renewed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownFace {
    /// The eyes' passing id for the face.
    pub face: String,
    /// Memory's id for the person.
    pub person: String,
}

impl KnownFace {
    /// Everybody `answer` knows, the nearest first, and how old each word is. One without a face to
    /// put it to is left out, so it is never guessed whose it is.
    pub fn of(answer: KnownAnswer) -> Vec<(Self, Duration)> {
        let KnownAnswer {
            id,
            face,
            age_ms,
            faces,
            ..
        } = answer.for_world();
        let nearest = id.zip(face).zip(age_ms);
        nearest
            .into_iter()
            .chain(
                faces
                    .into_iter()
                    .map(|one| ((one.id, one.face), one.age_ms)),
            )
            .filter(|((person, _), _)| is_person_id(person))
            .map(|((person, face), age_ms)| (Self { face, person }, Duration::from_millis(age_ms)))
            .collect()
    }
}

/// What the eyes said last, and since when each word holds.
#[derive(Default)]
struct Heard {
    known: Vec<(KnownFace, Instant)>,
    /// The passing id of a face from a photo, and whether its person was asked about it.
    photo: Option<(String, PhotoAsk, Instant)>,
}

impl Heard {
    fn of(answer: KnownAnswer) -> Self {
        let now = Instant::now();
        let since = |age| now.checked_sub(age);
        let photo = answer.photo.as_ref().and_then(|one| {
            let ask = match one.asked {
                true => PhotoAsk::Asked,
                false => PhotoAsk::ToAsk,
            };
            Some((
                one.face.clone(),
                ask,
                since(Duration::from_millis(one.age_ms))?,
            ))
        });
        let known = KnownFace::of(answer).into_iter();
        Self {
            known: known
                .filter_map(|(known, age)| Some((known, since(age)?)))
                .collect(),
            photo,
        }
    }

    /// Whose faces, without how old the words are.
    fn who(&self) -> (Vec<&KnownFace>, Option<(&String, PhotoAsk)>) {
        let known = self.known.iter().map(|(known, _)| known).collect();
        let photo = self.photo.as_ref();
        (known, photo.map(|(face, ask, _)| (face, *ask)))
    }
}

type Last = Arc<Mutex<Heard>>;

/// The eyes, asked on a thread of their own from now until the program ends.
pub struct Eyes {
    last: Last,
    news: UnixStream,
}

impl Eyes {
    /// The eyes on the bus at `root`. After a call they did not answer it asks again each `again`.
    pub fn ask(root: PathBuf, again: Duration) -> io::Result<Self> {
        let (news, tell) = UnixStream::pair()?;
        news.set_nonblocking(true)?;
        tell.set_nonblocking(true)?;
        let last = Last::default();
        let kept = Arc::clone(&last);
        std::thread::Builder::new()
            .name("pai-world eyes known".into())
            .spawn(move || {
                let mut answers = None;
                loop {
                    let (went, late) = keep_asking(&root, &kept, &tell, &mut answers);
                    // Eyes that are gone know nobody. Of eyes that are late the last word stands as
                    // long as any does (`FRESH`): one slow answer takes nobody away.
                    if !late {
                        keep(&kept, &tell, Heard::default());
                    }
                    if answers != Some(false) {
                        answers = Some(false);
                        eprintln!("pai-world: the eyes don't say whose a face is: {went}");
                    }
                    std::thread::sleep(again);
                }
            })?;
        Ok(Self { last, news })
    }

    /// What wakes the loop: it has something to read once whose face it is has changed.
    pub fn news(&self) -> BorrowedFd<'_> {
        self.news.as_fd()
    }

    /// What was last heard, told to `world`.
    pub fn tell(&mut self, world: &mut World) {
        while matches!(self.news.read(&mut [0; 64]), Ok(read) if read > 0) {}
        let last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let known = (last.known)
            .iter()
            .filter(|(_, since)| since.elapsed() <= FRESH)
            .map(|(known, _)| known.clone())
            .collect();
        world.known_faces(known);
        let photo = last.photo.as_ref();
        let photo = photo.filter(|(_, _, since)| since.elapsed() <= FRESH);
        world.photo_face(photo.map(|(face, ask, _)| (face.clone(), *ask)));
    }
}

/// Waits on the eyes again and again until a wait is not answered: why, and whether they were only late.
fn keep_asking(
    root: &Path,
    last: &Last,
    tell: &UnixStream,
    answers: &mut Option<bool>,
) -> (String, bool) {
    let mut rev = None;
    loop {
        let within = pai_msgs::known::WAIT_WITHIN;
        let said = match pai_ipc::eyes_who::wait(root, crate::PUBLISHER, rev, within) {
            Ok(said) => said,
            Err(error) => {
                let late = error.kind() == io::ErrorKind::TimedOut;
                return (error.kind().to_string(), late);
            }
        };
        let Some(answer) = known_answer(&said.to_string()).filter(|said| said.rev.is_some()) else {
            return ("not an answer to a wait".into(), false);
        };
        rev = answer.rev;
        if *answers != Some(true) {
            *answers = Some(true);
            eprintln!("pai-world: the eyes say whose a face is");
        }
        keep(last, tell, Heard::of(answer));
    }
}

/// Keeps what was heard, and wakes the loop when it is other faces or people than before.
fn keep(last: &Last, tell: &UnixStream, heard: Heard) {
    let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
    let another = last.who() != heard.who();
    *last = heard;
    drop(last);
    if another {
        // Full: the loop has a wake to read already.
        let mut tell = tell;
        let _ = tell.write(&[1]);
    }
}
