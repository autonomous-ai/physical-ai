//! One line's way from sound to words: live while it is said, and whole in one request when the live reading broke or
//! doesn't answer. Every line that is over gets exactly one [`Told::Read`], so nobody waits for a time.
use crate::{
    along::Along,
    line::Read,
    since_name::SinceName,
    stream::{Said, Service, Stream},
    whole::Whole,
    words::{Word, Words},
};
use std::time::Duration;
use tokio::{
    sync::mpsc,
    task::JoinSet,
    time::{Instant, sleep_until, timeout_at},
};

/// How long the live reading may take for its last words, the same as `pai-voice` gives it. Then the line is read
/// whole. At a pause nobody waits longer either.
pub const LAST_WORDS: Duration = Duration::from_secs(1);

/// What the line brings. The sender gone without [`Sound::Over`] is a line nobody may read: the senses shut.
#[derive(Debug)]
pub enum Sound {
    Heard(Vec<i16>),
    /// The person pauses since `since_us`: what has been said so far is asked for. `spoke`: when that was, in seconds of
    /// the line's sound.
    Pause {
        since_us: u64,
        spoke: f64,
    },
    /// The line is called, or may be: it will be read again whole. That begins at each pause from now on, and at once if
    /// they pause already: if nobody speaks after the pause, this is all of it. The better reader, where it is given, also
    /// listens `along` from now on ([`Along`]).
    Called {
        along: Option<Service>,
    },
    /// A sure opening name, before words the live reader gives no time for.
    Following {
        from: usize,
        service: Service,
    },
    /// They went on.
    Speaks,
    /// The lamp was called while somebody else talks: from the sample at `from` on, each word is told with its time.
    Beside {
        from: usize,
        service: Service,
    },
    /// The line is over, its last speech at `spoke` seconds of its sound.
    Over {
        spoke: f64,
    },
    /// The line was over at `spoke` seconds of its sound: what came after is somebody else's. Its words are these, by the
    /// better reader, or it is read whole.
    Another {
        spoke: f64,
        words: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// A word is heard, and none is settled yet.
    Word,
    /// The settled words so far.
    Grew(String),
    /// Every word since the lamp's name with its time, those too that may still change.
    SinceName(Vec<Word>),
    /// How the reading of all that was said by the pause since then went: no words in it, and none told in time, are two
    /// things.
    Paused(u64, Read),
    /// What a called line's second reading, begun at the pause since then, has of it, while they still pause. It goes with
    /// the line too, once that is over ([`Ahead`]).
    Better(u64, String),
    /// The line is over and this is how its reading went. The last.
    Read(Read),
    /// As [`Told::Read`], of a line that was read whole in one request.
    Whole(Read),
    /// For the journal: why it wasn't read live to its end.
    Broke(String),
}

/// A second reading begun at a pause, by one or two ways: the first that didn't fail has it. Empty when there is none. Let go
/// of, it ends.
pub type Ahead = JoinSet<(Read, Option<String>)>;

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

/// A line's connections, opened before it began; in a talk they have heard the lines before it ([`crate::talk`]).
///
/// A reader decides a word by what comes after it, and whoever is asked for all the words of a pause has to decide them with
/// nothing after: "Hey, mom." for "Hey Lamp," and a breath. Asked so in the middle of 175 lines it had 94 of them right to the
/// letter, asked once at their end 121 (hear-m2 on #12992, 27 Dec).
pub struct Live {
    /// Asked at every pause, for whoever needs words there. None when there was none in time.
    pub at_pauses: Option<Stream>,
    /// Hears the same and is asked once, when the line is over: its words are the line's, if the other had to settle some
    /// before that. None for a line that the better reader reads whole.
    pub in_one: Option<Stream>,
}

/// Reads one line, and gives its sound back: it may be read again, and that may have begun. None when the senses shut.
pub async fn read(
    live: Live,
    whole: &Whole,
    mut sounds: mpsc::UnboundedReceiver<Sound>,
    mut told: impl FnMut(Told),
) -> Option<(Vec<i16>, Ahead)> {
    let Live {
        at_pauses: mut live,
        mut in_one,
    } = live;
    let mut sound = Vec::new();
    let (mut words, mut words_in_one) = (Words::default(), Words::default());
    // Whether the one at the pauses was asked at this one, and whether it was at one after which they went on.
    let (mut settles, mut in_pieces) = (false, false);
    let mut ahead = Ahead::new();
    // Since when they paused as that began, until it is told.
    let mut ahead_of = None;
    // Since when they pause, and up to where they had spoken, until the whole reading of a called line has begun there.
    let (mut called, mut unread) = (false, None);
    // Who listens along in it, and the one that does; it is over at each pause, and another begins as they go on.
    let (mut listens, mut along) = (None, None::<Along>);
    let begins = |by: &Service, sound: &[i16]| {
        Along::begins(by.clone(), sound.to_vec(), whole.address.clone())
    };
    if live.is_none() {
        told(Told::Broke("no live connection as it began".into()));
    }
    let mut pause: Option<(u64, Rest)> = None;
    // They are quiet since a pause all of whose words are here: these are the line's words.
    let mut said_all = false;
    let mut since_name: Option<SinceName> = None;
    let mut following = false;
    let mut after = Vec::new();
    let write = |text: &str, words: &Words, after: &[Word]| {
        // The last result may be the first with word times, even on a live connection.
        whole.address.timed(words.each());
        whole.address.live(text, words.each(), after)
    };
    let spoke = loop {
        if called && let Some((since_us, spoke)) = unread.take() {
            let (whole, sound) = (whole.clone(), sound.clone());
            ahead.spawn(async move { whole_read(&whole, &sound).await });
            if let Some(along) = along.take() {
                ahead.spawn(along.read(spoke));
            }
            ahead_of = Some(since_us);
        }
        // What it was asked at a pause is here, or won't come.
        if let Some((since_us, rest)) = pause {
            let here = live.is_some() && rest.is == Is::Here;
            if live.is_none() || rest.is != Is::Asked || rest.by <= Instant::now() {
                let said = match words.settled() {
                    _ if !here => Read::Failed,
                    Some(text) => Read::Words(write(text, &words, &after)),
                    None => Read::Nothing,
                };
                told(Told::Paused(since_us, said));
                (pause, said_all) = (None, here);
            }
        }
        let by = pause
            .as_ref()
            .map_or_else(Instant::now, |(_, rest)| rest.by);
        tokio::select! {
            () = sleep_until(by), if pause.is_some() => {}
            next = sounds.recv() => {
                let taken = match next {
                    None => return None,
                    Some(Sound::Over { spoke }) => break spoke,
                    Some(Sound::Another { spoke, words: theirs }) => {
                        // As many samples as were said in that time.
                        sound.truncate((spoke * 16_000.0) as usize);
                        if let Some(theirs) = theirs {
                            told(Told::Whole(Read::Words(theirs)));
                            return Some((sound, Ahead::new()));
                        }
                        // What the live reading has is everybody's.
                        (live, in_one) = (None, None);
                        (words, ahead) = (Words::default(), Ahead::new());
                        break spoke;
                    }
                    Some(Sound::Following { from, service }) => {
                        following = true;
                        since_name = Some(SinceName::new(service, from));
                        true
                    }
                    Some(Sound::Beside { from, service }) => {
                        following = false;
                        since_name = Some(SinceName::new(service, from));
                        true
                    }
                    Some(Sound::Called { along: by }) => {
                        if !called {
                            along = by.as_ref().map(|by| begins(by, &sound));
                            listens = by;
                        }
                        called = true;
                        true
                    }
                    Some(Sound::Speaks) => {
                        unread = None;
                        in_pieces |= std::mem::take(&mut settles);
                        (pause, said_all) = (None, false);
                        (ahead, ahead_of) = (Ahead::new(), None);
                        // "Hey Lamp", a breath, and then what they want: most calls pause there.
                        if along.is_none() {
                            along = listens.as_ref().map(|by| begins(by, &sound));
                        }
                        true
                    }
                    Some(Sound::Pause { since_us, spoke }) => {
                        unread = Some((since_us, spoke));
                        let rest = live.as_mut().map(|live| Rest::ask(live, &words, spoke));
                        let taken = rest.is_none_or(|rest| rest.is_some());
                        settles = rest.flatten().is_some_and(|rest| rest.is == Is::Asked);
                        // Without the live reading it is told at once that nobody can say.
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
                        if let Some(along) = &along {
                            along.hears(&samples);
                        }
                        if let Some(since_name) = &mut since_name {
                            since_name.hears(&samples);
                        }
                        if in_one.as_mut().is_some_and(|live| !live.hear(&samples)) {
                            told(broke(&mut in_one, "speech to text takes no more sound".into()));
                        }
                        live.as_mut().is_none_or(|live| live.hear(&samples))
                    }
                };
                if !taken {
                    told(broke(&mut live, "speech to text takes no more sound".into()));
                }
            }
            words = after_the_name(&mut since_name, &sound) => match words {
                Some(words) if following => after=words,
                Some(words) => told(Told::SinceName(words)),
                None => {
                    since_name = None;
                    told(Told::Broke("what followed the lamp's name isn't heard".into()));
                }
            },
            Some(read) = ahead.join_next(), if ahead_of.is_some() => {
                // The other one may still have them.
                let had = read.ok().filter(|(read, _)| *read != Read::Failed || ahead.is_empty());
                if let Some(read) = had {
                    if let (Some(since_us), Read::Words(words)) = (ahead_of, &read.0) {
                        told(Told::Better(since_us, words.clone()));
                    }
                    // Here for the line, should it be over in this pause.
                    ahead = Ahead::new();
                    ahead.spawn(std::future::ready(read));
                    ahead_of = None;
                }
            }
            said = next(&mut live) => match said {
                Ok(heard) => {
                    whole.address.words(&heard);
                    let (to, asked_for) = (heard.to, heard.asked_for);
                    if words.add(heard) && let Some(text) = words.settled() {
                        told(Told::Grew(write(text,&words,&after)));
                    } else if words.settled().is_none() && !words.is_settled() {
                        told(Told::Word);
                    }
                    if let Some(((_, rest), live)) = pause.as_mut().zip(live.as_mut()) {
                        rest.heard(live, &words, to, asked_for);
                    }
                }
                Err(why) => told(broke(&mut live, why)),
            },
            said = next(&mut in_one) => match said {
                Ok(heard) => {
                    words_in_one.add(heard);
                }
                Err(why) => told(broke(&mut in_one, why)),
            }
        }
    };
    // All of the line by the one at the pauses, should the other tell nothing.
    let mut in_pieces_all = None;
    if let Some(stream) = in_one {
        let other = if in_pieces || live.is_none() {
            in_pieces_all = (words.settled())
                .filter(|_| said_all && words.is_settled())
                .map(|text| write(text, &words, &after));
            (words, said_all) = (words_in_one, false);
            live.replace(stream)
        } else {
            Some(stream)
        };
        if let Some(other) = other {
            other.close();
        }
    }
    if let Some(mut stream) = live.take() {
        // What it heard already may be all there is; else it is asked for the rest.
        let mut why = None;
        if !(said_all && words.is_settled()) {
            let mut rest = Rest::ask(&mut stream, &words, spoke);
            if rest.is_none() {
                why = Some("speech to text takes no more sound".to_owned());
            }
            stream.over();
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
                let words = words.settled().map(|text| write(text, &words, &after));
                told(Told::Read(words.map_or(Read::Nothing, Read::Words)));
                return Some((sound, ahead));
            }
            Some(why) => told(broke(&mut Some(stream), why)),
        }
    }
    if let Some(all) = in_pieces_all {
        told(Told::Read(Read::Words(all)));
        return Some((sound, ahead));
    }
    let (read, why) = whole_read(whole, &sound).await;
    if let Some(why) = why {
        told(Told::Broke(why));
    }
    // What it had before it broke off is more than nothing.
    told(match words.all().filter(|_| read == Read::Failed) {
        Some(early) => Told::Read(Read::Early(write(&early, &words, &after))),
        None => Told::Whole(read),
    });
    Some((sound, ahead))
}

/// The live reading is over before its line is, and `why`: a nearer server isn't asked for the next one.
fn broke(live: &mut Option<Stream>, why: String) -> Told {
    if let Some(stream) = live.take() {
        stream.failed(&why);
    }
    Told::Broke(why)
}

/// Reads a whole line in one request, and says why when it couldn't.
pub async fn whole_read(whole: &Whole, sound: &[i16]) -> (Read, Option<String>) {
    match whole.read(sound).await {
        Ok(Some(words)) => (Read::Words(words), None),
        Ok(None) => (Read::Nothing, None),
        Err(error) => (Read::Failed, Some(error.to_string())),
    }
}

/// The words since the lamp's name, when there are more; none when they are heard no longer. Uncalled, never.
async fn after_the_name(since_name: &mut Option<SinceName>, sound: &[i16]) -> Option<Vec<Word>> {
    match since_name {
        None => std::future::pending().await,
        Some(since_name) => since_name.said(sound).await,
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

    impl From<Option<Stream>> for Live {
        fn from(at_pauses: Option<Stream>) -> Self {
            Self {
                at_pauses,
                in_one: None,
            }
        }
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
        let address = live_at(answers, then).await;
        Stream::open(&service(address)).await.unwrap()
    }

    async fn live_at(answers: &'static [&'static str], then: Then) -> String {
        live_results(answers, then, false).await
    }

    async fn live_results(answers: &'static [&'static str], then: Then, timed: bool) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("ws://{}/listen", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
            let (mut samples, mut from, mut answers) = (0, 0.0, answers.iter());
            while let Some(Ok(message)) = socket.next().await {
                match message {
                    Message::Binary(sound) => samples += (sound.len() / 2).min(KEEPS),
                    // Told that this is all, it reads to its end and closes: what it has left to say.
                    Message::Text(text) if text.contains("CloseStream") && then == Then::Hangs => {}
                    Message::Text(text)
                        if ["Finalize", "CloseStream"]
                            .iter()
                            .any(|one| text.contains(one)) =>
                    {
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
                        let mut best = serde_json::json!({"transcript":words});
                        if timed {
                            let count = words.split_whitespace().count() as f64;
                            let each = words
                                .split_whitespace()
                                .enumerate()
                                .map(|(i, word)| {
                                    let when = |i: usize| from + (to - from) * i as f64 / count;
                                    serde_json::json!({"word":word,"start":when(i),"end":when(i+1)})
                                })
                                .collect();
                            best["words"] = serde_json::Value::Array(each);
                        }
                        let result = serde_json::json!({
                            "type": "Results", "is_final": true, "from_finalize": true,
                            "start": from, "duration": to - from,
                            "channel": {"alternatives": [best]},
                        });
                        from = to;
                        let result = Message::text(result.to_string());
                        socket.send(result).await.unwrap();
                    }
                    _ => {}
                }
            }
        });
        address
    }

    /// The service for whole lines: it answers each request with `status` and `words`.
    async fn whole(status: &'static str, words: &'static str) -> Whole {
        answer(status, serde_json::json!({"transcript": words})).await
    }

    async fn answer(status: &'static str, best: serde_json::Value) -> Whole {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/whole", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let (mut got, mut piece) = (0, [0; 65_536]);
                // A second of sound and more.
                while got < 32_000 {
                    got += socket.read(&mut piece).await.unwrap();
                }
                let body = serde_json::json!({"results": {"channels": [{"alternatives": [best]}]}})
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

    #[tokio::test]
    async fn a_sure_name_is_written_in_the_whole_reading_too() {
        let best = serde_json::json!({"transcript":"Hi Mom, ask Mom.", "words":[
            {"word":"hi","punctuated_word":"Hi","start":0.0,"end":0.23},
            {"word":"mom","punctuated_word":"Mom,","start":0.23,"end":0.5},
            {"word":"ask","start":0.5,"end":0.79},
            {"word":"mom","punctuated_word":"Mom.","start":0.79,"end":0.97}
        ]});
        let whole = answer("200 OK", best).await;
        let reader = whole.clone();
        let sound = vec![0; 16_000];
        assert_eq!(
            reader.read(&sound).await.unwrap().as_deref(),
            Some("Hi Mom, ask Mom.")
        );
        assert!(whole.address.heard(500_000));
        assert_eq!(
            reader.read(&sound).await.unwrap().as_deref(),
            Some("Hi Lamp, ask Mom.")
        );
    }

    fn paused(said: &str) -> Told {
        Told::Paused(7, Read::Words(said.into()))
    }

    /// A line of two seconds of speech with a pause after the first, each heard with 200 ms of quiet after it.
    async fn line(live: impl Into<Live>, whole: &Whole) -> Vec<Told> {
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
        let reads = read(live.into(), whole, sounds, |one| tells.send(one).unwrap());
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
    async fn the_same_name_at_first_words_pause_and_end() {
        let whole = whole("500 Not asked", "").await;
        let url = live_results(&["Hey Lynn, call", "Lynn at home."], Then::Stays, true).await;
        let live = Stream::open(&service(url)).await.unwrap();
        assert!(whole.address.heard(760_000));
        assert_eq!(
            line(Some(live), &whole).await,
            [
                Told::Grew("Hey Lamp, call".into()),
                paused("Hey Lamp, call"),
                words("Hey Lamp, call Lynn at home.")
            ]
        );
    }

    #[tokio::test]
    async fn a_line_grows_at_its_pause_and_is_read_live_to_its_end() {
        let whole = whole("500 Not asked", "").await;
        let live = live(&["Hey Lamp,", "what time is it?"], Then::Stays).await;
        assert_eq!(
            line(Some(live), &whole).await,
            [
                Told::Grew("Hey Lamp,".into()),
                paused("Hey Lamp,"),
                words("Hey Lamp, what time is it?")
            ]
        );
    }

    /// The words at the pause are there at once, from the reader asked there. The line's are those of the one that heard it in
    /// one piece; if that one is gone, or they never paused inside the line, it is as with one reader.
    #[tokio::test]
    async fn a_line_settled_at_a_pause_has_the_words_of_the_reader_asked_once() {
        let whole = whole("500 Not asked", "").await;
        let all = "Hey Lamp, what time is it?";
        for (once, then, last) in [
            (&["Hey Lamp, what time is it?"][..], Then::Stays, all),
            (&["Hey Lamp,…", "what time is it?"], Then::Stays, all),
        ] {
            let live = Live {
                at_pauses: Some(live(&["Hey, mom.", "What time is it?"], Then::Stays).await),
                in_one: Some(live(once, then).await),
            };
            assert_eq!(
                line(live, &whole).await,
                [
                    Told::Grew("Hey, mom.".into()),
                    paused("Hey, mom."),
                    words(last)
                ]
            );
        }
    }

    #[tokio::test]
    async fn a_line_with_no_pause_inside_keeps_the_words_of_its_pause() {
        let whole = whole("500 Not asked", "").await;
        let live = Live {
            at_pauses: Some(live(&["Hey Lamp.", "not asked for"], Then::Stays).await),
            in_one: Some(live(&["not asked"], Then::Stays).await),
        };
        let (says, sounds) = mpsc::unbounded_channel();
        let (tells, mut told) = mpsc::unbounded_channel();
        says.send(Sound::Heard(vec![9; 16_000])).unwrap();
        says.send(Sound::Heard(vec![0; 3_200])).unwrap();
        says.send(Sound::Pause {
            since_us: 7,
            spoke: 1.0,
        })
        .unwrap();
        let reads = read(live, &whole, sounds, |one| tells.send(one).unwrap());
        let ends = async {
            while !matches!(told.recv().await, Some(Told::Paused(7, Read::Words(_)))) {}
            says.send(Sound::Over { spoke: 1.0 }).unwrap();
            told.recv().await
        };
        let (last, _) = tokio::join!(ends, reads);
        assert_eq!(last, Some(words("Hey Lamp.")));
    }

    /// The one that heard it in one piece tells nothing at the end: the words of the last pause are all there were, and the
    /// line isn't read once more.
    #[tokio::test]
    async fn the_words_of_the_last_pause_stand_when_the_other_reader_hangs() {
        let whole = whole("500 Not asked", "").await;
        let live = Live {
            at_pauses: Some(live(&["Hey Lamp,", "play jazz."], Then::Stays).await),
            in_one: Some(live(&[], Then::Hangs).await),
        };
        let (says, sounds) = mpsc::unbounded_channel();
        let (tells, mut told) = mpsc::unbounded_channel();
        let reads = read(live, &whole, sounds, |one| tells.send(one).unwrap());
        let speaks = async {
            for (since_us, spoke) in [(7, 1.0), (8, 2.2)] {
                says.send(Sound::Speaks).unwrap();
                says.send(Sound::Heard(vec![9; 16_000])).unwrap();
                says.send(Sound::Heard(vec![0; 3_200])).unwrap();
                says.send(Sound::Pause { since_us, spoke }).unwrap();
                while !matches!(told.recv().await, Some(Told::Paused(..))) {}
            }
            says.send(Sound::Over { spoke: 2.2 }).unwrap();
            let broke = told.recv().await;
            assert!(matches!(broke, Some(Told::Broke(_))), "{broke:?}");
            told.recv().await
        };
        let (last, _) = tokio::join!(speaks, reads);
        assert_eq!(last, Some(words("Hey Lamp, play jazz.")));
    }

    /// The one asked at the pauses broke off: the other has had all of the sound, and nobody reads the line whole.
    #[tokio::test]
    async fn the_other_reader_has_the_line_when_one_breaks_off() {
        let whole = whole("500 Not asked", "").await;
        let live = Live {
            at_pauses: None,
            in_one: Some(live(&["Hey Lamp, what time is it?"], Then::Stays).await),
        };
        let told = line(live, &whole).await;
        assert_eq!(told.last(), Some(&words("Hey Lamp, what time is it?")));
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
        let reads = read(Some(live).into(), &whole, sounds, |one| {
            tells.send(one).unwrap()
        });
        let ends = async {
            while !matches!(told.recv().await, Some(Told::Paused(7, Read::Words(_)))) {}
            says.send(Sound::Heard(vec![0; 6_400])).unwrap();
            says.send(Sound::Over { spoke: 1.0 }).unwrap();
            told.recv().await
        };
        let (last, _) = tokio::join!(ends, reads);
        assert_eq!(last, Some(words("Hey Lamp.")));
    }

    /// A called line is read whole from its pause on, or from the moment in it when it is called: told there, and it goes with
    /// the line when that is over in the pause. When they go on, what was read of half a line is let go.
    #[tokio::test]
    async fn a_called_lines_better_words_are_told_at_its_pause() {
        for (goes_on, before) in [(false, true), (true, true), (false, false)] {
            let whole = whole("200 OK", "Hey Lamp, what's this?").await;
            let live = live(&["Hey Lamp what is", "not asked for"], Then::Stays).await;
            let (says, sounds) = mpsc::unbounded_channel();
            let (tells, mut told) = mpsc::unbounded_channel();
            says.send(Sound::Heard(vec![9; 16_000])).unwrap();
            says.send(Sound::Heard(vec![0; 3_200])).unwrap();
            let pause = Sound::Pause {
                since_us: 7,
                spoke: 1.0,
            };
            let mut comes = [Sound::Called { along: None }, pause];
            if !before {
                comes.reverse();
            }
            // Called twice, it is read once.
            for sound in comes.into_iter().chain([Sound::Called { along: None }]) {
                says.send(sound).unwrap();
            }
            // Nobody listens any more once the better words are here.
            let reads = read(Some(live).into(), &whole, sounds, |one| {
                drop(tells.send(one))
            });
            let speaks = async move {
                let better = loop {
                    if let Some(Told::Better(since_us, words)) = told.recv().await {
                        break (since_us, words);
                    }
                };
                if goes_on {
                    says.send(Sound::Speaks).unwrap();
                }
                says.send(Sound::Over { spoke: 1.0 }).unwrap();
                // What it tells until its end has somebody to hear it.
                (better, told)
            };
            let ((better, _told), read) = tokio::join!(speaks, reads);
            assert_eq!(better, (7, "Hey Lamp, what's this?".to_owned()));
            let (_, mut ahead) = read.expect("the line's sound");
            let ahead = ahead.join_next().await.map(|read| read.unwrap().0);
            let words = Read::Words("Hey Lamp, what's this?".into());
            assert_eq!(ahead, (!goes_on).then_some(words));
        }
    }

    /// The better reader listens along from the call on, beside the whole reading at the pause. The first that has the words is
    /// the second reading, at the pause and as the line is over in it; where one can't, the other has it.
    #[tokio::test]
    async fn the_better_words_are_those_of_whoever_has_them_first() {
        let hangs = "hangs";
        for (upload, along, better) in [
            (
                hangs,
                (&["Lamp, what is this?"][..], Then::Stays),
                "Lamp, what is this?",
            ),
            ("200 OK", (&[][..], Then::Hangs), "Whole."),
            ("200 OK", (&[][..], Then::Closes), "Whole."),
            (
                "500 Not now",
                (&["Lamp, what is this?"][..], Then::Stays),
                "Lamp, what is this?",
            ),
            // It has only heard some of it, however often it is asked: these aren't the words.
            ("200 OK", (&["Lamp,…"][..], Then::Closes), "Whole."),
        ] {
            for ends_first in [false, true] {
                let whole = if upload == hangs {
                    // It takes the connection and never answers.
                    let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
                    let at = format!("http://{}/listen", silent.local_addr().unwrap());
                    tokio::spawn(async move {
                        let _held = silent.accept().await;
                        std::future::pending::<()>().await;
                    });
                    Whole::new(&service(at)).unwrap()
                } else {
                    whole(upload, "Whole.").await
                };
                let along = Some(service(live_at(along.0, along.1).await));
                let live = live(&["Lamp what is", "not asked for"], Then::Stays).await;
                let (says, sounds) = mpsc::unbounded_channel();
                let (tells, mut told) = mpsc::unbounded_channel();
                says.send(Sound::Heard(vec![9; 8_000])).unwrap();
                says.send(Sound::Called { along }).unwrap();
                says.send(Sound::Heard(vec![9; 8_000])).unwrap();
                says.send(Sound::Heard(vec![0; 3_200])).unwrap();
                let pause = Sound::Pause {
                    since_us: 7,
                    spoke: 1.0,
                };
                says.send(pause).unwrap();
                let reads = read(Some(live).into(), &whole, sounds, |one| {
                    drop(tells.send(one))
                });
                let speaks = async move {
                    if !ends_first {
                        let told = loop {
                            if let Some(Told::Better(since_us, words)) = told.recv().await {
                                break (since_us, words);
                            }
                        };
                        assert_eq!(told, (7, better.to_owned()));
                    }
                    says.send(Sound::Over { spoke: 1.0 }).unwrap();
                    told
                };
                let both = async { tokio::join!(speaks, reads) };
                let (_told, read) = tokio::time::timeout(LAST_WORDS * 4, both)
                    .await
                    .expect("in time");
                let (_, mut ahead) = read.expect("the line's sound");
                let mut first = None;
                while let Some(Ok((read, _))) = ahead.join_next().await {
                    if read != Read::Failed {
                        first = Some(read);
                        break;
                    }
                }
                assert_eq!(
                    first,
                    Some(Read::Words(better.into())),
                    "{upload} {ends_first}"
                );
            }
        }
    }

    /// "Hey Lamp", a breath, "what is this?": whoever listened along is over with the breath, and another has the rest.
    #[tokio::test]
    async fn after_a_breath_behind_the_name_another_listens_along() {
        // The upload takes the sound and never answers.
        let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = format!("http://{}/listen", silent.local_addr().unwrap());
        let whole = Whole::new(&service(at)).unwrap();
        // Each connection tells how much sound it had, in tenths of a second.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = format!("ws://{}/listen", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
                let mut samples = 0_u32;
                while let Some(Ok(message)) = socket.next().await {
                    match message {
                        Message::Binary(sound) => {
                            samples += u32::try_from(sound.len()).unwrap() / 2
                        }
                        Message::Text(text) if text.contains("CloseStream") => break,
                        _ => {}
                    }
                }
                let result = serde_json::json!({"type": "Results", "is_final": true, "start": 0.0,
                    "duration": f64::from(samples) / 16_000.0,
                    "channel": {"alternatives": [{"transcript": format!("{} tenths", samples / 1_600)}]}});
                let _ = socket.send(Message::text(result.to_string())).await;
            }
        });
        let live = live(&["Lamp", "what"], Then::Stays).await;
        let (says, sounds) = mpsc::unbounded_channel();
        let (tells, mut told) = mpsc::unbounded_channel();
        let reads = read(Some(live).into(), &whole, sounds, |one| {
            drop(tells.send(one))
        });
        let speaks = async move {
            let mut better = Vec::new();
            says.send(Sound::Heard(vec![9; 8_000])).unwrap();
            says.send(Sound::Called {
                along: Some(service(at)),
            })
            .unwrap();
            for (since_us, spoke) in [(7, 1.0), (8, 2.2)] {
                says.send(Sound::Heard(vec![
                    9;
                    if since_us == 7 { 8_000 } else { 16_000 }
                ]))
                .unwrap();
                says.send(Sound::Heard(vec![0; 3_200])).unwrap();
                says.send(Sound::Pause { since_us, spoke }).unwrap();
                loop {
                    if let Some(Told::Better(of, words)) = told.recv().await {
                        better.push((of, words));
                        break;
                    }
                }
                if since_us == 7 {
                    says.send(Sound::Speaks).unwrap();
                }
            }
            says.send(Sound::Over { spoke: 2.2 }).unwrap();
            (better, told)
        };
        let both = async { tokio::join!(speaks, reads) };
        let ((better, _told), _) = tokio::time::timeout(LAST_WORDS * 4, both)
            .await
            .expect("in time");
        assert_eq!(
            better,
            [(7, "12 tenths".into()), (8, "24 tenths".to_owned())]
        );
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
            let paused = at_the_pause.map_or(Told::Paused(7, Read::Failed), paused);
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
            [Told::Paused(7, Read::Nothing), Told::Read(Read::Nothing)]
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
            matches!(&told[..], [Told::Broke(_), Told::Paused(7, Read::Failed), Told::Whole(Read::Words(last))] if last == all)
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
        read(Some(live).into(), &whole, sounds, |told| panic!("{told:?}")).await;
    }

    /// A nearer server that breaks off, or never tells a line's last words, isn't given the next line.
    #[tokio::test]
    async fn a_nearer_server_that_breaks_in_a_line_is_left() {
        let whole = whole("200 OK", "Hey Lamp.").await;
        for (then, answers, left) in [
            (Then::Closes, &["Hey Lamp,"][..], true),
            (Then::Hangs, &["Hey Lamp,"], true),
            (Then::Stays, &["Hey Lamp,", "hello."], false),
        ] {
            let there = live_at(answers, then).await;
            let service = service("ws://127.0.0.1:1/listen".into());
            let base = there.strip_suffix("/listen").unwrap();
            let now = pai_msgs::RelayNear {
                read_us: 1,
                listening: Some(base.replacen("ws", "http", 1)),
                ..Default::default()
            };
            let listening = pai_ipc::near::Service::Listening;
            service.near.told(listening, &now);
            let live = Stream::open(&service).await.unwrap();
            let told = line(Some(live), &whole).await;
            assert!(matches!(told.last(), Some(Told::Read(_) | Told::Whole(_))));
            assert_eq!(service.nearer().is_none(), left);
        }
    }
}
