//! The caller's line, including speech before the name: heard by the better reader as it comes, with the time of
//! each word. The room's reader goes on with the line beside it, for this may turn out to be nobody's call.
use crate::{
    stream::{Said, Service, Stream},
    words::{Word, Words},
};
use tokio::task::JoinSet;

/// Let go of, it ends.
pub struct SinceName {
    /// Where it begins in the line's sound, in samples.
    from: usize,
    opening: JoinSet<Option<Stream>>,
    live: Option<Stream>,
    words: Words,
}

impl SinceName {
    pub fn new(service: Service, from: usize) -> Self {
        let mut opening = JoinSet::new();
        opening.spawn(async move { Stream::open(&service).await.ok() });
        Self {
            from,
            opening,
            live: None,
            words: Words::default(),
        }
    }

    /// More of the line's sound came. Until the connection is there, `sound` keeps it.
    pub fn hears(&mut self, samples: &[i16]) {
        // A gap would move every later word earlier. Drop this timed reading, even
        // if the writer could catch up. The room's own reading still has the line.
        if self.live.as_mut().is_some_and(|live| !live.hear(samples)) {
            self.live = None;
        }
    }

    /// All words so far, as soon as there are more: in seconds of the line's `sound`. None when they are heard no longer.
    pub async fn said(&mut self, sound: &[i16]) -> Option<Vec<Word>> {
        loop {
            let Some(live) = &mut self.live else {
                let mut live = self.opening.join_next().await?.ok()??;
                if !live.start_with(sound.get(self.from..).unwrap_or_default()) {
                    return None;
                }
                self.live = Some(live);
                continue;
            };
            let heard = match live.said().await {
                Some(Said::Heard(heard)) => heard,
                gone => {
                    let why = match gone {
                        Some(Said::Gone(why)) => why,
                        _ => "speech to text is gone".into(),
                    };
                    live.failed(&why);
                    return None;
                }
            };
            self.words.add(heard);
            if !self.words.each().is_empty() {
                let began = self.from as f64 / 16_000.0;
                let each = self.words.each().iter().map(|word| Word {
                    word: word.word.clone(),
                    from: began + word.from,
                    to: began + word.to,
                });
                return Some(each.collect());
            }
        }
    }
}

#[tokio::test]
async fn no_cut_from_a_reading_that_lost_a_block() {
    let mut reader = SinceName {
        from: 0,
        opening: JoinSet::new(),
        live: Some(crate::stream::tests::with_full_queue().await),
        words: Words::default(),
    };
    reader.hears(&[9; crate::turn::BLOCK]);
    assert!(reader.live.is_none());
    assert!(reader.said(&[]).await.is_none());
}
