//! One line's way from sound to words: live while it is said, and whole in one request when the live reading broke or
//! doesn't answer. Every line that is over gets exactly one [`Told::Read`], so nobody waits for a time.
//!
//! The first reader and the better one read a line alike, each by itself ([`Live`]).
use crate::{
    line::Read,
    stream::{Said, Stream},
    whole::Whole,
    words::Words,
};
use futures_util::future::BoxFuture;
use std::time::Duration;
use tokio::{
    sync::mpsc,
    task::JoinSet,
    time::{Instant, sleep_until, timeout_at},
};

/// How long the live reading may take for its last words, the same as `pai-voice` gives it. Then the line is read
/// whole. At a pause nobody waits longer either.
pub const LAST_WORDS: Duration = Duration::from_secs(1);

/// Who reads the line, and how they hear it live.
pub enum Live {
    /// The first reader, on a connection opened before the line began; none when there was none in time.
    First(Option<Stream>),
    /// The better reader, begun in the middle of the line and given all of it so far. Its connection opens while the line
    /// goes on; with none, it doesn't listen live. What it can't tell live at a pause it reads whole there: if nobody
    /// speaks after the pause, that is all of the line.
    Better(Option<BoxFuture<'static, Option<Stream>>>),
}

/// What the line brings. The sender gone without [`Sound::Over`] is a line nobody may read: the senses shut.
#[derive(Clone, Debug)]
pub enum Sound {
    Heard(Vec<i16>),
    /// The person pauses since `since_us`: what has been said so far is asked for. `spoke`: when that was, in seconds of
    /// the line's sound.
    Pause {
        since_us: u64,
        spoke: f64,
    },
    /// They went on.
    Speaks,
    /// The line is over, its last speech at `spoke` seconds of its sound.
    Over {
        spoke: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// The settled words so far.
    Grew(String),
    /// All that was said by the pause since then; none when there are no words, or speech to text didn't tell in time.
    Paused(u64, Option<String>),
    /// The line is over and this is how its reading went. The last.
    Read(Read),
    /// As [`Told::Read`], of a line that was read whole in one request.
    Whole(Read),
    /// For the journal: why it wasn't read live to its end.
    Broke(String),
}

/// The words up to where they last spoke, asked of the live reading. How much of the quiet after it an answer takes in
/// says nothing about them.
#[derive(Clone, Copy)]
struct Rest {
    spoke: f64,
    /// How far its last answer to an ask went.
    answered: Option<f64>,
    is: Is,
    by: Instant,
}

#[derive(Clone, Copy, PartialEq)]
enum Is {
    Asked,
    Here,
    /// It has not had all of the sound: what words it has are not all there were.
    Missed,
}

impl Rest {
    /// Asks for them, unless they are here. None when it takes no more.
    fn ask(live: &mut Stream, words: &Words, spoke: f64) -> Option<Self> {
        let here = words.covers(spoke);
        (here || live.ask()).then(|| Self {
            spoke,
            answered: None,
            is: if here { Is::Here } else { Is::Asked },
            by: Instant::now() + LAST_WORDS,
        })
    }

    /// Its next result, which `words` has. One that stops short of their speech is asked again: Nova, asked at a pause,
    /// was 0.5 to 1 s behind (hear-m2 on #12964, 26 Dec). When that goes no further, the rest never reached it.
    fn heard(&mut self, live: &mut Stream, words: &Words, to: f64, asked_for: bool) {
        if words.covers(self.spoke) {
            self.is = Is::Here;
        } else if asked_for && self.is == Is::Asked {
            if self.answered.is_some_and(|before| to <= before) || !live.ask() {
                self.is = Is::Missed;
            }
            self.answered = Some(to);
        }
    }
}

/// Reads one line, and gives its sound back: it may be read again. None when the senses shut.
pub async fn read(
    live: Live,
    whole: &Whole,
    mut sounds: mpsc::UnboundedReceiver<Sound>,
    mut told: impl FnMut(Told),
) -> Option<Vec<i16>> {
    let (mut sound, mut words) = (Vec::new(), Words::default());
    let (mut live, mut opening, better) = match live {
        Live::First(live) => (live, None, false),
        Live::Better(opening) => (None, opening, true),
    };
    if live.is_none() && !better {
        told(Told::Broke("no live connection as it began".into()));
    }
    // The whole reading begun at a pause; let go of, it ends. And since when they paused, until it is told.
    let mut ahead = JoinSet::new();
    let mut ahead_of = None;
    let mut pause: Option<(u64, Rest)> = None;
    // They are quiet since a pause all of whose words are here: these are the line's words.
    let mut said_all = false;
    let spoke = loop {
        // What it was asked at a pause is here, or won't come.
        if let Some((since_us, rest)) = pause {
            let here = live.is_some() && rest.is == Is::Here;
            if live.is_none() || rest.is != Is::Asked || rest.by <= Instant::now() {
                if here || !better {
                    let words = words.settled().filter(|_| here);
                    told(Told::Paused(since_us, words.map(str::to_owned)));
                } else {
                    let (whole, sound) = (whole.clone(), sound.clone());
                    ahead.spawn(async move { whole_read(&whole, &sound).await });
                    ahead_of = Some(since_us);
                }
                (pause, said_all) = (None, here);
            }
        }
        let by = pause
            .as_ref()
            .map_or_else(Instant::now, |(_, rest)| rest.by);
        tokio::select! {
            () = sleep_until(by), if pause.is_some() => {}
            opened = opened(&mut opening) => {
                opening = None;
                live = opened;
                if !live.as_mut().is_some_and(|live| live.hear(&sound)) {
                    live = None;
                    told(Told::Broke("no live connection in the middle of it".into()));
                }
            }
            next = sounds.recv() => {
                let taken = match next {
                    None => return None,
                    Some(Sound::Over { spoke }) => break spoke,
                    Some(Sound::Speaks) => {
                        (pause, said_all) = (None, false);
                        (ahead, ahead_of) = (JoinSet::new(), None);
                        true
                    }
                    Some(Sound::Pause { since_us, spoke }) => {
                        let rest = live.as_mut().map(|live| Rest::ask(live, &words, spoke));
                        let taken = rest.is_none_or(|rest| rest.is_some());
                        // Without the live reading nobody waits for it.
                        let nobody = Rest {
                            spoke,
                            answered: None,
                            is: Is::Missed,
                            by: Instant::now(),
                        };
                        pause = Some((since_us, rest.flatten().unwrap_or(nobody)));
                        taken
                    }
                    Some(Sound::Heard(samples)) => {
                        sound.extend_from_slice(&samples);
                        live.as_mut().is_none_or(|live| live.hear(&samples))
                    }
                };
                if !taken {
                    live = None;
                    told(Told::Broke("speech to text takes no more sound".into()));
                }
            }
            Some(read) = ahead.join_next(), if ahead_of.is_some() => {
                if let Ok(read) = read {
                    if let (Some(since_us), Read::Words(words)) = (ahead_of, &read.0) {
                        told(Told::Paused(since_us, Some(words.clone())));
                    }
                    // Here for the line, should it be over in this pause.
                    ahead.spawn(std::future::ready(read));
                }
                ahead_of = None;
            }
            said = next(&mut live) => match said {
                Ok(heard) => {
                    let (to, asked_for) = (heard.to, heard.asked_for);
                    if words.add(heard) && let Some(words) = words.settled() {
                        told(Told::Grew(words.to_owned()));
                    }
                    if let Some(((_, rest), live)) = pause.as_mut().zip(live.as_mut()) {
                        rest.heard(live, &words, to, asked_for);
                    }
                }
                Err(why) => {
                    live = None;
                    told(Told::Broke(why));
                }
            }
        }
    };
    // Begun at the pause it was over in, this is all of it.
    if let Some(Ok((read, why))) = ahead.join_next().await {
        if read != Read::Failed {
            told(Told::Whole(read));
            return Some(sound);
        }
        told(Told::Broke(why.unwrap_or_default()));
    }
    if let Some(mut stream) = live.take() {
        // What it heard already may be all there is; else it is asked for the rest.
        let mut why = None;
        if !(said_all && words.is_settled()) {
            let mut rest = Rest::ask(&mut stream, &words, spoke);
            if rest.is_none() {
                why = Some("speech to text takes no more sound".to_owned());
            }
            while let Some(rest) = rest.as_mut().filter(|rest| rest.is == Is::Asked)
                && why.is_none()
            {
                match timeout_at(rest.by, stream.said()).await {
                    Ok(Some(Said::Heard(heard))) => {
                        let (to, asked_for) = (heard.to, heard.asked_for);
                        words.add(heard);
                        rest.heard(&mut stream, &words, to, asked_for);
                    }
                    Ok(Some(Said::Gone(gone))) => why = Some(gone),
                    Ok(None) => why = Some("speech to text is gone".into()),
                    Err(_) => why = Some("no last words in time".into()),
                }
            }
            if rest.is_some_and(|rest| rest.is == Is::Missed) {
                why = Some("speech to text has not had all of the sound".into());
            }
        }
        match why {
            None => {
                stream.close();
                let words = words.settled().map(str::to_owned);
                told(Told::Read(words.map_or(Read::Nothing, Read::Words)));
                return Some(sound);
            }
            Some(why) => told(Told::Broke(why)),
        }
    }
    let (read, why) = whole_read(whole, &sound).await;
    if let Some(why) = why {
        told(Told::Broke(why));
    }
    // What it had before it broke off is more than nothing.
    told(match words.all().filter(|_| read == Read::Failed) {
        Some(early) => Told::Read(Read::Early(early)),
        None => Told::Whole(read),
    });
    Some(sound)
}

/// The connection that opens in the middle of the line, or that there is none. With none to come, never.
async fn opened(opening: &mut Option<BoxFuture<'static, Option<Stream>>>) -> Option<Stream> {
    match opening {
        Some(opening) => opening.await,
        None => std::future::pending().await,
    }
}

/// Reads a whole line in one request, and says why when it couldn't.
pub async fn whole_read(whole: &Whole, sound: &[i16]) -> (Read, Option<String>) {
    match whole.read(sound).await {
        Ok(Some(words)) => (Read::Words(words), None),
        Ok(None) => (Read::Nothing, None),
        Err(error) => (Read::Failed, Some(error.to_string())),
    }
}

/// The live reading's next result, or why there is none any more. With no live reading, never.
async fn next(live: &mut Option<Stream>) -> Result<crate::words::Heard, String> {
    match live {
        None => std::future::pending().await,
        Some(stream) => match stream.said().await {
            Some(Said::Heard(heard)) => Ok(heard),
            Some(Said::Gone(why)) => Err(why),
            None => Err("speech to text is gone".into()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::Service;
    use futures_util::{SinkExt, StreamExt};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    use tokio_tungstenite::tungstenite::Message;

    fn service(address: String) -> Service {
        Service {
            address,
            key: "the-key".into(),
            signs: "Bearer",
            language: "en".into(),
            terms: Vec::new(),
        }
    }

    /// How the live service behaves: it gives these words at each `Finalize`, in turn, and after the last does this. With
    /// "…" after them it hasn't heard the last half second yet.
    #[derive(Clone, Copy, PartialEq)]
    enum Then {
        Stays,
        Closes,
        Hangs,
    }

    /// Of a longer message Parakeet keeps so many samples and drops the rest.
    const KEEPS: usize = 1_920;

    async fn live(answers: &'static [&'static str], then: Then) -> Stream {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("ws://{}/live", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
            let (mut samples, mut from, mut answers) = (0, 0.0, answers.iter());
            while let Some(Ok(message)) = socket.next().await {
                match message {
                    Message::Binary(sound) => samples += (sound.len() / 2).min(KEEPS),
                    Message::Text(text) if text.contains("Finalize") => {
                        let Some(words) = answers.next() else {
                            match then {
                                Then::Closes => return,
                                Then::Stays | Then::Hangs => continue,
                            }
                        };
                        // As Nova does: 0.06 s short of what it was sent, or far behind.
                        let behind = if words.ends_with('…') { 9_000 } else { 960 };
                        let to = f64::from(u32::try_from(samples - behind).unwrap()) / 16_000.0;
                        let words = words.trim_end_matches('…');
                        let result = serde_json::json!({
                            "type": "Results", "is_final": true, "from_finalize": true,
                            "start": from, "duration": to - from,
                            "channel": {"alternatives": [{"transcript": words}]},
                        });
                        from = to;
                        let result = Message::text(result.to_string());
                        socket.send(result).await.unwrap();
                    }
                    _ => {}
                }
            }
        });
        Stream::open(&service(address)).await.unwrap()
    }

    /// The service for whole lines: it answers each request with `status` and `words`.
    async fn whole(status: &'static str, words: &'static str) -> Whole {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/whole", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let (mut got, mut piece) = (0, [0; 65_536]);
                // A second of sound and more.
                while got < 32_000 {
                    got += socket.read(&mut piece).await.unwrap();
                }
                let body = serde_json::json!({"results": {"channels": [{"alternatives": [{"transcript": words}]}]}})
                    .to_string();
                let length = body.len();
                let answer = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
                );
                let _ = socket.write_all(answer.as_bytes()).await;
            }
        });
        Whole::new(&service(address)).unwrap()
    }

    /// A line of two seconds of speech with a pause after the first, each heard with 200 ms of quiet after it.
    async fn line(live: Option<Stream>, whole: &Whole) -> Vec<Told> {
        let (says, sounds) = mpsc::unbounded_channel();
        let (tells, mut told) = mpsc::unbounded_channel();
        let mut all = Vec::new();
        let speaks = async {
            for part in 0..2 {
                if part == 1 {
                    says.send(Sound::Speaks).unwrap();
                }
                for _ in 0..50 {
                    says.send(Sound::Heard(vec![9; 320])).unwrap();
                }
                says.send(Sound::Heard(vec![0; 3_200])).unwrap();
                if part == 0 {
                    says.send(Sound::Pause {
                        since_us: 7,
                        spoke: 1.0,
                    })
                    .unwrap();
                    // They go on once the words by the pause are told.
                    while !matches!(all.last(), Some(Told::Paused(..))) {
                        all.push(told.recv().await.unwrap());
                    }
                }
            }
            says.send(Sound::Over { spoke: 2.2 }).unwrap();
        };
        let reads = read(Live::First(live), whole, sounds, |one| {
            tells.send(one).unwrap();
        });
        tokio::join!(speaks, reads);
        drop(tells);
        while let Some(one) = told.recv().await {
            all.push(one);
        }
        all
    }

    fn words(words: &str) -> Told {
        Told::Read(Read::Words(words.into()))
    }

    #[tokio::test]
    async fn a_line_grows_at_its_pause_and_is_read_live_to_its_end() {
        let whole = whole("500 Not asked", "").await;
        let live = live(&["Hey Lamp,", "what time is it?"], Then::Stays).await;
        assert_eq!(
            line(Some(live), &whole).await,
            [
                Told::Grew("Hey Lamp,".into()),
                Told::Paused(7, Some("Hey Lamp,".into())),
                words("Hey Lamp, what time is it?")
            ]
        );
    }

    /// They said nothing since the pause, so its words are the line's, and nobody is asked again: this service would
    /// give more.
    #[tokio::test]
    async fn a_line_over_in_its_pause_has_the_words_it_had_there() {
        let whole = whole("500 Not asked", "").await;
        let live = live(&["Hey Lamp.", "not asked for"], Then::Stays).await;
        let (says, sounds) = mpsc::unbounded_channel();
        let (tells, mut told) = mpsc::unbounded_channel();
        says.send(Sound::Heard(vec![9; 16_000])).unwrap();
        says.send(Sound::Heard(vec![0; 3_200])).unwrap();
        says.send(Sound::Pause {
            since_us: 7,
            spoke: 1.0,
        })
        .unwrap();
        let reads = read(Live::First(Some(live)), &whole, sounds, |one| {
            tells.send(one).unwrap();
        });
        let ends = async {
            while !matches!(told.recv().await, Some(Told::Paused(7, Some(_)))) {}
            says.send(Sound::Heard(vec![0; 6_400])).unwrap();
            says.send(Sound::Over { spoke: 1.0 }).unwrap();
            told.recv().await
        };
        let (last, _) = tokio::join!(ends, reads);
        assert_eq!(last, Some(words("Hey Lamp.")));
    }

    /// The better reader, begun when a second of the line was said, with a pause right after: what it says there and, once
    /// the line is over, last. `goes_on`: they speak once more after the pause.
    async fn better(
        opening: Option<BoxFuture<'static, Option<Stream>>>,
        whole: &Whole,
        goes_on: bool,
    ) -> Vec<Told> {
        let (says, sounds) = mpsc::unbounded_channel();
        let (tells, mut told) = mpsc::unbounded_channel();
        says.send(Sound::Heard(vec![9; 16_000])).unwrap();
        let reads = read(Live::Better(opening), whole, sounds, |one| {
            tells.send(one).unwrap();
        });
        let speaks = async {
            // Its connection is open by now, if one comes.
            tokio::time::sleep(Duration::from_millis(100)).await;
            says.send(Sound::Heard(vec![0; 3_200])).unwrap();
            let pause = |since_us, spoke| Sound::Pause { since_us, spoke };
            says.send(pause(7, 1.0)).unwrap();
            let mut all = Vec::new();
            let mut until_paused = async |all: &mut Vec<Told>| {
                while !matches!(all.last(), Some(Told::Paused(_, Some(_)))) {
                    all.push(told.recv().await.unwrap());
                }
            };
            until_paused(&mut all).await;
            let mut spoke = 1.0;
            if goes_on {
                says.send(Sound::Speaks).unwrap();
                says.send(Sound::Heard(vec![9; 16_000])).unwrap();
                says.send(Sound::Heard(vec![0; 3_200])).unwrap();
                spoke = 2.2;
            }
            says.send(Sound::Over { spoke }).unwrap();
            all.push(told.recv().await.unwrap());
            all
        };
        let (all, sound) = tokio::join!(speaks, reads);
        assert!(sound.is_some_and(|sound| sound.len() >= 19_200));
        all
    }

    fn opens(stream: Stream) -> Option<BoxFuture<'static, Option<Stream>>> {
        Some(Box::pin(async { Some(stream) }))
    }

    /// Begun in the middle of the line, it is given what was said before, and answers live: nothing is sent whole.
    #[tokio::test]
    async fn the_better_reader_listens_from_the_middle_of_a_line_on() {
        let whole = whole("500 Not asked", "").await;
        let paused = |words: &str| Told::Paused(7, Some(words.into()));
        for goes_on in [false, true] {
            let live = live(&["Hey Lamp,", "what's this?"], Then::Stays).await;
            let last = if goes_on {
                "Hey Lamp, what's this?"
            } else {
                "Hey Lamp,"
            };
            let told = better(opens(live), &whole, goes_on).await;
            let grew = Told::Grew("Hey Lamp,".into());
            assert_eq!(told[..2], [grew, paused("Hey Lamp,")]);
            // While they go on it grows once more, or is over.
            let more = Told::Grew(last.into());
            assert!(told[2] == words(last) || told[2] == more, "{told:?}");
        }
    }

    /// With no live connection, one that isn't open yet, or one that lost some of the sound, it reads the line whole at
    /// the pause: told there, and all of the line when nobody spoke after it. When they go on, that half is let go.
    #[tokio::test]
    async fn what_the_better_reader_cant_tell_live_it_reads_whole_at_the_pause() {
        let whole = whole("200 OK", "Hey Lamp, what's this?").await;
        let all = || "Hey Lamp, what's this?".to_owned();
        let never: BoxFuture<'static, Option<Stream>> = Box::pin(std::future::pending());
        let lost = opens(live(&["Hey…", "…"], Then::Stays).await);
        for (opening, goes_on) in [
            (None, false),
            (None, true),
            (Some(never), false),
            (lost, false),
        ] {
            let told = better(opening, &whole, goes_on).await;
            let said = |told: &&Told| !matches!(told, Told::Grew(_));
            let told: Vec<&Told> = told.iter().filter(said).collect();
            let paused = Told::Paused(7, Some(all()));
            assert_eq!(told, [&paused, &Told::Whole(Read::Words(all()))]);
        }
    }

    /// It hadn't heard all of it when it was asked: "Hey" for "Hey Lamp." (hear-m2, 24 Dec). Asked again, it has. One
    /// that gets no further has lost some, so its words aren't taken for all: the line is read whole, at once.
    #[tokio::test]
    async fn an_answer_short_of_what_they_said_is_asked_for_again_at_once() {
        let whole = whole("200 OK", "All of it.").await;
        for (answers, at_the_pause, last) in [
            (
                &["Hey…", "Lamp,", "play…", "jazz."][..],
                Some("Hey Lamp,"),
                words("Hey Lamp, play jazz."),
            ),
            (
                &["Lamp,…", "…", "play jazz.…", "…"],
                None,
                Told::Whole(Read::Words("All of it.".into())),
            ),
        ] {
            let began = Instant::now();
            let told = line(Some(live(answers, Then::Hangs).await), &whole).await;
            // Not the second each of the two asks may take.
            assert!(began.elapsed() < LAST_WORDS * 2, "{:?}", began.elapsed());
            let paused = Told::Paused(7, at_the_pause.map(str::to_owned));
            assert!(told.contains(&paused), "{told:?}");
            assert_eq!(told.last(), Some(&last));
        }
    }

    #[tokio::test]
    async fn a_sound_with_no_words_is_read_and_has_none() {
        let whole = whole("500 Not asked", "").await;
        let live = live(&["", ""], Then::Stays).await;
        assert_eq!(
            line(Some(live), &whole).await,
            [Told::Paused(7, None), Told::Read(Read::Nothing)]
        );
    }

    #[tokio::test]
    async fn a_live_reading_that_breaks_or_hangs_is_read_whole() {
        let whole = whole("200 OK", "Hey Lamp, what time is it?").await;
        let all = "Hey Lamp, what time is it?";
        for (then, why) in [
            (Then::Closes, "speech to text"),
            (Then::Hangs, "no last words in time"),
        ] {
            let told = line(Some(live(&["Hey Lamp,"], then).await), &whole).await;
            let [Told::Grew(_), Told::Paused(..), Told::Broke(broke), last] = &told[..] else {
                panic!("{told:?}")
            };
            assert!(broke.starts_with(why), "{broke}");
            assert_eq!(last, &Told::Whole(Read::Words(all.into())));
        }
        let told = line(None, &whole).await;
        assert!(
            matches!(&told[..], [Told::Broke(_), Told::Paused(7, None), Told::Whole(Read::Words(last))] if last == all)
        );
    }

    #[tokio::test]
    async fn a_line_nobody_could_read_says_so() {
        let whole = whole("503 Busy", "").await;
        let told = line(None, &whole).await;
        assert_eq!(told.last(), Some(&Told::Whole(Read::Failed)));
        assert_eq!(told.len(), 4);
    }

    /// The network went in the middle of the line: "Hey Lamp," was there, and is told as what it is.
    #[tokio::test]
    async fn words_from_before_it_broke_off_are_told_when_nobody_can_read_it() {
        let whole = whole("503 Busy", "").await;
        let told = line(Some(live(&["Hey Lamp,"], Then::Closes).await), &whole).await;
        let early = Told::Read(Read::Early("Hey Lamp,".into()));
        assert_eq!(told.last(), Some(&early), "{told:?}");
        let mut lines = crate::line::Lines::new("run".into());
        lines.began(1, pai_msgs::HeardBy::Nova, pai_msgs::OpenedBy::Person);
        lines.ended(2, 3);
        let (line, _) = lines
            .read("run-line-1", Read::Early("Hey Lamp,".into()))
            .unwrap();
        line.check().unwrap();
        assert!(line.sound.unwrap().early && !line.words_unknown);
        assert_eq!(line.words.as_deref(), Some("Hey Lamp,"));
    }

    #[tokio::test]
    async fn a_line_the_senses_shut_on_is_told_nothing_of() {
        let whole = whole("200 OK", "My secret").await;
        let (says, sounds) = mpsc::unbounded_channel();
        says.send(Sound::Heard(vec![9; 320])).unwrap();
        drop(says);
        let live = live(&["My secret"], Then::Stays).await;
        read(Live::First(Some(live)), &whole, sounds, |told| {
            panic!("{told:?}")
        })
        .await;
    }
}
