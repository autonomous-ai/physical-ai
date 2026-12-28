//! A line of a talk in the second language of a home. The better reader hears the line live in the first, and this one beside it
//! from its beginning in the other: whoever is surer of its own words has the line (hear-m2 on #13038, 28 Dec). Nobody waits for it
//! longer than for the first: what it hasn't said by then isn't compared.
use super::{Is, LAST_WORDS, Rest};
use crate::{
    ear::log,
    line::{Read, kept},
    stream::{Said, Stream},
    whole::OfTwo,
    words::Words,
};
use pai_msgs::OtherReading;
use std::future::Future;
use tokio::{
    task::JoinSet,
    time::{Instant, timeout_at},
};

pub struct Second {
    language: String,
    opening: JoinSet<Option<Stream>>,
    live: Option<Stream>,
    words: Words,
    /// Where their speech ended before the pause they are in, and until when its words are waited for.
    pause: Option<(f64, Instant)>,
    /// What it was asked there.
    rest: Option<Rest>,
}

impl Second {
    /// Hears the line in `language` once `opens` is through.
    pub fn new(
        language: String,
        opens: impl Future<Output = Option<Stream>> + Send + 'static,
    ) -> Self {
        let mut opening = JoinSet::new();
        opening.spawn(opens);
        Self {
            language,
            opening,
            live: None,
            words: Words::default(),
            pause: None,
            rest: None,
        }
    }

    fn gone(&mut self, why: &str) {
        if let Some(live) = self.live.take() {
            live.failed(why);
            log(&format!("the second language: {why}"));
        }
        self.rest = None;
    }

    pub fn hears(&mut self, samples: &[i16]) {
        if self.live.as_mut().is_some_and(|live| !live.hear(samples)) {
            self.gone("speech to text takes no more sound");
        }
    }

    /// They pause, their last speech at `spoke` seconds: it is asked for its words.
    pub fn pauses(&mut self, spoke: f64) {
        self.pause = Some((spoke, Instant::now() + LAST_WORDS));
        self.asks();
    }

    fn asks(&mut self) {
        if let (Some((spoke, by)), Some(live)) = (self.pause, &mut self.live) {
            let rest = Rest::ask(live, &self.words, spoke);
            self.rest = rest.map(|rest| Rest { by, ..rest });
        }
    }

    pub fn speaks(&mut self) {
        (self.pause, self.rest) = (None, None);
    }

    /// Until when its answer is waited for; none when there is none to come.
    pub fn waits(&self) -> Option<Instant> {
        let opens = self.live.is_none() && !self.opening.is_empty();
        let asked = self.rest.is_some_and(|rest| rest.is == Is::Asked);
        let (_, by) = self.pause.filter(|_| opens || asked)?;
        (by > Instant::now()).then_some(by)
    }

    /// Takes the next thing that comes from it. `sound` is all of the line so far.
    pub async fn goes_on(&mut self, sound: &[i16]) {
        let Some(live) = &mut self.live else {
            match self.opening.join_next().await {
                Some(Ok(Some(mut live))) => {
                    if sound.is_empty() || live.start_with(sound) {
                        self.live = Some(live);
                        self.asks();
                    }
                    return;
                }
                Some(_) => return,
                None => return std::future::pending().await,
            }
        };
        match live.said().await {
            Some(Said::Heard(heard)) => {
                let (to, asked_for) = (heard.to, heard.asked_for);
                self.words.add(heard);
                if let Some(rest) = &mut self.rest {
                    rest.heard(live, &self.words, to, asked_for);
                }
            }
            Some(Said::Gone(why)) => self.gone(&why),
            None => self.gone("speech to text is gone"),
        }
    }

    /// The line is over, its last speech at `spoke` seconds: no more sound comes, and it is asked for all.
    pub fn over(&mut self, spoke: f64) {
        self.pauses(spoke);
        if let Some(live) = &mut self.live {
            live.over();
        }
    }

    /// Until it has answered, or has had its time.
    pub async fn answers(&mut self, sound: &[i16]) {
        while let Some(by) = self.waits() {
            let _ = timeout_at(by, self.goes_on(sound)).await;
        }
    }

    /// Whether it may have had a word in the first `spoke` seconds, as far as it has heard.
    pub fn none_in(&self, spoke: f64) -> bool {
        self.live.is_none() || self.words.none_in(spoke)
    }

    /// Whose reading the line is: what the `first` had, in `language` and so sure of it, or this one's. `write` puts the lamp's name
    /// where the sound has it. In which language it is, is told only where both were read.
    pub fn surer(
        &self,
        first: Read,
        sure: Option<f64>,
        language: &str,
        write: impl Fn(&str, &Words) -> String,
    ) -> (Read, Option<OfTwo>) {
        if self.live.is_none() || self.rest.is_none_or(|rest| rest.is != Is::Here) {
            return (first, None);
        }
        let of = |language: &str, other: Option<OtherReading>| {
            let language = language.to_owned();
            Some(OfTwo { language, other })
        };
        let other = |language: &str, words: &str| {
            let language = language.to_owned();
            kept(words).map(|words| OtherReading { language, words })
        };
        let Some(second) = self.words.settled() else {
            let of_two = matches!(first, Read::Words(_)).then(|| of(language, None));
            return (first, of_two.flatten());
        };
        let surer = sure
            .zip(self.words.sure())
            .is_some_and(|(first, second)| second > first);
        match first {
            Read::Words(first) if surer => {
                let of_two = of(&self.language, other(language, &first));
                (Read::Words(write(second, &self.words)), of_two)
            }
            Read::Words(first) => {
                let of_two = of(language, other(&self.language, second));
                (Read::Words(first), of_two)
            }
            Read::Nothing => (
                Read::Words(write(second, &self.words)),
                of(&self.language, None),
            ),
            // Nothing was compared.
            Read::Failed | Read::Early(_) => (Read::Words(write(second, &self.words)), None),
        }
    }
}
