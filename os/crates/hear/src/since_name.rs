//! The caller's line, including speech before the name: heard by the better reader as it comes, with the time of
//! each word. The room's reader goes on with the line beside it, for this may turn out to be nobody's call.
//!
//! **What was said already is read as one recording, and what comes from then on live.** A live reader works through sound that is
//! given to it at once hardly faster than it was spoken (`docs/pai-hear.md`), so of a line that is half a minute old it had the first
//! word half a minute later, or never: the new sound waited behind the old until there was no more room for it (28 Dec). The live
//! one begins with the last word of the recording, so that none is cut in two where they meet: some two seconds, however old the line.
use crate::{
    stream::{Said, Service, Stream},
    whole::Whole,
    words::{Word, Words},
};
use tokio::task::JoinSet;

/// Let go of, it ends.
pub struct SinceName {
    /// Where the live reading begins in the line's sound, in samples.
    from: usize,
    opening: JoinSet<Option<Stream>>,
    live: Option<Stream>,
    words: Words,
    /// The words before that, once they are read, and how many of them the live reading hasn't as well.
    before: Vec<Word>,
    only_before: usize,
    earlier: JoinSet<Option<Vec<Word>>>,
}

impl SinceName {
    /// From `from` on, live: just begun.
    pub fn new(service: Service, from: usize) -> Self {
        let mut opening = JoinSet::new();
        opening.spawn(async move { Stream::open(&service).await.ok() });
        Self {
            from,
            opening,
            live: None,
            words: Words::default(),
            before: Vec::new(),
            only_before: 0,
            earlier: JoinSet::new(),
        }
    }

    /// The same of a line whose `sound` so far has been said already: `whole` reads that.
    pub fn beside(service: Service, whole: Whole, sound: Vec<i16>) -> Self {
        let mut since_name = Self::new(service, sound.len());
        if !sound.is_empty() {
            since_name.earlier.spawn(async move {
                let (words, each) = whole.heard(&sound).await.ok()?;
                // Words without times can't be put before the others.
                (words.is_empty() || !each.is_empty()).then_some(each)
            });
        }
        since_name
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
            // Whose words the later ones are is only known beside the earlier.
            if let Some(before) = self.earlier.join_next().await {
                self.before = before.ok()??;
                self.only_before = self.before.len().saturating_sub(1);
                // In the middle between the last two words, as where a line is cut.
                self.from = match self.before.as_slice() {
                    [] => self.from,
                    [_] => 0,
                    [.., one, last] => (f64::midpoint(one.to, last.from) * 16_000.0) as usize,
                };
                if self.before.is_empty() {
                    continue;
                }
                return Some(self.before.clone());
            }
            let sound = sound.get(self.from..).unwrap_or_default();
            if !heard_live(&mut self.live, &mut self.opening, &mut self.words, sound).await? {
                continue;
            }
            if !self.words.each().is_empty() {
                let began = self.from as f64 / 16_000.0;
                let live = self.words.each().iter().map(|word| Word {
                    word: word.word.clone(),
                    from: began + word.from,
                    to: began + word.to,
                });
                let before = self.before[..self.only_before].iter().cloned();
                return Some(before.chain(live).collect());
            }
        }
    }
}

/// Whether the live reading has anything new; none once it is gone.
async fn heard_live(
    live: &mut Option<Stream>,
    opening: &mut JoinSet<Option<Stream>>,
    words: &mut Words,
    sound: &[i16],
) -> Option<bool> {
    let Some(stream) = live else {
        let mut stream = opening.join_next().await?.ok()??;
        if !stream.start_with(sound) {
            return None;
        }
        *live = Some(stream);
        return Some(false);
    };
    let heard = match stream.said().await {
        Some(Said::Heard(heard)) => heard,
        gone => {
            let why = match gone {
                Some(Said::Gone(why)) => why,
                _ => "speech to text is gone".into(),
            };
            stream.failed(&why);
            return None;
        }
    };
    words.add(heard);
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{SinkExt, StreamExt};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    use tokio_tungstenite::tungstenite::Message;

    const HALF_A_SECOND: usize = 8_000;

    #[tokio::test]
    async fn no_cut_from_a_reading_that_lost_a_block() {
        let mut reader = SinceName {
            from: 0,
            opening: JoinSet::new(),
            live: Some(crate::stream::tests::with_full_queue().await),
            words: Words::default(),
            before: Vec::new(),
            only_before: 0,
            earlier: JoinSet::new(),
        };
        reader.hears(&[9; crate::turn::BLOCK]);
        assert!(reader.live.is_none());
        assert!(reader.said(&[]).await.is_none());
    }

    /// A word each half second of what it was given: `name` and which.
    fn words(name: &str, samples: usize) -> serde_json::Value {
        let words = (0..samples / HALF_A_SECOND).map(|n| {
            let from = n as f64 / 2.0;
            serde_json::json!({"word": format!("{name}{n}"), "start": from + 0.05, "end": from + 0.45})
        });
        let words: Vec<_> = words.collect();
        let said: Vec<_> = words
            .iter()
            .filter_map(|word| word["word"].as_str())
            .collect();
        serde_json::json!({"alternatives": [{"transcript": said.join(" "), "words": words}]})
    }

    fn service(address: String) -> Service {
        Service {
            address,
            key: "the-key".into(),
            signs: "Bearer",
            language: "en".into(),
            terms: Vec::new(),
            path: "listen",
            near: Default::default(),
        }
    }

    /// Called half a minute into a line: the words so far are there after one reading, and the live reader is given no more of
    /// them than the last one. Given all of it at once, it had the first word half a minute later.
    #[tokio::test]
    async fn what_was_said_already_is_read_as_one_recording() {
        let (live, whole) = (
            TcpListener::bind("127.0.0.1:0").await.unwrap(),
            TcpListener::bind("127.0.0.1:0").await.unwrap(),
        );
        let (live_at, whole_at) = (live.local_addr().unwrap(), whole.local_addr().unwrap());
        let given = Arc::new(AtomicUsize::new(0));
        let had = given.clone();
        tokio::spawn(async move {
            let (socket, _) = live.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
            while let Some(Ok(Message::Binary(sound))) = socket.next().await {
                let samples = had.fetch_add(sound.len() / 2, Ordering::SeqCst) + sound.len() / 2;
                let said = serde_json::json!({"type": "Results", "is_final": false, "start": 0.0,
                    "duration": samples as f64 / 16_000.0, "channel": words("live", samples)});
                socket.send(Message::text(said.to_string())).await.unwrap();
            }
        });
        tokio::spawn(async move {
            let (mut socket, _) = whole.accept().await.unwrap();
            let (mut got, mut some) = (0, vec![0; 1 << 16]);
            while got < 2 * 60 * HALF_A_SECOND {
                got += socket.read(&mut some).await.unwrap();
            }
            let body =
                serde_json::json!({"results": {"channels": [words("whole", 60 * HALF_A_SECOND)]}})
                    .to_string();
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            socket.write_all((head + &body).as_bytes()).await.unwrap();
        });
        let whole = Whole::new(&service(format!("http://{whole_at}/listen"))).unwrap();
        let mut sound = vec![1; 60 * HALF_A_SECOND];
        let mut reader = SinceName::beside(
            service(format!("ws://{live_at}/listen")),
            whole,
            sound.clone(),
        );
        // They speak on meanwhile.
        sound.extend(vec![1; HALF_A_SECOND]);
        reader.hears(&sound[60 * HALF_A_SECOND..]);
        let before = reader.said(&sound).await.unwrap();
        assert_eq!((before.len(), before[59].word.as_str()), (60, "whole59"));
        let each = loop {
            let each = reader.said(&sound).await.unwrap();
            if each.len() > 60 {
                break each;
            }
        };
        let last = &each[59..];
        assert_eq!(
            (
                each[58].word.as_str(),
                last[0].word.as_str(),
                last[1].word.as_str()
            ),
            ("whole58", "live0", "live1")
        );
        assert!((last[1].from - 30.0).abs() < 0.1, "{:?}", last[1]);
        assert!(
            given.load(Ordering::SeqCst) <= 2 * HALF_A_SECOND + 1_000,
            "{given:?}"
        );
    }
}
