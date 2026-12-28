//! The readers of a talk: two connections that hear each of its lines, one after the other, and stay open between them.
//!
//! A reader that has heard what was said before reads the next words better than one that begins with them: "make your light
//! green" and not "life". Of 174 lines it had 157 right behind two others, whoever said those, and 144 alone; asked at every
//! pause 145 and 133 (hear-m2 on #12992, 27 Dec). So they belong to the talk, and a line gets its part of each: a [`Stream`]
//! of its own, whose times begin with the line.
use crate::{
    ear::log,
    reading::Live,
    stream::{Service, Stream},
};
use std::sync::Arc;
use tokio::sync::{Mutex, OwnedMutexGuard};

/// The connection, for whoever's sound goes in now.
pub(crate) type Turn = OwnedMutexGuard<Option<Arc<Stream>>>;

/// Let go of, both are cut as soon as the last of its lines is read.
#[derive(Clone, Default)]
pub struct Talk {
    at_pauses: Reader,
    in_one: Reader,
}

impl Talk {
    /// Opens them, unless they are there.
    pub async fn ready(&self, service: &Service) {
        tokio::join!(self.at_pauses.ready(service), self.in_one.ready(service));
    }

    /// The next line's parts. They wait until all of the line before has gone in, so no two lines' sound mix.
    pub async fn line(&self, service: &Service) -> Live {
        let (at_pauses, in_one) =
            tokio::join!(self.at_pauses.line(service), self.in_one.line(service));
        Live {
            at_pauses,
            in_one,
            second: None,
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct Reader(Arc<Mutex<Option<Arc<Stream>>>>);

impl Reader {
    async fn ready(&self, service: &Service) {
        let mut kept = self.0.lock().await;
        opened(&mut kept, service).await;
    }

    pub(crate) async fn line(&self, service: &Service) -> Option<Stream> {
        let mut turn = self.0.clone().lock_owned().await;
        let stream = opened(&mut turn, service).await?;
        Stream::line(&stream, turn)
    }
}

/// The one that is open. It may have gone while nobody spoke, and is opened anew then.
async fn opened(kept: &mut Option<Arc<Stream>>, service: &Service) -> Option<Arc<Stream>> {
    if !kept.as_ref().is_some_and(|stream| stream.there()) {
        *kept = match Stream::open(service).await {
            Ok(stream) => Some(Arc::new(stream)),
            Err(error) => {
                log(&format!("a reader of the talk: {error}"));
                None
            }
        };
    }
    kept.clone()
}
