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
use std::sync::Arc;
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
