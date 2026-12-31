//! The caller's line, including speech before the name: heard by the better reader as it comes, with the time of
//! each word. The room's reader goes on with the line beside it, for this may turn out to be nobody's call.
//!
//! **What was said already is read as one recording, and what comes from then on live.** A live reader works through sound that is
//! given to it at once hardly faster than it was spoken (`docs/pai-hear.md`), so of a line that is half a minute old it had the first
//! word half a minute later, or never: the new sound waited behind the old until there was no more room for it (28 Dec). The live
//! one begins where the recording ends, with the last word if that end may have cut it in two. It doesn't begin at the last word that
//! was read: in a room that the reader can't make out that may be half a minute ago, all of it to be caught up with again.
use crate::{
    stream::{Said, Service, Stream},
    whole::Whole,
    words::{COVERED, Word, Words},
};
use tokio::task::JoinSet;

/// What is heard of a line in which the lamp was called.
#[derive(Clone, Debug, PartialEq)]
pub struct Followed {
    pub words: Vec<Word>,
    /// So far the reader has listened: what is said behind the words until then is speech it makes nothing of.
    pub listened: f64,
}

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
    /// Where the two meet was known beforehand, so the live reading needn't wait for the other.
    met: bool,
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
            met: true,
            earlier: JoinSet::new(),
        }
    }

    /// The same of a line whose `sound` so far has been said already: `whole` reads that. When it is asked as the name is said, `call` is
    /// where that began, in samples. The recording ends there and the live reading begins there, both at once: the call is heard in one
    /// piece, and only somebody else's word can be cut. At the sound's end it was cut in the middle of "Lamp", and the live reader had
    /// "Hey, set a timer" (4 of 9 rooms with the real ones, hear-m2 on #13038, 28 Dec).
    pub fn beside(
        service: Service,
        whole: Whole,
        mut sound: Vec<i16>,
        call: Option<usize>,
    ) -> Self {
        sound.truncate(call.unwrap_or(sound.len()));
        let mut since_name = Self::new(service, sound.len());
        since_name.met = call.is_some();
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

    /// All words so far, as soon as the reader has got further: in seconds of the line's `sound`. None when they are heard no longer.
    pub async fn said(&mut self, sound: &[i16]) -> Option<Followed> {
        loop {
            tokio::select! {
                Some(before) = self.earlier.join_next() => {
                    self.before = before.ok()??;
                    self.only_before = self.before.len();
                    let listened = self.from as f64 / 16_000.0;
                    if !self.met {
                        (self.from, self.only_before) = meets(&self.before, self.from);
                        self.met = true;
                    }
                    if self.words.each().is_empty() && !self.before.is_empty() {
                        return Some(Followed {
                            words: self.before.clone(),
                            listened,
                        });
                    }
                }
                more = heard_live(
                    &mut self.live,
                    &mut self.opening,
                    &mut self.words,
                    sound.get(self.from..).unwrap_or_default(),
                ), if self.met => {
                    if !more? {
                        continue;
                    }
                }
            }
            // Whose words the later ones are is only known beside the earlier.
            if !self.earlier.is_empty() {
                continue;
            }
            if !(self.words.each().is_empty() && self.before.is_empty()) {
                let began = self.from as f64 / 16_000.0;
                let live = self.words.each().iter().map(|word| Word {
                    word: word.word.clone(),
                    from: began + word.from,
                    to: began + word.to,
                });
                // The last word of the recording stands until the live reader has it too, from its beginning on.
                let only_before = match self.words.each() {
                    [] => self.before.len(),
                    _ => self.only_before,
                };
                let before = self.before[..only_before].iter().cloned();
                return Some(Followed {
                    words: before.chain(live).collect(),
                    listened: began + self.words.listened(),
                });
            }
        }
    }
}

/// Where the live reading begins, in samples, after a recording that ended at `end` and has the words `before`, and how many of
/// them it doesn't have as well. The recording was read to its end, "no word here" too. Only a word at that end may go on: the last
/// one it has, or one it couldn't make out, being cut. That one began no longer ago than its longest word takes.
fn meets(before: &[Word], end: usize) -> (usize, usize) {
    let ended = end as f64 / 16_000.0;
    let longest = (before.iter().map(|word| word.to - word.from)).fold(0.0, f64::max);
    let (from, only_before) = match before {
        [rest @ .., last] if last.to + COVERED >= ended => {
            // In the middle between two words, as where a line is cut, and never far from the last one.
            let gap = rest.last().map(|one| f64::midpoint(one.to, last.from));
            let near = last.from - COVERED;
            (gap.map_or(near, |gap| gap.max(near)), rest.len())
        }
        _ => {
            let read = before.last().map_or(0.0, |last| last.to + COVERED);
            (read.max(ended - longest - COVERED), before.len())
        }
    };
    ((from.max(0.0) * 16_000.0) as usize, only_before)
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
            met: true,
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
            None,
        );
        // They speak on meanwhile.
        sound.extend(vec![1; HALF_A_SECOND]);
        reader.hears(&sound[60 * HALF_A_SECOND..]);
        let before = reader.said(&sound).await.unwrap().words;
        assert_eq!((before.len(), before[59].word.as_str()), (60, "whole59"));
        let each = loop {
            let each = reader.said(&sound).await.unwrap().words;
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

    /// Half a minute of sound, by what the recording could read of it: the live reader is never given more than about a word of
    /// what was. By the last words that were read it was 25.5, 14.8 and 30 s of it (Hear 2, 28 Dec).
    #[test]
    fn what_could_not_be_read_is_not_given_to_the_live_reader_again() {
        let word = |from: f64, to: f64| Word {
            word: "one".into(),
            from,
            to,
        };
        let two = |one, last| vec![one, last];
        for (what, before, again, only_before) in [
            (
                "all of it",
                two(word(29.0, 29.4), word(29.5, 29.95)),
                0.55,
                1,
            ),
            (
                "nothing behind the 5th second",
                two(word(4.0, 4.4), word(4.5, 5.0)),
                0.55,
                2,
            ),
            (
                "a gap before the last",
                two(word(1.0, 1.4), word(29.0, 29.4)),
                0.45,
                2,
            ),
            (
                "a gap before one that is cut",
                two(word(1.0, 1.4), word(29.6, 30.0)),
                0.45,
                1,
            ),
            (
                "one under way",
                two(word(29.0, 29.4), word(29.4, 29.7)),
                0.25,
                2,
            ),
            ("one word, cut", vec![word(29.6, 30.0)], 0.45, 0),
            ("no word", Vec::new(), COVERED, 0),
        ] {
            let (from, only) = meets(&before, 60 * HALF_A_SECOND);
            let given = 30.0 - from as f64 / 16_000.0;
            assert!((given - again).abs() < 0.03, "{what}: {given}");
            assert_eq!(only, only_before, "{what}");
        }
        assert_eq!(meets(&[], 0), (0, 0));
    }

    /// Called at 28.7 s of half a minute: the recording ends there, whoever reads it, and the live reader begins there, without
    /// waiting for it.
    #[tokio::test]
    async fn a_call_just_now_is_heard_in_one_piece() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = listener.local_addr().unwrap();
        let sent = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (mut got, mut some) = (Vec::new(), vec![0; 1 << 16]);
            loop {
                let head = got.windows(4).position(|four| four == b"\r\n\r\n");
                let text = String::from_utf8_lossy(&got[..head.unwrap_or(0)]).into_owned();
                let long = text.split("content-length: ").nth(1);
                let long = long.and_then(|rest| rest.lines().next()?.parse::<usize>().ok());
                if let Some((head, long)) = head.zip(long)
                    && got.len() >= head + 4 + long
                {
                    return long;
                }
                let more = socket.read(&mut some).await.unwrap();
                got.extend_from_slice(&some[..more]);
            }
        });
        let whole = Whole::new(&service(format!("http://{at}/listen"))).unwrap();
        let (sound, call) = (vec![1; 60 * HALF_A_SECOND], 28.7 * 16_000.0);
        let live = service("ws://127.0.0.1:9/listen".into());
        let reader = SinceName::beside(live, whole, sound, Some(call as usize));
        assert_eq!((reader.from, reader.met), (call as usize, true));
        // Two bytes a sample, and what a WAV file says of itself.
        let seconds = (sent.await.unwrap() - 44) as f64 / 32_000.0;
        assert!((seconds - 28.7).abs() < 0.001, "{seconds}");
    }
}
