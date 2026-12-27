//! The better reader listens along in a called line, from the moment it is called, beside the reading of the whole line that
//! begins only at a pause ([`crate::whole`]). Its words are asked for at that pause, too, and whichever has them first is the
//! line's second reading.
//!
//! Neither is always the first. The live service works through sound that comes late only 1.2 times as fast as it was spoken, so
//! in a line that is over 2.5 s after it began it is still behind: 0.9 s to its last words, where the whole line takes 0.5 s. In a
//! longer one it has caught up: 0.3 s, however long the line is, and its connection is made while they still speak (hear-m2 on
//! #12831, 24 and 25 Dec). The first line after a silence was answered within 4 s in 14 of 27, all others in 84 of 98 (Builder 4 on
//! #12992, 27 Dec).
use crate::{
    address::Address,
    line::Read,
    reading::{Is, Rest},
    stream::{Said, Service, Stream},
    words::Words,
};
use std::future::Future;
use tokio::{
    sync::{mpsc, oneshot},
    time::sleep_until,
};

type Answer = (Read, Option<String>);

enum Comes {
    Heard(Vec<i16>),
    /// All that was said in the first `spoke` seconds is asked for.
    Asked {
        spoke: f64,
        by: oneshot::Sender<Answer>,
    },
}

/// Let go of, it ends once the last it was asked for is told.
pub struct Along(mpsc::UnboundedSender<Comes>);

impl Along {
    /// Begins to listen to a line with this `sound` so far. `address` knows where its name is.
    pub fn begins(service: Service, sound: Vec<i16>, address: Address) -> Self {
        let (says, comes) = mpsc::unbounded_channel();
        tokio::spawn(async move { listens(&service, sound, &address, comes).await });
        Self(says)
    }

    pub fn hears(&self, samples: &[i16]) {
        // One that is gone answers nothing, and the whole reading does.
        let _ = self.0.send(Comes::Heard(samples.to_vec()));
    }

    /// The words of the first `spoke` seconds. [`Read::Failed`] when it hasn't got them all: then the whole reading says.
    pub fn read(&self, spoke: f64) -> impl Future<Output = Answer> + Send + 'static {
        let (by, answer) = oneshot::channel();
        let _ = self.0.send(Comes::Asked { spoke, by });
        async move { answer.await.unwrap_or((Read::Failed, None)) }
    }
}

/// None once it is of no more use: whoever waits for an answer learns it as theirs is let go of.
async fn listens(
    service: &Service,
    mut sound: Vec<i16>,
    address: &Address,
    mut comes: mpsc::UnboundedReceiver<Comes>,
) -> Option<()> {
    let mut asked = None;
    let mut over = false;
    let mut opens = Box::pin(Stream::open(service));
    let mut live = loop {
        tokio::select! {
            live = &mut opens => break live.ok()?,
            next = comes.recv(), if !over => match next {
                Some(Comes::Heard(samples)) => sound.extend(samples),
                Some(Comes::Asked { spoke, by }) => asked = Some((spoke, by)),
                None if asked.is_none() => return None,
                None => over = true,
            },
        }
    };
    if !live.start_with(&sound) {
        return None;
    }
    let mut words = Words::default();
    let mut waits = None;
    loop {
        if let Some((spoke, by)) = asked.take() {
            waits = Some((Rest::ask(&mut live, &words, spoke)?, by));
        }
        if let Some((rest, by)) = waits.take_if(|(rest, _)| rest.is != Is::Asked) {
            if rest.is == Is::Missed {
                // Some of the sound never reached it, so it won't have all the words any more.
                return None;
            }
            // That there are none is the whole reading's to say.
            if let Some(said) = words.settled() {
                let _ = by.send((Read::Words(address.write(said, words.each())), None));
            }
        }
        if over && waits.is_none() {
            live.close();
            return None;
        }
        let late = waits.as_ref().map(|(rest, _)| rest.by);
        tokio::select! {
            next = comes.recv(), if !over => match next {
                Some(Comes::Heard(samples)) => if !live.hear(&samples) {
                    return None;
                },
                Some(Comes::Asked { spoke, by }) => asked = Some((spoke, by)),
                None => over = true,
            },
            said = live.said() => {
                let Some(Said::Heard(heard)) = said else { return None };
                address.timed(&heard.each);
                let (to, asked_for) = (heard.to, heard.asked_for);
                words.add(heard);
                if let Some((rest, _)) = &mut waits {
                    rest.heard(&mut live, &words, to, asked_for);
                }
            }
            () = sleep_until(late.unwrap_or_else(tokio::time::Instant::now)), if late.is_some() => waits = None,
        }
    }
}
