//! One line's way from sound to words: live while it is said, and whole in one request when the live reading broke or
//! doesn't answer. Every line that is over gets exactly one [`Told::Read`], so nobody waits for a time.
mod second;

pub use second::Second;

use crate::{
    line::Read,
    since_name::{Followed, SinceName},
    stream::{Said, Service, Stream},
    turn::{BLOCK, LEAD},
    whole::{OfTwo, Whole},
    words::{COVERED, Word, Words},
};
use as_said::{AsSaid, Went};
use std::time::Duration;
use tokio::{
    sync::mpsc,
    task::JoinSet,
    time::{Instant, sleep_until, timeout_at},
};

mod as_said;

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
    /// they pause already: if nobody speaks after the pause, this is all of it.
    Called,
    /// A sure opening name, before words the live reader gives no time for.
    Following {
        from: usize,
        service: Service,
    },
    /// They went on.
    Speaks,
    /// The lamp was called while somebody else talks: each word of the line is told with its time. `call`: where in its sound that call
    /// began, when it was just now.
    Beside {
        call: Option<usize>,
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
    SinceName(Followed),
    /// What followed the lamp's name isn't heard any more.
    NotFollowed,
    /// How the reading of all that was said by the pause since then went: no words in it, and none told in time, are two
    /// things.
    Paused(u64, Read, Option<OfTwo>),
    /// They pause since then, after they had gone on from an earlier pause, and whoever hears the line in one piece has listened
    /// up to their last speech and never had a word. The line's words are that one's ([`Live::in_one`]), so there are none.
    NoWord(u64),
    /// What whoever hears the line in one piece has of it by the pause since then, where that is something else than the pieces
    /// have, and they still pause. These will be its words, so whoever judges whether they have finished is told them: by the
    /// pieces a whole request stood for 10 s as unfinished (the lamp, 28 Dec). Asked for nothing, it settles them in the quiet.
    InOne(u64, String, Option<OfTwo>),
    /// What a called line's second reading, begun at the pause since then, has of it, while they still pause. It goes with
    /// the line too, once that is over ([`Ahead`]).
    Better(u64, String, Option<OfTwo>),
    /// The line is over and this is how its reading went. The last.
    Read(Read, Option<OfTwo>),
    /// As [`Told::Read`], of a line that was read whole in one request.
    Whole(Read, Option<OfTwo>),
    /// For the journal: why it wasn't read live to its end.
    Broke(String),
}

/// A second reading begun at a pause; empty when there is none. Let go of, it ends.
pub type Ahead = JoinSet<ReadWhole>;

/// How a whole reading went: what it has, in which of two languages, and why it couldn't.
pub type ReadWhole = (Read, Option<OfTwo>, Option<String>);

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
    /// Hears the same in the second language of a home.
    pub second: Option<Second>,
    /// Where a called line is read a second time as it is said ([`as_said`]); none where it is read whole at its pauses.
    pub better: Option<Service>,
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
        mut second,
        mut better,
    } = live;
    let mut sound = Vec::new();
    let (mut words, mut words_in_one) = (Words::default(), Words::default());
    // Whether the one at the pauses was asked at this one, and whether it was at one after which they went on.
    let (mut settles, mut in_pieces) = (false, false);
    let mut ahead = Ahead::new();
    // Since when they paused as that began, until it is told.
    let mut ahead_of = None;
    // Since when they pause and where they spoke last, until the better reading of a called line has begun there.
    let (mut called, mut unread) = (false, None);
    let mut as_said: Option<AsSaid> = None;
    let as_better = |text: &str, words: &Words| {
        whole.address.timed(words.each());
        whole.address.write(text, words.each())
    };
    if live.is_none() {
        told(Told::Broke("no live connection as it began".into()));
    }
    let mut pause: Option<(u64, Rest)> = None;
    // The pause they are in, and where their last speech ended, until it is told that there is no word in the line.
    let mut pauses: Option<(u64, f64)> = None;
    // They are quiet since a pause all of whose words are here: these are the line's words.
    let mut said_all = false;
    // The words of the pause they are in, from the one at the pauses and from the one in one piece, with where they spoke last. What is
    // settled never changes, so what a reader has behind them is only more: with nobody speaking since, it made that of a noise. It had six
    // lines right at the pause and not in the end, and none the other way round (twelve lists, #13080, 29 Dec). Only for a reader that
    // doesn't say when each word was said.
    let mut by_then: [Option<(f64, Words)>; 2] = [None, None];
    let all_of = |words: &Words, spoke: f64| {
        let known = words.covers(spoke) && words.settled().is_some() && words.each().is_empty();
        known.then(|| (spoke, words.clone()))
    };
    let mut since_name: Option<SinceName> = None;
    let mut following = false;
    let mut after = Vec::new();
    let write = |text: &str, words: &Words, after: &[Word]| {
        // The last result may be the first with word times, even on a live connection.
        whole.address.timed(words.each());
        whole.address.live(text, words.each(), after)
    };
    // In whose reading the line is, where a second one hears it too.
    let (language, _) = whole.languages();
    let surer = |second: Option<&Second>, first: Read, words: &Words, after: &[Word]| match second {
        Some(second) => second.surer(first, words.sure(), language, |text, words| {
            write(text, words, after)
        }),
        None => (first, None),
    };
    // Whether the words told at this pause are the second language's.
    let mut in_second = false;
    let spoke = loop {
        if called && let Some(service) = better.take() {
            as_said = Some(AsSaid::new(service, whole.languages().1));
        }
        if called && let Some((since_us, spoke)) = unread.take() {
            // Both at once, and whoever has the words first: begun once they had called, the live one is behind for a while, and a
            // short line it has no sooner than one request (hear-m2 on #13038, 28 Dec).
            if let Some(as_said) = &mut as_said {
                as_said.pauses(since_us, spoke);
            }
            let (whole, sound) = (whole.clone(), sound.clone());
            ahead.spawn(async move { whole_read(&whole, &sound).await });
            ahead_of = Some(since_us);
        }
        if let Some((_, spoke)) = pauses
            && by_then[1].is_none()
        {
            by_then[1] = all_of(&words_in_one, spoke);
        }
        if in_pieces
            && in_one.is_some()
            && let Some((since_us, _)) = pauses.take_if(|(_, spoke)| {
                words_in_one.none_in(*spoke)
                    && second.as_ref().is_none_or(|second| second.none_in(*spoke))
            })
        {
            told(Told::NoWord(since_us));
        }
        // What it was asked at a pause is here, or won't come.
        if let Some((since_us, rest)) = pause {
            let here = live.is_some() && rest.is == Is::Here;
            let first = live.is_none() || rest.is != Is::Asked || rest.by <= Instant::now();
            if first
                && second
                    .as_ref()
                    .is_none_or(|second| second.waits().is_none())
            {
                let said = match words.settled() {
                    _ if !here => Read::Failed,
                    Some(text) => Read::Words(write(text, &words, &after)),
                    None => Read::Nothing,
                };
                let (said, of_two) = surer(second.as_ref(), said, &words, &after);
                in_second = of_two.as_ref().is_some_and(|of| of.language != language);
                told(Told::Paused(since_us, said, of_two));
                by_then[0] = all_of(&words, rest.spoke).filter(|_| here);
                (pause, said_all) = (None, here);
            }
        }
        if in_pieces
            && pause.is_none()
            && in_one.is_some()
            && let Some((since_us, _)) = pauses.take_if(|(_, spoke)| words_in_one.covers(*spoke))
            // The same as at the end, also where the one at the pauses answers late and there is more by now.
            && let one = by_then[1].as_ref().map_or(&words_in_one, |(_, then)| then)
            && let Some(text) = one.settled()
            && words.settled() != Some(text)
        {
            let first = Read::Words(write(text, one, &after));
            let (said, of_two) = surer(second.as_ref(), first, one, &after);
            // Those of the second language stand there already.
            if !(in_second && of_two.as_ref().is_some_and(|of| of.language != language))
                && let Read::Words(said) = said
            {
                told(Told::InOne(since_us, said, of_two));
            }
        }
        let by = pause
            .as_ref()
            .map_or_else(Instant::now, |(_, rest)| rest.by);
        let by = second
            .as_ref()
            .and_then(Second::waits)
            .map_or(by, |second| by.max(second));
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
                            told(Told::Whole(Read::Words(theirs), None));
                            return Some((sound, Ahead::new()));
                        }
                        // What the live reading has is everybody's.
                        (live, in_one, second) = (None, None, None);
                        (words, ahead) = (Words::default(), Ahead::new());
                        (as_said, by_then) = (None, [None, None]);
                        break spoke;
                    }
                    Some(Sound::Following { from, service }) => {
                        following = true;
                        since_name = Some(SinceName::new(service, from));
                        true
                    }
                    Some(Sound::Beside { call, service }) => {
                        following = false;
                        since_name = Some(SinceName::beside(service, whole.clone(), sound.clone(), call));
                        true
                    }
                    Some(Sound::Called) => {
                        called = true;
                        true
                    }
                    Some(Sound::Speaks) => {
                        unread = None;
                        if let Some(as_said) = &mut as_said {
                            as_said.speaks();
                        }
                        in_pieces |= std::mem::take(&mut settles);
                        (pause, said_all) = (None, false);
                        (pauses, in_second) = (None, false);
                        // What came behind the pause is theirs after all.
                        if let Some((_, then)) = by_then[0].take()
                            && then.settled() != words.settled()
                            && let Some(text) = words.settled()
                        {
                            told(Told::Grew(write(text, &words, &after)));
                        }
                        by_then[1] = None;
                        if let Some(second) = &mut second {
                            second.speaks();
                        }
                        (ahead, ahead_of) = (Ahead::new(), None);
                        true
                    }
                    Some(Sound::Pause { since_us, spoke }) => {
                        unread = Some((since_us, spoke));
                        pauses = Some((since_us, spoke));
                        if let Some(second) = &mut second {
                            second.pauses(spoke);
                        }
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
                        if let Some(second) = &mut second {
                            second.hears(&samples);
                        }
                        if let Some(since_name) = &mut since_name {
                            since_name.hears(&samples);
                        }
                        if let Some(as_said) = &mut as_said {
                            as_said.hears(&samples);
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
            () = goes_on(&mut second, &sound) => {}
            words = after_the_name(&mut since_name, &sound) => match words {
                Some(followed) if following => after = followed.words,
                Some(followed) => told(Told::SinceName(followed)),
                None => {
                    since_name = None;
                    told(Told::NotFollowed);
                }
            },
            Some(read) = ahead.join_next(), if ahead_of.is_some() => {
                if let Ok(read) = read {
                    if let (Some(since_us), Read::Words(words)) = (ahead_of, &read.0) {
                        told(Told::Better(since_us, words.clone(), read.1.clone()));
                        // It was first at this pause.
                        if let Some(as_said) = &mut as_said {
                            as_said.speaks();
                        }
                    }
                    // Here for the line, should it be over in this pause.
                    ahead.spawn(std::future::ready(read));
                }
                ahead_of = None;
            }
            went = second_words(&mut as_said, &sound, &as_better) => match went {
                Went::Read(since_us, Read::Words(words), of_two) => {
                    told(Told::Better(since_us, words.clone(), of_two.clone()));
                    // Here for the line, should it be over in this pause.
                    (ahead, ahead_of) = (Ahead::new(), None);
                    ahead.spawn(std::future::ready((Read::Words(words), of_two, None)));
                }
                // That there is no word in it the whole reading says.
                Went::Read(..) => {}
                Went::Lost => as_said = None,
            },
            said = next(&mut live) => match said {
                Ok(heard) => {
                    whole.address.words(&heard);
                    let (to, asked_for) = (heard.to, heard.asked_for);
                    if words.add(heard) && let Some(text) = words.settled() {
                        // Behind all they had said it is told once they go on.
                        if by_then[0].is_none() {
                            told(Told::Grew(write(text,&words,&after)));
                        }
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
    if let Some(second) = &mut second {
        second.over(spoke);
    }
    if let Some(mut as_said) = as_said {
        if as_said.is_asked() {
            // Neither has the words of the last pause yet: whoever has them first.
            let (whole, sound) = (whole.clone(), sound.clone());
            let mut whole_reads = std::mem::take(&mut ahead);
            ahead.spawn(async move {
                let better = |text: &str, words: &Words| {
                    whole.address.timed(words.each());
                    whole.address.write(text, words.each())
                };
                let nothing = (Read::Failed, None, None);
                tokio::select! {
                    went = as_said.said(&sound, &better) => match went {
                        Went::Read(_, Read::Words(words), of_two) => {
                            as_said.over();
                            (Read::Words(words), of_two, None)
                        }
                        // It says no more of it.
                        Went::Read(..) | Went::Lost => {
                            whole_reads.join_next().await.and_then(Result::ok).unwrap_or(nothing)
                        }
                    },
                read = whole_reads.join_next() => {
                    let read = read.and_then(Result::ok).unwrap_or(nothing);
                    if matches!(read.0, Read::Words(_)) {
                        return read;
                    }
                    // It has none, or failed: the live one may still have some, within the time it was given at the pause.
                    match timeout_at(as_said.by(), as_said.said(&sound, &better)).await {
                        Ok(Went::Read(_, words @ Read::Words(_), of_two)) => (words, of_two, None),
                        _ => read,
                    }
                }
                }
            });
        } else {
            as_said.over();
        }
    }
    let [at_pauses, once] = by_then.map(|then| then.filter(|(at, _)| spoke <= at + COVERED));
    if let Some((_, then)) = at_pauses {
        (words, said_all) = (then, true);
    }
    // All of the line by the one at the pauses, should the other tell nothing.
    let mut in_pieces_all = None;
    if let Some(stream) = in_one {
        let other = if in_pieces || live.is_none() {
            in_pieces_all = (words.settled())
                .filter(|_| said_all && words.is_settled())
                .map(|text| (write(text, &words, &after), words.clone()));
            (words, said_all) = match once {
                Some((_, then)) => (then, true),
                None => (words_in_one, false),
            };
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
                if let Some(second) = &mut second {
                    second.answers(&sound).await;
                }
                let read = words.settled().map(|text| write(text, &words, &after));
                let read = read.map_or(Read::Nothing, Read::Words);
                let (read, of_two) = surer(second.as_ref(), read, &words, &after);
                told(Told::Read(read, of_two));
                return Some((sound, ahead));
            }
            Some(why) => told(broke(&mut Some(stream), why)),
        }
    }
    if let Some((all, words)) = in_pieces_all {
        if let Some(second) = &mut second {
            second.answers(&sound).await;
        }
        let (read, of_two) = surer(second.as_ref(), Read::Words(all), &words, &after);
        told(Told::Read(read, of_two));
        return Some((sound, ahead));
    }
    let (read, of_two, why) = whole_read(whole, &sound).await;
    if let Some(why) = why {
        told(Told::Broke(why));
    }
    // What it had before it broke off is more than nothing.
    told(match words.all().filter(|_| read == Read::Failed) {
        Some(early) => Told::Read(Read::Early(write(&early, &words, &after)), None),
        None => Told::Whole(read, of_two),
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
pub async fn whole_read(whole: &Whole, sound: &[i16]) -> ReadWhole {
    match whole.read(sound).await {
        Ok(Some((words, of_two))) => (Read::Words(words), of_two, None),
        Ok(None) => (Read::Nothing, None, None),
        Err(error) => (Read::Failed, None, Some(error.to_string())),
    }
}

/// The words of a short piece of `sound` by a live reader that is given all of it at once. `Failed` when it hasn't said in
/// the time that last words are waited for.
///
/// Such a piece ends in the middle of speech, and a reader makes the last word of what is cut off there: "Hey" was "Wait." in 9 of 120
/// (hear-m2 on #13080, 29 Dec). So it has the quiet behind it that a line has before it.
pub async fn read_at_once(service: &Service, sound: &[i16]) -> Read {
    let by = Instant::now() + LAST_WORDS;
    let Ok(Ok(mut live)) = timeout_at(by, Stream::open(service)).await else {
        return Read::Failed;
    };
    let sound = [sound, &[0; LEAD * BLOCK]].concat();
    if !live.start_with(&sound) {
        return Read::Failed;
    }
    let mut words = Words::default();
    let Some(mut rest) = Rest::ask(&mut live, &words, sound.len() as f64 / 16_000.0) else {
        return Read::Failed;
    };
    while rest.is == Is::Asked {
        let Ok(Some(Said::Heard(heard))) = timeout_at(by, live.said()).await else {
            return Read::Failed;
        };
        let (to, asked_for) = (heard.to, heard.asked_for);
        words.add(heard);
        rest.heard(&mut live, &words, to, asked_for);
    }
    // Half of what was said can be another word than all of it.
    if rest.is == Is::Missed {
        return Read::Failed;
    }
    live.close();
    words
        .settled()
        .map_or(Read::Nothing, |words| Read::Words(words.to_owned()))
}

/// The next pause that the second reading has the words of. Without one, never.
async fn second_words(
    as_said: &mut Option<AsSaid>,
    sound: &[i16],
    write: &impl Fn(&str, &Words) -> String,
) -> Went {
    match as_said {
        None => std::future::pending().await,
        Some(as_said) => as_said.said(sound, write).await,
    }
}

/// The words since the lamp's name, when there are more; none when they are heard no longer. Uncalled, never.
async fn after_the_name(since_name: &mut Option<SinceName>, sound: &[i16]) -> Option<Followed> {
    match since_name {
        None => std::future::pending().await,
        Some(since_name) => since_name.said(sound).await,
    }
}

/// What comes next from the reader of the second language. With none, never.
async fn goes_on(second: &mut Option<Second>, sound: &[i16]) {
    match second {
        None => std::future::pending().await,
        Some(second) => second.goes_on(sound).await,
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
                second: None,
                better: None,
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
        /// As it does, and each answer takes 0.3 s.
        Slow,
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
                    Message::Text(text) if text.contains("Finalize") => {
                        let Some(words) = answers.next() else {
                            match then {
                                Then::Closes => return,
                                Then::Stays | Then::Slow | Then::Hangs => continue,
                            }
                        };
                        if then == Then::Slow {
                            tokio::time::sleep(Duration::from_millis(300)).await;
                        }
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
        answer_after(status, best, 0).await
    }

    /// The same, `ms` after it has had all of the sound.
    async fn answer_after(status: &'static str, best: serde_json::Value, ms: u64) -> Whole {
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
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    let _ = socket.write_all(answer.as_bytes()).await;
                });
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
            reader
                .read(&sound)
                .await
                .unwrap()
                .map(|(words, _)| words)
                .as_deref(),
            Some("Hi Mom, ask Mom.")
        );
        assert!(whole.address.heard(500_000));
        assert_eq!(
            reader
                .read(&sound)
                .await
                .unwrap()
                .map(|(words, _)| words)
                .as_deref(),
            Some("Hi Lamp, ask Mom.")
        );
    }

    fn paused(said: &str) -> Told {
        Told::Paused(7, Read::Words(said.into()), None)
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
        Told::Read(Read::Words(words.into()), None)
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

    /// Asked at the pause it has all they said, or by itself once it has had so many samples. Then, of what comes behind, 0.4 s later, it
    /// makes a word more.
    async fn hears_more(timed: bool, by_itself: Option<usize>) -> Stream {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("ws://{}/listen", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
            let (mut samples, mut from, mut asked) = (0, 0.0, 0);
            while let Some(Ok(message)) = socket.next().await {
                let words = match message {
                    Message::Binary(sound) => {
                        samples += (sound.len() / 2).min(KEEPS);
                        match asked {
                            0 if by_itself.is_some_and(|had| samples >= had) => {
                                "I saw him yesterday."
                            }
                            1 if samples >= by_itself.unwrap_or(19_200) + 6_400 => "Yeah.",
                            _ => continue,
                        }
                    }
                    Message::Text(text) if text.contains("Finalize") && asked == 0 => {
                        "I saw him yesterday."
                    }
                    _ => continue,
                };
                asked += 1;
                let to = samples as f64 / 16_000.0;
                let mut best = serde_json::json!({"transcript": words});
                if timed {
                    best["words"] = serde_json::json!([{"word": words, "start": from, "end": to}]);
                }
                let result = serde_json::json!({"type": "Results", "is_final": true, "from_finalize": asked == 1,
                    "start": from, "duration": to - from, "channel": {"alternatives": [best]}});
                from = to;
                let result = Message::text(result.to_string());
                socket.send(result).await.unwrap();
            }
        });
        Stream::open(&service(address)).await.unwrap()
    }

    /// Nobody spoke behind the pause, so the word a reader has from there is nobody's. If they went on it is theirs, and a reader that says
    /// when each word was said is left as it is.
    #[tokio::test]
    async fn what_a_reader_has_behind_the_pause_is_the_lines_only_if_they_went_on() {
        let whole = whole("500 Not asked", "").await;
        let all = "I saw him yesterday. Yeah.";
        for (timed, goes_on, late, last) in [
            (false, false, false, "I saw him yesterday."),
            (false, true, false, all),
            // Only once that word is there: it is told then.
            (false, true, true, all),
            (true, false, false, all),
        ] {
            let (says, sounds) = mpsc::unbounded_channel();
            let (tells, mut told) = mpsc::unbounded_channel();
            let speaks = async {
                for _ in 0..50 {
                    says.send(Sound::Heard(vec![9; 320])).unwrap();
                }
                says.send(Sound::Heard(vec![0; 1_920])).unwrap();
                let pause = Sound::Pause {
                    since_us: 7,
                    spoke: 1.0,
                };
                says.send(pause).unwrap();
                while !matches!(told.recv().await, Some(Told::Paused(..))) {}
                if goes_on && !late {
                    says.send(Sound::Speaks).unwrap();
                }
                for _ in 0..30 {
                    says.send(Sound::Heard(vec![0; 320])).unwrap();
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
                if late {
                    says.send(Sound::Speaks).unwrap();
                }
                let spoke = if goes_on { 1.6 } else { 1.0 };
                says.send(Sound::Over { spoke }).unwrap();
            };
            let live = Live::from(Some(hears_more(timed, None).await));
            let reads = read(live, &whole, sounds, |one| tells.send(one).unwrap());
            tokio::join!(speaks, reads);
            drop(tells);
            let mut behind = Vec::new();
            while let Some(one) = told.recv().await {
                behind.push(one);
            }
            assert_eq!(
                behind.last(),
                Some(&words(last)),
                "{timed} {goes_on} {late}"
            );
            // Nor is it told before the end.
            let grew = behind.iter().any(|one| matches!(one, Told::Grew(_)));
            assert_eq!(grew, last == all, "{timed} {goes_on} {late}");
        }
    }

    /// So it is with the reader that hears a line in one piece, whose words count where they took a breath in it.
    #[tokio::test]
    async fn what_the_one_in_one_piece_has_behind_the_pause_is_nobodys_too() {
        let whole = whole("500 Not asked", "").await;
        for (goes_on, last) in [
            (false, "I saw him yesterday."),
            (true, "I saw him yesterday. Yeah."),
        ] {
            let (says, sounds) = mpsc::unbounded_channel();
            let (tells, mut told) = mpsc::unbounded_channel();
            let hears = |samples: i16, blocks: usize| {
                for _ in 0..blocks {
                    says.send(Sound::Heard(vec![samples; 320])).unwrap();
                }
            };
            let speaks = async {
                hears(9, 50);
                hears(0, 6);
                let pause = |spoke| Sound::Pause { since_us: 7, spoke };
                says.send(pause(1.0)).unwrap();
                while !matches!(told.recv().await, Some(Told::Paused(..))) {}
                says.send(Sound::Speaks).unwrap();
                hears(9, 44);
                hears(0, 6);
                says.send(pause(2.0)).unwrap();
                while !matches!(told.recv().await, Some(Told::Paused(..))) {}
                tokio::time::sleep(Duration::from_millis(200)).await;
                if goes_on {
                    says.send(Sound::Speaks).unwrap();
                }
                hears(0, 30);
                tokio::time::sleep(Duration::from_millis(200)).await;
                let spoke = if goes_on { 2.5 } else { 2.0 };
                says.send(Sound::Over { spoke }).unwrap();
            };
            let live = Live {
                at_pauses: Some(live(&["I saw.", "Them yesterday."], Then::Stays).await),
                in_one: Some(hears_more(false, Some(33_600)).await),
                second: None,
                better: None,
            };
            let reads = read(live, &whole, sounds, |one| tells.send(one).unwrap());
            tokio::join!(speaks, reads);
            drop(tells);
            let mut end = None;
            while let Some(one) = told.recv().await {
                end = Some(one);
            }
            assert_eq!(end, Some(words(last)), "{goes_on}");
        }
    }

    /// And so it is told at the pause itself, though the one asked there answers only after a noise.
    #[tokio::test]
    async fn a_late_answer_at_the_pause_brings_no_word_of_a_noise() {
        let whole = whole("500 Not asked", "").await;
        for goes_on in [false, true] {
            let (says, sounds) = mpsc::unbounded_channel();
            let (tells, mut told) = mpsc::unbounded_channel();
            let hears = |samples: i16, blocks: usize| {
                for _ in 0..blocks {
                    says.send(Sound::Heard(vec![samples; 320])).unwrap();
                }
            };
            let speaks = async {
                hears(9, 50);
                hears(0, 6);
                let pause = |spoke| Sound::Pause { since_us: 7, spoke };
                says.send(pause(1.0)).unwrap();
                while !matches!(told.recv().await, Some(Told::Paused(..))) {}
                says.send(Sound::Speaks).unwrap();
                hears(9, 44);
                hears(0, 6);
                says.send(pause(2.0)).unwrap();
                // Its answer takes 0.3 s; by then the other has made a word of what came behind.
                tokio::time::sleep(Duration::from_millis(50)).await;
                if goes_on {
                    says.send(Sound::Speaks).unwrap();
                }
                hears(0, 30);
                tokio::time::sleep(Duration::from_millis(500)).await;
                let spoke = if goes_on { 2.5 } else { 2.0 };
                says.send(Sound::Over { spoke }).unwrap();
            };
            let live = Live {
                at_pauses: Some(live(&["I saw.", "Them yesterday."], Then::Slow).await),
                in_one: Some(hears_more(false, Some(33_600)).await),
                second: None,
                better: None,
            };
            let reads = read(live, &whole, sounds, |one| tells.send(one).unwrap());
            tokio::join!(speaks, reads);
            drop(tells);
            let (mut at_pause, mut end) = (None, None);
            while let Some(one) = told.recv().await {
                match one {
                    Told::InOne(_, words, _) => at_pause = Some(words),
                    one => end = Some(one),
                }
            }
            let (said, all) = ("I saw him yesterday.", "I saw him yesterday. Yeah.");
            assert_eq!(at_pause.as_deref(), (!goes_on).then_some(said), "{goes_on}");
            assert_eq!(
                end,
                Some(words(if goes_on { all } else { said })),
                "{goes_on}"
            );
        }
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
                second: None,
                better: None,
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
            second: None,
            better: None,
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
            while !matches!(
                told.recv().await,
                Some(Told::Paused(7, Read::Words(_), None))
            ) {}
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
            second: None,
            better: None,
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

    /// A reader that tells these results as its first sound comes, asked by nobody: how far each goes, and its words, and
    /// whether they are `settled`.
    async fn tells(results: &'static [(f64, &'static str)], settled: bool) -> Stream {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
            while !socket.next().await.unwrap().unwrap().is_binary() {}
            for (to, words) in results {
                let said = serde_json::json!({"type": "Results", "is_final": settled, "start": 0.0, "duration": to,
                    "channel": {"alternatives": [{"transcript": words}]}});
                let said = tokio_tungstenite::tungstenite::Message::text(said.to_string());
                socket.send(said).await.unwrap();
            }
            while socket.next().await.is_some() {}
        });
        let url = format!("ws://{address}/listen");
        Stream::open(&service(url)).await.unwrap()
    }

    /// In pieces two words were heard, and in one piece none: that one's words will be the line's. It says so of a pause only
    /// if it has listened that far, had no word all along, and they had gone on from an earlier pause: else the pieces count.
    #[tokio::test]
    async fn no_word_in_one_piece_is_told_at_a_pause_and_not_hearing_so_far_is_not() {
        for (what, results, goes_on, no_word) in [
            ("none", &[(1.0, ""), (2.2, "")][..], true, true),
            ("not that far yet", &[(1.0, "")], true, false),
            ("nothing at all yet", &[], true, false),
            (
                "a word that went again",
                &[(0.8, "Can"), (2.2, "")],
                true,
                false,
            ),
            ("no earlier pause", &[(1.0, ""), (2.2, "")], false, false),
        ] {
            let whole = whole("500 Not asked", "").await;
            let live = Live {
                at_pauses: Some(live(&["Oh", "no."], Then::Stays).await),
                in_one: Some(tells(results, false).await),
                second: None,
                better: None,
            };
            let (says, sounds) = mpsc::unbounded_channel();
            let (tells, mut told) = mpsc::unbounded_channel();
            let reads = read(live, &whole, sounds, |one| drop(tells.send(one)));
            let speaks = async {
                let mut all = Vec::new();
                for (since_us, spoke) in [(7, 1.0), (8, 2.2)]
                    .into_iter()
                    .take(1 + usize::from(goes_on))
                {
                    says.send(Sound::Speaks).unwrap();
                    says.send(Sound::Heard(vec![9; 16_000])).unwrap();
                    says.send(Sound::Heard(vec![0; 3_200])).unwrap();
                    says.send(Sound::Pause { since_us, spoke }).unwrap();
                    while !matches!(all.last(), Some(Told::Paused(..))) {
                        all.push(told.recv().await.unwrap());
                    }
                    all.push(Told::Word);
                }
                // What else it has to say of that pause.
                while let Ok(Some(one)) =
                    tokio::time::timeout(Duration::from_millis(300), told.recv()).await
                {
                    all.push(one);
                }
                drop(says);
                all
            };
            let (all, _) = tokio::join!(speaks, reads);
            assert_eq!(all.contains(&Told::NoWord(8)), no_word, "{what}: {all:?}");
            assert!(!all.contains(&Told::NoWord(7)), "{what}: {all:?}");
        }
    }

    /// In pieces "I scream." was heard, and in one piece "ice cream": that one's words will be the line's, so they are told while
    /// they still pause, once, and after those of the pieces. Not before it has settled all they said, not where both heard the
    /// same, and not at a first pause: there the pieces are the line.
    #[tokio::test]
    async fn other_words_in_one_piece_are_told_at_the_pause() {
        const ALL: &str = "Get me ice cream.";
        for (what, results, goes_on, told_then) in [
            ("others", &[(2.2, ALL)][..], true, Some(ALL)),
            (
                "in two results",
                &[(1.0, "Get me"), (2.2, "ice cream.")],
                true,
                Some(ALL),
            ),
            ("the same", &[(2.2, "Get me I scream.")], true, None),
            ("not that far yet", &[(1.0, "Get me")], true, None),
            ("nothing yet", &[], true, None),
            ("no earlier pause", &[(2.2, ALL)], false, None),
        ] {
            let whole = whole("500 Not asked", "").await;
            let live = Live {
                at_pauses: Some(live(&["Get me", "I scream."], Then::Stays).await),
                in_one: Some(tells(results, true).await),
                second: None,
                better: None,
            };
            let (says, sounds) = mpsc::unbounded_channel();
            let (tells, mut told) = mpsc::unbounded_channel();
            let reads = read(live, &whole, sounds, |one| drop(tells.send(one)));
            let speaks = async {
                let mut all = Vec::new();
                for (since_us, spoke) in [(7, 1.0), (8, 2.2)]
                    .into_iter()
                    .take(1 + usize::from(goes_on))
                {
                    says.send(Sound::Speaks).unwrap();
                    says.send(Sound::Heard(vec![9; 16_000])).unwrap();
                    says.send(Sound::Heard(vec![0; 3_200])).unwrap();
                    says.send(Sound::Pause { since_us, spoke }).unwrap();
                    while !matches!(all.last(), Some(Told::Paused(..))) {
                        all.push(told.recv().await.unwrap());
                    }
                    all.push(Told::Word);
                }
                while let Ok(Some(one)) =
                    tokio::time::timeout(Duration::from_millis(300), told.recv()).await
                {
                    all.push(one);
                }
                drop(says);
                all
            };
            let (all, _) = tokio::join!(speaks, reads);
            let in_one: Vec<_> = (all.iter())
                .filter(|one| matches!(one, Told::InOne(..)))
                .cloned()
                .collect();
            let wanted: Vec<_> = (told_then.iter())
                .map(|words| Told::InOne(8, (*words).to_owned(), None))
                .collect();
            assert_eq!(in_one, wanted, "{what}: {all:?}");
        }
    }

    /// The one asked at the pauses broke off: the other has had all of the sound, and nobody reads the line whole.
    #[tokio::test]
    async fn the_other_reader_has_the_line_when_one_breaks_off() {
        let whole = whole("500 Not asked", "").await;
        let live = Live {
            at_pauses: None,
            in_one: Some(live(&["Hey Lamp, what time is it?"], Then::Stays).await),
            second: None,
            better: None,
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
            while !matches!(
                told.recv().await,
                Some(Told::Paused(7, Read::Words(_), None))
            ) {}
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
            let mut comes = [Sound::Called, pause];
            if !before {
                comes.reverse();
            }
            // Called twice, it is read once.
            for sound in comes.into_iter().chain([Sound::Called]) {
                says.send(sound).unwrap();
            }
            // Nobody listens any more once the better words are here.
            let reads = read(Some(live).into(), &whole, sounds, |one| {
                drop(tells.send(one))
            });
            let speaks = async move {
                let better = loop {
                    if let Some(Told::Better(since_us, words, _)) = told.recv().await {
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

    /// The same, read as the line is said: its words are told at each pause and it goes on listening when they do. One that is lost is
    /// read whole there and then, and a line that is over before its last pause was read has those words with it.
    #[tokio::test]
    async fn a_called_line_is_read_again_as_it_is_said() {
        const LIVE: &[&str] = &["Hey Lamp,", "what's this?"];
        let words = |words: &str| Read::Words(words.into());
        let all = "Hey Lamp, what's this?";
        // Whether the whole reading comes, and after how long; the live one; whether the line is over in its second pause at once.
        for (what, status, after_ms, answers, then, over_at_once, wanted, last) in [
            (
                "the live one is first",
                "200 OK",
                700,
                LIVE,
                Then::Stays,
                false,
                &["Hey Lamp,", all][..],
                words(all),
            ),
            (
                "the same as it is over",
                "200 OK",
                700,
                LIVE,
                Then::Stays,
                true,
                &["Hey Lamp,"],
                words(all),
            ),
            (
                "the live one is lost",
                "200 OK",
                700,
                &["Hey Lamp,"][..],
                Then::Closes,
                false,
                &["Hey Lamp,", "read whole"],
                words("read whole"),
            ),
            (
                "the live one hangs",
                "200 OK",
                700,
                &["Hey Lamp,"],
                Then::Hangs,
                true,
                &["Hey Lamp,"],
                words("read whole"),
            ),
            (
                "the whole one is first",
                "200 OK",
                0,
                &[],
                Then::Hangs,
                false,
                &["read whole", "read whole"],
                words("read whole"),
            ),
            (
                "there is no whole one",
                "503 Busy",
                0,
                LIVE,
                Then::Stays,
                false,
                &["Hey Lamp,", all],
                words(all),
            ),
            (
                "the whole one is empty",
                "200 OK",
                0,
                LIVE,
                Then::Slow,
                false,
                &["Hey Lamp,", all],
                words(all),
            ),
            (
                "the whole one is empty, and it is over",
                "200 OK",
                0,
                LIVE,
                Then::Slow,
                true,
                &["Hey Lamp,"],
                words(all),
            ),
            (
                "neither, and the whole one fails late",
                "503 Busy",
                1_250,
                &["Hey Lamp,"],
                Then::Hangs,
                true,
                &["Hey Lamp,"],
                Read::Failed,
            ),
            (
                "neither",
                "503 Busy",
                0,
                &["Hey Lamp,"],
                Then::Hangs,
                true,
                &["Hey Lamp,"],
                Read::Failed,
            ),
        ] {
            let heard = if what.contains("empty") {
                ""
            } else {
                "read whole"
            };
            let best = serde_json::json!({"transcript": heard});
            let whole = answer_after(status, best, after_ms).await;
            let live = Live {
                at_pauses: Some(self::live(&["Amen", "what is"], Then::Stays).await),
                in_one: None,
                second: None,
                better: Some(service(live_at(answers, then).await)),
            };
            let (says, sounds) = mpsc::unbounded_channel();
            let (tells, mut told) = mpsc::unbounded_channel();
            let reads = read(live, &whole, sounds, |one| drop(tells.send(one)));
            let speaks = async move {
                let mut better = Vec::new();
                says.send(Sound::Called).unwrap();
                for part in 0..2_u32 {
                    if part == 1 {
                        says.send(Sound::Speaks).unwrap();
                    }
                    for _ in 0..50 {
                        says.send(Sound::Heard(vec![9; 320])).unwrap();
                    }
                    says.send(Sound::Heard(vec![0; 3_200])).unwrap();
                    let (since_us, spoke) = (7 + u64::from(part), 1.0 + 1.2 * f64::from(part));
                    says.send(Sound::Pause { since_us, spoke }).unwrap();
                    let told_there = part == 0 || !over_at_once;
                    while told_there && better.len() == part as usize {
                        if let Some(Told::Better(at, words, _)) = told.recv().await {
                            assert_eq!(at, since_us, "{what}");
                            better.push(words);
                        }
                    }
                }
                says.send(Sound::Over { spoke: 2.2 }).unwrap();
                (better, told)
            };
            let ((better, mut told), read) = tokio::join!(speaks, reads);
            let (_, mut ahead) = read.expect("the line's sound");
            // Nobody waits for ever.
            // The live one was given its time at the pause, and gets none beyond that when the whole one fails late.
            let most = Duration::from_millis(after_ms.max(1_000) + 400);
            let read = tokio::time::timeout(most, ahead.join_next()).await;
            let read = read.expect(what).unwrap().unwrap().0;
            assert_eq!(
                (better, read),
                (
                    wanted.iter().map(|words| (*words).to_owned()).collect(),
                    last
                ),
                "{what}"
            );
            assert!(ahead.is_empty(), "{what}: one second reading");
            // The first reader has the line as ever.
            let mut all = Vec::new();
            while let Ok(one) = told.try_recv() {
                all.push(one);
            }
            assert_eq!(all.last(), Some(&self::words("Amen what is")), "{what}");
        }
    }

    /// Its door takes the call and never answers (Quiet 2 on #13038, 28 Dec). A pause isn't waited for longer than for its words.
    #[tokio::test]
    async fn a_second_reading_that_never_opens_is_read_whole_in_time() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("ws://{}/listen", listener.local_addr().unwrap());
        let whole = whole("200 OK", "read whole").await;
        let live = Live {
            at_pauses: Some(live(&["Amen"], Then::Stays).await),
            in_one: None,
            second: None,
            better: Some(service(address)),
        };
        let (says, sounds) = mpsc::unbounded_channel();
        let (tells, mut told) = mpsc::unbounded_channel();
        for sound in [
            Sound::Called,
            Sound::Heard(vec![9; 16_000]),
            Sound::Heard(vec![0; 3_200]),
            Sound::Pause {
                since_us: 7,
                spoke: 1.0,
            },
        ] {
            says.send(sound).unwrap();
        }
        let began = Instant::now();
        let reads = read(live, &whole, sounds, |one| drop(tells.send(one)));
        let waits = async {
            while told.recv().await != Some(Told::Better(7, "read whole".into(), None)) {}
            let took = began.elapsed();
            says.send(Sound::Over { spoke: 1.0 }).unwrap();
            took
        };
        let (took, read) = tokio::join!(waits, reads);
        assert!(read.is_some() && took < LAST_WORDS * 2, "{took:?}");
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
                Told::Whole(Read::Words("All of it.".into()), None),
            ),
        ] {
            let began = Instant::now();
            let told = line(Some(live(answers, Then::Hangs).await), &whole).await;
            // Not the second each of the two asks may take.
            assert!(began.elapsed() < LAST_WORDS * 2, "{:?}", began.elapsed());
            let paused = at_the_pause.map_or(Told::Paused(7, Read::Failed, None), paused);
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
            [
                Told::Paused(7, Read::Nothing, None),
                Told::Read(Read::Nothing, None)
            ]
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
            assert_eq!(last, &Told::Whole(Read::Words(all.into()), None));
        }
        let told = line(None, &whole).await;
        assert!(
            matches!(&told[..], [Told::Broke(_), Told::Paused(7, Read::Failed, None), Told::Whole(Read::Words(last), None)] if last == all)
        );
    }

    #[tokio::test]
    async fn a_line_nobody_could_read_says_so() {
        let whole = whole("503 Busy", "").await;
        let told = line(None, &whole).await;
        assert_eq!(told.last(), Some(&Told::Whole(Read::Failed, None)));
        assert_eq!(told.len(), 4);
    }

    /// The network went in the middle of the line: "Hey Lamp," was there, and is told as what it is.
    #[tokio::test]
    async fn words_from_before_it_broke_off_are_told_when_nobody_can_read_it() {
        let whole = whole("503 Busy", "").await;
        let told = line(Some(live(&["Hey Lamp,"], Then::Closes).await), &whole).await;
        let early = Told::Read(Read::Early("Hey Lamp,".into()), None);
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
            assert!(matches!(
                told.last(),
                Some(Told::Read(..) | Told::Whole(..))
            ));
            assert_eq!(service.nearer().is_none(), left);
        }
    }

    /// A reader that answers each ask with the next of these, and how sure it is of each word; none: it never answers.
    async fn sure_of(answers: &'static [(&'static str, f64)]) -> Option<Stream> {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
            let (mut from, mut to, mut answers) = (0.0, 0.0, answers.iter());
            while let Some(Ok(message)) = socket.next().await {
                if message.is_binary() {
                    to += message.len() as f64 / 32_000.0;
                } else if message.to_string().contains("Finalize")
                    && let Some((words, sure)) = answers.next()
                {
                    let each: Vec<_> = (words.split_whitespace())
                        .map(|word| serde_json::json!({"word": word, "start": from, "end": to, "confidence": sure}))
                        .collect();
                    let said = serde_json::json!({"type": "Results", "is_final": true, "from_finalize": true, "start": from,
                        "duration": to - from, "channel": {"alternatives": [{"transcript": words, "words": each}]}});
                    from = to;
                    socket.send(Message::text(said.to_string())).await.unwrap();
                }
            }
        });
        Some(
            Stream::open(&service(format!("ws://{address}/listen")))
                .await
                .unwrap(),
        )
    }

    /// In a talk both readers hear the line from its beginning, and at a pause as at its end the surer one's words are told, with what
    /// the other had. A second one that isn't there, or doesn't answer, takes nothing from the first: its words are told, and no
    /// language, as nothing was compared.
    #[tokio::test]
    async fn a_talks_line_is_the_surer_readers_at_a_pause_and_at_its_end() {
        const EN: &[(&str, f64)] = &[("May you roy", 0.6), ("hey.", 0.5)];
        const VI: &[(&str, f64)] = &[("Mấy giờ rồi", 0.95), ("hả?", 0.9)];
        const NONE: &[(&str, f64)] = &[("", 0.0), ("", 0.0)];
        const HANGS: &[(&str, f64)] = &[];
        let whole = whole("500 Not asked", "").await;
        let two = |language: &str, other: Option<(&str, &str)>| {
            let of = |(language, words): (&str, &str)| pai_msgs::OtherReading {
                language: language.into(),
                words: words.into(),
            };
            Some(OfTwo {
                language: language.into(),
                other: other.map(of),
            })
        };
        let words = |words: &str| Read::Words(words.into());
        let (en, vi) = ("May you roy", "Mấy giờ rồi");
        let (all_en, all_vi) = ("May you roy hey.", "Mấy giờ rồi hả?");
        for (what, first, second, paused, over) in [
            (
                "the second is surer",
                EN,
                Some(VI),
                (words(vi), two("vi", Some(("en", en)))),
                (words(all_vi), two("vi", Some(("en", all_en)))),
            ),
            (
                "the first is surer",
                VI,
                Some(EN),
                (words(vi), two("en", Some(("vi", en)))),
                (words(all_vi), two("en", Some(("vi", all_en)))),
            ),
            (
                "only the second has a word",
                NONE,
                Some(VI),
                (words(vi), two("vi", None)),
                (words(all_vi), two("vi", None)),
            ),
            (
                "only the first has a word",
                EN,
                Some(NONE),
                (words(en), two("en", None)),
                (words(all_en), two("en", None)),
            ),
            (
                "none has",
                NONE,
                Some(NONE),
                (Read::Nothing, None),
                (Read::Nothing, None),
            ),
            (
                "the second hangs",
                EN,
                Some(HANGS),
                (words(en), None),
                (words(all_en), None),
            ),
            (
                "the second never opens",
                EN,
                None,
                (words(en), None),
                (words(all_en), None),
            ),
        ] {
            let second = match second {
                Some(answers) => sure_of(answers).await,
                None => None,
            };
            // The talk's connections are open before its line begins.
            let mut second = Second::new("vi".into(), async move { second });
            second.goes_on(&[]).await;
            let live = Live {
                at_pauses: sure_of(first).await,
                in_one: None,
                second: Some(second),
                better: None,
            };
            let since = std::time::Instant::now();
            let told = line(live, &whole).await;
            let at_pause = told.iter().find(|one| matches!(one, Told::Paused(..)));
            assert_eq!(
                at_pause,
                Some(&Told::Paused(7, paused.0, paused.1)),
                "{what}"
            );
            assert_eq!(told.last(), Some(&Told::Read(over.0, over.1)), "{what}");
            // One that hangs is waited for as long as the first would be, at the pause and at the end.
            let most = if what == "the second hangs" {
                LAST_WORDS * 2
            } else {
                Duration::ZERO
            };
            assert!(
                since.elapsed() < most + LAST_WORDS / 2,
                "{what}: {:?}",
                since.elapsed()
            );
        }
    }

    /// A called line of the room, heard as it is said in both languages of a home: at each pause the surer reader's words are told, also where
    /// the second one answers later. One that hangs is waited for as long as the first would be.
    #[tokio::test]
    async fn a_called_line_is_read_as_it_is_said_in_both_languages() {
        const EN: &[(&str, f64)] = &[("May you roy", 0.6), ("hey.", 0.5)];
        const VI: &[(&str, f64)] = &[("Mấy giờ rồi", 0.95), ("hả?", 0.9)];
        const HANGS: &[(&str, f64)] = &[];
        let write = |text: &str, _: &Words| text.to_owned();
        for (what, second, pauses) in [
            (
                "both",
                VI,
                [
                    ("Mấy giờ rồi", Some("May you roy")),
                    ("Mấy giờ rồi hả?", Some("May you roy hey.")),
                ],
            ),
            (
                "the second hangs",
                HANGS,
                [("May you roy", None), ("May you roy hey.", None)],
            ),
        ] {
            let (first, second) = (sure_of(EN).await.unwrap(), sure_of(second).await);
            let mut as_said = AsSaid::with(first, Second::new("vi".into(), async move { second }));
            let mut sound = Vec::new();
            for (n, (words, other)) in pauses.into_iter().enumerate() {
                as_said.speaks();
                for _ in 0..50 {
                    as_said.hears(&[9; 320]);
                    sound.extend([9; 320]);
                }
                let since_us = n as u64 + 7;
                as_said.pauses(since_us, sound.len() as f64 / 16_000.0);
                assert!(as_said.is_asked());
                // Let go of again and again, as the line does with each sound that comes.
                let went = loop {
                    let said = as_said.said(&sound, &write);
                    if let Ok(went) = tokio::time::timeout(Duration::from_millis(1), said).await {
                        break went;
                    }
                };
                let of_two = other.map(|other| OfTwo {
                    language: "vi".into(),
                    other: Some(pai_msgs::OtherReading {
                        language: "en".into(),
                        words: other.into(),
                    }),
                });
                let Went::Read(at, read, told) = went else {
                    panic!("{what}: lost")
                };
                assert_eq!(
                    (at, read, told),
                    (since_us, Read::Words(words.into()), of_two),
                    "{what}"
                );
                assert!(!as_said.is_asked());
            }
        }
    }
}
