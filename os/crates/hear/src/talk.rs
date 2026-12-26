//! The reader of a talk: one connection that hears each of its lines in one piece, one after the other, and stays open
//! between them.
//!
//! A reader that has heard what was said before reads the next words better than one that begins with them: "make your light
//! green" and not "life". Of 174 lines it had 157 right behind two others, whoever said those, and 144 alone, with none lost
//! (hear-m2 on #12992, 27 Dec). So it belongs to the talk, and a line gets its part of it: a [`Stream`] of its own, whose
//! times begin with the line.
use crate::{
    ear::log,
    stream::{Service, Stream},
};
use std::sync::Arc;
use tokio::sync::{Mutex, OwnedMutexGuard};

/// The connection, for whoever's sound goes in now.
pub(crate) type Turn = OwnedMutexGuard<Option<Arc<Stream>>>;

/// Let go of, it is cut as soon as the last of its lines is read.
#[derive(Clone, Default)]
pub struct Talk(Arc<Mutex<Option<Arc<Stream>>>>);

impl Talk {
    /// Opens it, unless it is there.
    pub async fn ready(&self, service: &Service) {
        opened(&mut *self.0.lock().await, service).await;
    }

    /// The next line's part. It waits until all of the line before has gone in, so no two lines' sound mix.
    pub async fn line(&self, service: &Service) -> Option<Stream> {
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
                log(&format!("the talk's reader: {error}"));
                None
            }
        };
    }
    kept.clone()
}
