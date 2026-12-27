//! The better reader listens along in a called line, from the moment it is called, beside the reading of the whole line that
//! begins only at a pause ([`crate::whole`]). At that pause it is told that this is all, and whichever has the words first is the
//! line's second reading.
//!
//! On 72 called lines of the lamp's (hear-m2 on #13006, 27 Dec) the whole line took 1.3 s from the pause in the middle, this one 0.9 s,
//! and the first of both 0.8. It has worked on the line while it was still said; but it reads sound that comes late only 1.2 times
//! as fast as it was spoken, so a line under 2.5 s it has no sooner.
//!
//! It is closed and not asked (`Finalize`), as it is still behind there: asked, it ended its words wherever it was, in the middle of
//! one too, and had 17 of 68 lines right; closed 38, the whole reading 41. So each is of use for one pause, and as they go on another
//! begins with all of the sound so far: 14 of 25 callers paused behind "Hey Lamp" (Builder 4 on #13006, 27 Dec).
use crate::{
    address::Address,
    line::Read,
    stream::{Said, Service, Stream},
    words::Words,
};
use std::future::Future;
use tokio::sync::{mpsc, oneshot};

type Answer = (Read, Option<String>);

/// Let go of, it ends.
pub struct Along {
    hears: mpsc::UnboundedSender<Vec<i16>>,
    /// Up to where they had spoken, in seconds, once the line pauses.
    paused: oneshot::Sender<f64>,
    /// Gone where it hasn't got all the words.
    read: oneshot::Receiver<Answer>,
}

impl Along {
    /// Begins to listen to a line with this `sound` so far. `address` knows where its name is.
    pub fn begins(service: Service, sound: Vec<i16>, address: Address) -> Self {
        let (hears, heard) = mpsc::unbounded_channel();
        let (paused, pause) = oneshot::channel();
        let (says, read) = oneshot::channel();
        tokio::spawn(async move {
            if let Some(words) = listens(&service, sound, &address, heard, pause).await {
                let _ = says.send((Read::Words(words), None));
            }
        });
        Self {
            hears,
            paused,
            read,
        }
    }

    pub fn hears(&self, samples: &[i16]) {
        // One that is gone reads nothing, and the whole reading does.
        let _ = self.hears.send(samples.to_vec());
    }

    /// They pause, and had spoken for `spoke` seconds: its words until then. [`Read::Failed`] when it hasn't got them all, or found
    /// none: that is the whole reading's to say.
    pub fn read(self, spoke: f64) -> impl Future<Output = Answer> + Send + 'static {
        let _ = self.paused.send(spoke);
        async move { self.read.await.unwrap_or((Read::Failed, None)) }
    }
}

async fn listens(
    service: &Service,
    mut sound: Vec<i16>,
    address: &Address,
    mut heard: mpsc::UnboundedReceiver<Vec<i16>>,
    mut pause: oneshot::Receiver<f64>,
) -> Option<String> {
    // What they say meanwhile waits in its queue.
    let mut live = Stream::open(service).await.ok()?;
    while let Ok(samples) = heard.try_recv() {
        sound.extend(samples);
    }
    if !live.start_with(&sound) {
        return None;
    }
    let mut words = Words::default();
    let mut spoke = None;
    while !spoke.is_some_and(|spoke| words.covers(spoke)) {
        tokio::select! {
            // All of the sound until the pause goes in before it is told of.
            biased;
            samples = heard.recv(), if spoke.is_none() && !heard.is_closed() => {
                if let Some(samples) = samples && !live.hear(&samples) {
                    return None;
                }
            }
            at = &mut pause, if spoke.is_none() => {
                // Let go of without one, nobody waits for it.
                spoke = Some(at.ok()?);
                while let Ok(samples) = heard.try_recv() {
                    if !live.hear(&samples) {
                        return None;
                    }
                }
                if !live.ends() {
                    return None;
                }
            }
            said = live.said() => match said? {
                Said::Heard(heard) => {
                    address.timed(&heard.each);
                    words.add(heard);
                }
                Said::Gone(_) => return None,
            },
        }
    }
    (words.settled()).map(|said| address.write(said, words.each()))
}
