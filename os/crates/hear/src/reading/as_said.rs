//! A called line's second reading as the line is said. Read whole, it begins anew at each pause with all the sound before it, and takes a
//! second even for one second of sound; three of four are let go, since they go on talking (Pipeline on #13038, 28 Dec). This one hears
//! the line from its first sound on, is asked at the pause, and goes on listening when they do.
use super::{Is, LAST_WORDS, Read, Rest, Second};
use crate::{
    ear::log,
    stream::{Said, Service, Stream},
    whole::OfTwo,
    words::Words,
};
use std::{collections::VecDeque, io};
use tokio::{
    task::JoinSet,
    time::{Instant, sleep_until, timeout_at},
};

/// In a home with two languages the second reader hears it beside the first, and the surer one's words are told.
pub struct AsSaid {
    first: First,
    language: String,
    second: Option<Second>,
    /// What the first had at the pause since then, while the second is waited for.
    had: Option<(u64, Read)>,
}

struct First {
    opening: JoinSet<io::Result<Stream>>,
    live: Option<Stream>,
    words: Words,
    /// The pause it is asked about, since when and where their speech ended.
    pause: Option<(u64, f64)>,
    rest: Option<Rest>,
    asked: Instant,
    /// For the journal: how long each pause took.
    took_ms: VecDeque<u128>,
}

/// How its reading of a pause went.
pub enum Went {
    Read(u64, Read, Option<OfTwo>),
    /// It hears no more.
    Lost,
}

impl AsSaid {
    pub fn new(service: Service, also: Option<&str>) -> Self {
        let second = also.map(|also| {
            let service = service.told(also);
            Second::new(
                also.to_owned(),
                async move { Stream::open(&service).await.ok() },
            )
        });
        Self {
            language: service.language.clone(),
            first: First::new(service),
            second,
            had: None,
        }
    }

    #[cfg(test)]
    pub fn with(first: Stream, second: Second) -> Self {
        Self {
            first: First {
                live: Some(first),
                ..First::empty()
            },
            language: "en".into(),
            second: Some(second),
            had: None,
        }
    }

    pub fn hears(&mut self, samples: &[i16]) {
        self.first.hears(samples);
        if let Some(second) = &mut self.second {
            second.hears(samples);
        }
    }

    pub fn pauses(&mut self, since_us: u64, spoke: f64) {
        self.had = None;
        self.first.pauses(since_us, spoke);
        if let Some(second) = &mut self.second {
            second.pauses(spoke);
        }
    }

    pub fn speaks(&mut self) {
        self.had = None;
        self.first.speaks();
        if let Some(second) = &mut self.second {
            second.speaks();
        }
    }

    pub fn is_asked(&self) -> bool {
        self.first.is_asked() || self.had.is_some()
    }

    /// Until when it is waited for at the pause it was asked about last.
    pub fn by(&self) -> Instant {
        self.first.asked + LAST_WORDS
    }

    pub fn over(self) {
        self.first.over();
    }

    /// The next pause it has the words of, in `sound`, the line's so far. `write` writes them. Let go of in the middle, nothing is lost.
    pub async fn said(&mut self, sound: &[i16], write: &impl Fn(&str, &Words) -> String) -> Went {
        loop {
            let waits = self.second.as_ref().and_then(Second::waits);
            if waits.is_none()
                && let Some((since_us, read)) = self.had.take()
            {
                let sure = self.first.words.sure();
                let (read, of_two) = match &self.second {
                    Some(second) => second.surer(read, sure, &self.language, write),
                    None => (read, None),
                };
                return Went::Read(since_us, read, of_two);
            }
            tokio::select! {
                went = self.first.said(sound, write), if self.had.is_none() => match went {
                    Ok(had) => self.had = Some(had),
                    Err(()) => return Went::Lost,
                },
                () = super::goes_on(&mut self.second, sound) => {}
                () = sleep_until(waits.unwrap_or_else(Instant::now)), if waits.is_some() && self.had.is_some() => {}
            }
        }
    }
}

impl First {
    fn empty() -> Self {
        Self {
            opening: JoinSet::new(),
            live: None,
            words: Words::default(),
            pause: None,
            rest: None,
            asked: Instant::now(),
            took_ms: VecDeque::new(),
        }
    }

    fn new(service: Service) -> Self {
        let mut first = Self::empty();
        (first.opening).spawn(async move { Stream::open(&service).await });
        first
    }

    /// More of the line's sound came. Until the connection is there the line keeps it.
    fn hears(&mut self, samples: &[i16]) {
        if self.live.as_mut().is_some_and(|live| !live.hear(samples)) {
            self.live = None;
        }
    }

    /// They pause since `since_us`, after they spoke until `spoke` seconds of the line's sound.
    fn pauses(&mut self, since_us: u64, spoke: f64) {
        (self.pause, self.asked) = (Some((since_us, spoke)), Instant::now());
        self.asks();
    }

    /// They went on. What it was asked about is no pause any more.
    fn speaks(&mut self) {
        (self.pause, self.rest) = (None, None);
    }

    /// It is asked about a pause and hasn't said yet.
    fn is_asked(&self) -> bool {
        self.pause.is_some()
    }

    fn asks(&mut self) {
        if let (Some((_, spoke)), Some(live)) = (self.pause, &mut self.live) {
            self.rest = Rest::ask(live, &self.words, spoke);
            if self.rest.is_none() {
                self.live = None;
            }
        }
    }

    /// The next pause it has the words of. An error: it hears no more.
    async fn said(
        &mut self,
        sound: &[i16],
        write: &impl Fn(&str, &Words) -> String,
    ) -> Result<(u64, Read), ()> {
        loop {
            if let (Some((since_us, _)), Some(rest)) = (self.pause, &self.rest) {
                match rest.is {
                    Is::Here => {
                        self.took_ms.push_back(self.asked.elapsed().as_millis());
                        (self.pause, self.rest) = (None, None);
                        let read = self.words.settled().map(|text| write(text, &self.words));
                        return Ok((since_us, read.map_or(Read::Nothing, Read::Words)));
                    }
                    Is::Missed => return self.lost("it has not had all of the sound"),
                    Is::Asked => {}
                }
            }
            let Some(live) = &mut self.live else {
                // Somebody waits at that pause, and opening may take longer than its words are waited for.
                let by = self.pause.map(|_| self.asked + LAST_WORDS);
                let opens = self.opening.join_next();
                let opened = match by {
                    Some(by) => match timeout_at(by, opens).await {
                        Ok(opened) => opened,
                        // Whoever reads it whole has it first at this pause. The next one is another.
                        Err(_) => {
                            self.speaks();
                            continue;
                        }
                    },
                    None => opens.await,
                };
                match opened {
                    Some(Ok(Ok(mut live))) => {
                        if live.start_with(sound) {
                            self.live = Some(live);
                            self.asks();
                        }
                    }
                    Some(Ok(Err(why))) => return self.lost(&why.to_string()),
                    _ => return self.lost("speech to text takes no more sound"),
                }
                continue;
            };
            let next = match self.rest.as_ref().map(|rest| rest.by) {
                Some(by) => match timeout_at(by, live.said()).await {
                    Ok(next) => next,
                    Err(_) => {
                        self.speaks();
                        continue;
                    }
                },
                None => live.said().await,
            };
            match next {
                Some(Said::Heard(heard)) => {
                    let (to, asked_for) = (heard.to, heard.asked_for);
                    self.words.add(heard);
                    if let Some(rest) = &mut self.rest {
                        rest.heard(live, &self.words, to, asked_for);
                    }
                }
                Some(Said::Gone(why)) => return self.lost(&why),
                None => return self.lost("speech to text is gone"),
            }
        }
    }

    fn lost(&mut self, why: &str) -> Result<(u64, Read), ()> {
        log(&format!("a called line isn't read as it is said: {why}"));
        if let Some(live) = self.live.take() {
            live.failed(why);
        }
        self.speaks();
        Err(())
    }

    /// The line is over.
    fn over(mut self) {
        if !self.took_ms.is_empty() {
            log(&format!(
                "a called line read as it was said: {:?} ms from each pause to its words",
                self.took_ms
            ));
        }
        if let Some(live) = self.live.take() {
            live.close();
        }
    }
}
