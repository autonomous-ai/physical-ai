//! The readers of a talk: two connections that hear each of its lines, one after the other, and stay open between them.
//!
//! A reader that has heard what was said before reads the next words better than one that begins with them: "make your light
//! green" and not "life". Of 174 lines it had 157 right behind two others, whoever said those, and 144 alone; asked at every
//! pause 145 and 133 (hear-m2 on #12992, 27 Dec). So they belong to the talk, and a line gets its part of each: a [`Stream`]
//! of its own, whose times begin with the line.
use crate::{
    ear::log,
    reading::{Live, Second},
    stream::{Service, Stream},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Instant,
};
use tokio::sync::{Mutex, OwnedMutexGuard};

/// The connection, for whoever's sound goes in now.
pub(crate) type Turn = OwnedMutexGuard<Option<Arc<Stream>>>;

/// Let go of, both are cut as soon as the last of its lines is read.
#[derive(Clone, Default)]
pub struct Talk {
    at_pauses: Reader,
    in_one: Reader,
    /// In the second language of a home, where there is one.
    second: Reader,
}

/// `service` told that it hears `language`.
fn told(service: &Service, language: &str) -> Service {
    Service {
        language: language.to_owned(),
        ..service.clone()
    }
}

impl Talk {
    /// Opens them, unless they are there.
    pub async fn ready(&self, service: &Service, also: Option<&str>) {
        let second = async {
            if let Some(also) = also {
                self.second.ready(&told(service, also)).await;
            }
        };
        tokio::join!(
            self.at_pauses.ready(service),
            self.in_one.ready(service),
            second
        );
    }

    /// The next line's parts. They wait until all of the line before has gone in, so no two lines' sound mix.
    pub async fn line(&self, service: &Service, also: Option<&str>) -> Live {
        // Not waited for: the line is read in the first language, whatever becomes of the second.
        let second = also.map(|also| {
            let (reader, service) = (self.second.clone(), told(service, also));
            Second::new(also.to_owned(), async move { reader.line(&service).await })
        });
        let (at_pauses, in_one) =
            tokio::join!(self.at_pauses.line(service), self.in_one.line(service));
        Live {
            at_pauses,
            in_one,
            second,
        }
    }
}

/// The connection, how many openings of it have failed, and whether one is being opened ahead of a line now.
#[derive(Clone, Default)]
pub(crate) struct Reader(
    Arc<Mutex<Option<Arc<Stream>>>>,
    Arc<AtomicU64>,
    Arc<AtomicBool>,
);

/// Held while a connection is opened ahead of any line.
struct Ahead<'a>(&'a AtomicBool);

impl Drop for Ahead<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// A line that found its reader taken. The journal says how long it stood there, also where nobody waits for the line
/// any more by then: a time alone, never a word.
struct Waiting {
    since: Instant,
    on: &'static str,
    had_it: bool,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let (ms, on) = (self.since.elapsed().as_millis(), self.on);
        log(&match self.had_it {
            true => format!("a reader of the talk: waited {ms} ms for {on}"),
            false => format!("a reader of the talk: dropped after {ms} ms waiting for {on}"),
        });
    }
}

impl Reader {
    async fn ready(&self, service: &Service) {
        let failed = self.failed();
        let mut kept = self.0.lock().await;
        if self.failed() == failed {
            self.2.store(true, Ordering::SeqCst);
            let _ahead = Ahead(&self.2);
            self.opened(&mut kept, service).await;
        }
    }

    /// An opening that failed while this one waited for it is its answer too: on a link where none opens in time, a
    /// second try only waits as long again, and the line is read whole that much later. On a very slow link (1.5 s each
    /// way) a called line waited behind the one opened for it and then opened its own: 10 s before it was read whole
    /// (sl1 on #13165, 30 Dec). Whoever comes after such a failure opens anew.
    pub(crate) async fn line(&self, service: &Service) -> Option<Stream> {
        let failed = self.failed();
        let mut turn = match self.0.clone().try_lock_owned() {
            Ok(turn) => turn,
            Err(_) => {
                let mut waiting = Waiting {
                    since: Instant::now(),
                    on: match self.2.load(Ordering::SeqCst) {
                        true => "the connection being opened ahead",
                        false => "the line before it",
                    },
                    had_it: false,
                };
                let turn = self.0.clone().lock_owned().await;
                waiting.had_it = true;
                turn
            }
        };
        if self.failed() != failed {
            return None;
        }
        let stream = self.opened(&mut turn, service).await?;
        Stream::line(&stream, turn)
    }

    fn failed(&self) -> u64 {
        self.1.load(Ordering::SeqCst)
    }

    /// The one that is open. It may have gone while nobody spoke, and is opened anew then.
    async fn opened(
        &self,
        kept: &mut Option<Arc<Stream>>,
        service: &Service,
    ) -> Option<Arc<Stream>> {
        if !kept.as_ref().is_some_and(|stream| stream.there()) {
            *kept = match Stream::open(service).await {
                Ok(stream) => Some(Arc::new(stream)),
                Err(error) => {
                    log(&format!("a reader of the talk: {error}"));
                    self.1.fetch_add(1, Ordering::SeqCst);
                    None
                }
            };
        }
        kept.clone()
    }
}
