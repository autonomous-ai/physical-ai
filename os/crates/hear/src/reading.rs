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
    /// they pause already: if nobody speaks after the pause, this is all of it.
    Called,
    /// Whether its words so far seem to be for the lamp, as whoever judges says while they still speak. It is read whole as a called one
    /// for as long as they do.
    Seems(bool),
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
    /// For the journal, before the [`Told::Read`] of a line read live: how many words that reader had of it, and how sure it was of
    /// them on average and of the one it was least sure of. Neither from one that doesn't say. And what came with no word in it before
    /// the line's first.
    Sure(usize, Option<(f64, f64)>, NoneSoFar),
    /// As [`Told::Read`], of a line that was read whole in one request.
    Whole(Read, Option<OfTwo>),
    /// For the journal: why it wasn't read live to its end.
    Broke(String),
}

/// For the journal: what each live reading of a line sent with no word in it, by itself and not asked at a pause, until its first word.
/// Whether "listened up to here, and no word" can be told while a sound goes on hangs on how often that comes, and how far behind the
/// sound. The one at the pauses, and the one that hears the line in one piece; and where the line's last speech ended, in seconds.
/// What comes while they pause is marked: the service sends one by itself after 0.3 s of quiet, and a pause is told today already.
/// Times alone, never a word.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoneSoFar([Empties; 2], f64);

#[derive(Clone, Debug, Default, PartialEq)]
struct Empties {
    /// Whether the line had this reading as it began: one that wasn't there sent nothing, which says nothing of it.
    there: bool,
    /// How much of the line's sound there was as each came, how far it had listened, both in seconds, and whether they paused then:
    /// the first of them, and the last, which is the one that may go past where the first word begins.
    first: Vec<(f64, f64, bool)>,
    many: usize,
    /// How much sound there was as its first word came, and where in it that word begins, from a reader that says so. One that begins
    /// behind what was listened to leaves "no word" true.
    word: Option<(f64, Option<f64>)>,
}

impl Empties {
    /// The journal keeps so many of one reading: some seconds of sound with a result for each half of one.
    const KEPT: usize = 12;

    fn came(&mut self, heard: &crate::words::Heard, sound: &[i16], pausing: bool) {
        let there = sound.len() as f64 / 16_000.0;
        if self.word.is_some() {
            return;
        }
        if !heard.words.is_empty() {
            self.word = Some((there, heard.each.first().map(|word| word.from)));
        } else if !heard.asked_for {
            self.many += 1;
            if self.first.len() == Self::KEPT {
                self.first.pop();
            }
            self.first.push((there, heard.to, pausing));
        }
    }
}

impl std::fmt::Display for NoneSoFar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (of, one) in ["at the pauses", "; in one piece"].iter().zip(&self.0) {
            if !one.there {
                write!(f, "{of} not there")?;
                continue;
            }
            write!(f, "{of} {}", one.many)?;
            for (there, to, pausing) in &one.first {
                let mark = if *pausing { "p" } else { "" };
                write!(f, " {there:.2}/{to:.2}{mark}")?;
            }
            match one.word {
                Some((at, Some(from))) => write!(f, ", first word {at:.2} from {from:.2}")?,
                Some((at, None)) => write!(f, ", first word {at:.2} from -")?,
                None => write!(f, ", no word")?,
            }
        }
        write!(f, "; of {:.2} s", self.1)
    }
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
}

/// What a pause was told with: where they spoke last, and the better reading that was begun there.
struct AtPause {
    spoke: f64,
    text: String,
    sure: Told,
    of_two: Option<OfTwo>,
    ahead: Ahead,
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
    } = live;
    let mut sound = Vec::new();
    let (mut words, mut words_in_one) = (Words::default(), Words::default());
    // Whether the one at the pauses was asked at this one, and whether it was at one after which they went on.
    let (mut settles, mut in_pieces) = (false, false);
    let mut ahead = Ahead::new();
    // Since when they paused as that began, until it is told.
    let mut ahead_of = None;
    // Since when they pause, until the whole reading of a called line has begun there.
    let (mut called, mut seems, mut unread) = (false, false, None);
    if live.is_none() {
        whole.anew();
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
    // The one in one piece has had all words of the pause they are in. That stays so while it lasts: what it begins to hear behind them
    // takes none of them back.
    let mut one_had_all = false;
    // What was told at the newest pause, kept once they speak on: should they have been done there after all, the line is over as it would
    // have been in that pause.
    let mut at_pause: Option<AtPause> = None;
    let all_of = |words: &Words, spoke: f64| {
        let known = words.covers(spoke) && words.settled().is_some() && words.each().is_empty();
        known.then(|| (spoke, words.clone()))
    };
    let mut since_name: Option<SinceName> = None;
    // How it was begun, to begin it once more should it not be heard: the service, and from where it reads (`Ok`), or where the
    // name is said, where the line so far is read whole first (`Err`). Taken as it is used: once, so that a reader that is gone
    // isn't asked without end.
    let mut once_more: Option<(Service, Result<usize, Option<usize>>)> = None;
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
    let mut none_so_far = NoneSoFar::default();
    none_so_far.0[0].there = live.is_some();
    none_so_far.0[1].there = in_one.is_some();
    let mut pausing = false;
    let sure = |second: Option<&Second>, of_two: &Option<OfTwo>, words: &Words, none: NoneSoFar| {
        let second = second.filter(|_| of_two.as_ref().is_some_and(|of| of.language != language));
        let of = second.map_or(words, Second::words);
        let many = of
            .settled()
            .map_or(0, |text| text.split_whitespace().count());
        Told::Sure(many, of.sure().zip(of.least()), none)
    };
    // Whether the words told at this pause are the second language's.
    let mut in_second = false;
    let spoke = loop {
        if (called || seems)
            && let Some(since_us) = unread.take()
        {
            let (whole, sound) = (whole.clone(), sound.clone());
            ahead.spawn(async move { whole_read(&whole, &sound).await });
            ahead_of = Some(since_us);
        }
        if let Some((_, spoke)) = pauses {
            one_had_all |= words_in_one.covers(spoke);
            if by_then[1].is_none() {
                by_then[1] = all_of(&words_in_one, spoke);
            }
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
                at_pause = match &said {
                    Read::Words(text) => Some(AtPause {
                        spoke: rest.spoke,
                        text: text.clone(),
                        sure: sure(second.as_ref(), &of_two, &words, none_so_far.clone()),
                        of_two: of_two.clone(),
                        ahead: Ahead::new(),
                    }),
                    _ => None,
                };
                told(Told::Paused(since_us, said, of_two));
                by_then[0] = all_of(&words, rest.spoke).filter(|_| here);
                (pause, said_all) = (None, here);
            }
        }
        if in_pieces
            && pause.is_none()
            && in_one.is_some()
            && let Some((since_us, _)) = pauses.take_if(|_| one_had_all)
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
                if let Some(at_pause) = &mut at_pause {
                    at_pause.sure = sure(second.as_ref(), &of_two, one, none_so_far.clone());
                    (at_pause.text, at_pause.of_two) = (said.clone(), of_two.clone());
                }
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
                        // They were done at the pause before, and its words are theirs.
                        if let Some(then) = at_pause.take_if(|then| (then.spoke - spoke).abs() <= COVERED) {
                            told(then.sure);
                            told(Told::Read(Read::Words(then.text), then.of_two));
                            return Some((sound, then.ahead));
                        }
                        // What the live reading has is everybody's.
                        (live, in_one, second) = (None, None, None);
                        (words, ahead) = (Words::default(), Ahead::new());
                        by_then = [None, None];
                        break spoke;
                    }
                    Some(Sound::Following { from, service }) => {
                        following = true;
                        once_more = Some((service.clone(), Ok(from)));
                        since_name = Some(SinceName::new(service, from));
                        true
                    }
                    Some(Sound::Beside { call, service }) => {
                        following = false;
                        once_more = Some((service.clone(), Err(call)));
                        since_name = Some(SinceName::beside(service, whole.clone(), sound.clone(), call));
                        true
                    }
                    Some(Sound::Called) => {
                        called = true;
                        true
                    }
                    Some(Sound::Seems(so)) => {
                        seems = so;
                        // It is for somebody else after all: nobody waits for what is still out. Called in this pause yet, it begins anew.
                        if !so && !called && ahead_of.is_some() {
                            (ahead, unread) = (Ahead::new(), ahead_of.take());
                        }
                        true
                    }
                    Some(Sound::Speaks) => {
                        pausing = false;
                        unread = None;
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
                        one_had_all = false;
                        if let Some(second) = &mut second {
                            second.speaks();
                        }
                        let begun = std::mem::replace(&mut ahead, Ahead::new());
                        if let Some(at_pause) = &mut at_pause
                            && !begun.is_empty()
                        {
                            at_pause.ahead = begun;
                        }
                        ahead_of = None;
                        true
                    }
                    Some(Sound::Pause { since_us, spoke }) => {
                        pausing = true;
                        unread = Some(since_us);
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
                        if in_one.as_mut().is_some_and(|live| !live.hear(&samples)) {
                            told(broke(
                                whole,
                                &mut in_one,
                                "speech to text takes no more sound".into(),
                            ));
                        }
                        live.as_mut().is_none_or(|live| live.hear(&samples))
                    }
                };
                if !taken {
                    told(broke(whole, &mut live, "speech to text takes no more sound".into()));
                }
            }
            () = goes_on(&mut second, &sound) => {}
            words = after_the_name(&mut since_name, &sound) => match words {
                Some(followed) if following => after = followed.words,
                Some(followed) => told(Told::SinceName(followed)),
                // Not heard. Nobody need pause for it to be read again: a radio never does, and a second call behind one that was
                // cut out was asked about by nobody.
                None => match once_more.take() {
                    Some((service, Ok(from))) => since_name = Some(SinceName::new(service, from)),
                    Some((service, Err(_))) => {
                        since_name = Some(SinceName::beside(service, whole.clone(), sound.clone(), None));
                    }
                    None => {
                        since_name = None;
                        told(Told::NotFollowed);
                    }
                },
            },
            Some(read) = ahead.join_next(), if ahead_of.is_some() => {
                if let Ok(read) = read {
                    if let (Some(since_us), Read::Words(words)) = (ahead_of, &read.0) {
                        told(Told::Better(since_us, words.clone(), read.1.clone()));
                    }
                    // Here for the line, should it be over in this pause.
                    ahead.spawn(std::future::ready(read));
                }
                ahead_of = None;
            }
            said = next(&mut live) => match said {
                Ok(heard) => {
                    whole.address.words(&heard);
                    none_so_far.0[0].came(&heard, &sound, pausing);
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
                Err(why) => told(broke(whole, &mut live, why)),
            },
            said = next(&mut in_one) => match said {
                Ok(heard) => {
                    none_so_far.0[1].came(&heard, &sound, pausing);
                    words_in_one.add(heard);
                }
                Err(why) => told(broke(whole, &mut in_one, why)),
            }
        }
    };
    // Taken back with its reading already answered: that one is no words of the line either.
    if !called && !seems {
        ahead = Ahead::new();
    }
    none_so_far.1 = spoke;
    if let Some(second) = &mut second {
        second.over(spoke);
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
                    second.answers().await;
                }
                let read = words.settled().map(|text| write(text, &words, &after));
                let read = read.map_or(Read::Nothing, Read::Words);
                let (read, of_two) = surer(second.as_ref(), read, &words, &after);
                told(sure(second.as_ref(), &of_two, &words, none_so_far));
                told(Told::Read(read, of_two));
                return Some((sound, ahead));
            }
            Some(why) => told(broke(whole, &mut Some(stream), why)),
        }
    }
    if let Some((all, words)) = in_pieces_all {
        if let Some(second) = &mut second {
            second.answers().await;
        }
        let (read, of_two) = surer(second.as_ref(), Read::Words(all), &words, &after);
        told(sure(second.as_ref(), &of_two, &words, none_so_far));
        told(Told::Read(read, of_two));
        return Some((sound, ahead));
    }
    let (read, of_two, why) = whole_read(whole, &sound).await;
    // A new connection failed too: a reading still out from before the break would only be waited for. One that has
    // answered already, after the loop last looked, is kept.
    if read == Read::Failed && ahead_of.is_some() {
        let mut done = Ahead::new();
        while let Some(read) = ahead.try_join_next() {
            if let Ok(read) = read {
                done.spawn(std::future::ready(read));
            }
        }
        ahead = done;
    }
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

/// The live reading is over before its line is, and `why`: a nearer server isn't asked for the next one, and the line's
/// whole readings, the one begun ahead at a pause of a called line too, go out on a new connection ([`Whole::anew`]).
fn broke(whole: &Whole, live: &mut Option<Stream>, why: String) -> Told {
    whole.anew();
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

    /// A line that follows a cut one, read by a better reader whose first `failing` requests are refused: what was told of the words
    /// after the name, and how often it was asked.
    async fn followed_by(failing: usize) -> (Told, usize) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/whole", listener.local_addr().unwrap());
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counts = asked.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let (mut got, mut piece) = (0, [0; 65_536]);
                while got < 32_000 {
                    got += socket.read(&mut piece).await.unwrap();
                }
                let before = counts.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let body = r#"{"results":{"channels":[{"alternatives":[{"transcript":"call",
                    "words":[{"word":"call","start":0.1,"end":0.4}]}]}]}}"#;
                let status = if before < failing { "500 No" } else { "200 OK" };
                let answer = format!(
                    "HTTP/1.1 {status}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        let whole = Whole::new(&service(address)).unwrap();
        let (to, sounds) = mpsc::unbounded_channel();
        let call = Sound::Beside {
            call: None,
            // The live reader has nothing to add here.
            service: service("ws://127.0.0.1:1/listen".into()),
        };
        for sound in [Sound::Heard(vec![0; 32_000]), call] {
            to.send(sound).unwrap();
        }
        let (tells, mut told) = mpsc::unbounded_channel();
        let reads = tokio::spawn(async move {
            read(None.into(), &whole, sounds, |one| drop(tells.send(one))).await
        });
        let first = loop {
            let one = tokio::time::timeout(Duration::from_secs(5), told.recv())
                .await
                .expect("nothing was told of what followed")
                .unwrap();
            if matches!(one, Told::SinceName(_) | Told::NotFollowed) {
                break one;
            }
        };
        // Time for a request that shouldn't be made.
        tokio::time::sleep(Duration::from_millis(300)).await;
        reads.abort();
        (first, asked.load(std::sync::atomic::Ordering::SeqCst))
    }

    /// The live reading breaks off long after the call. What was said until then is read as one recording again: a live reader works
    /// through old sound hardly faster than it was spoken, so given all since the call it would be that far behind.
    #[tokio::test]
    async fn once_more_long_after_the_call_the_live_reader_is_not_given_all_since_then() {
        use futures_util::StreamExt;
        use tokio_tungstenite::tungstenite::Message;
        const SECOND: usize = 16_000;
        let (live, better) = (
            TcpListener::bind("127.0.0.1:0").await.unwrap(),
            TcpListener::bind("127.0.0.1:0").await.unwrap(),
        );
        let live_at = format!("ws://{}/listen", live.local_addr().unwrap());
        let whole_at = format!("http://{}/whole", better.local_addr().unwrap());
        let (tell, mut given) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            for turn in 0.. {
                let (socket, _) = live.accept().await.unwrap();
                let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
                let mut samples = 0;
                // The first breaks off with 25 s of it; what the second gets until nothing more comes is what it has to catch up with.
                while let Ok(Some(Ok(some))) =
                    tokio::time::timeout(Duration::from_secs(1), socket.next()).await
                {
                    if let Message::Binary(sound) = some {
                        samples += sound.len() / 2;
                    }
                    if turn == 0 && samples >= 25 * SECOND {
                        break;
                    }
                }
                tell.send(samples).unwrap();
            }
        });
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = better.accept().await {
                tokio::spawn(async move {
                    let (mut got, mut long, mut piece) = (Vec::new(), None, vec![0; 65_536]);
                    while long.is_none_or(|long| got.len() < long) {
                        let more = socket.read(&mut piece).await.unwrap();
                        got.extend_from_slice(&piece[..more]);
                        if long.is_none()
                            && let Some(head) = got.windows(4).position(|four| four == b"\r\n\r\n")
                        {
                            let text = String::from_utf8_lossy(&got[..head]).to_lowercase();
                            let body = text.split("content-length: ").nth(1).unwrap();
                            let body = body.lines().next().unwrap().parse::<usize>().unwrap();
                            long = Some(head + 4 + body);
                        }
                    }
                    let body = r#"{"results":{"channels":[{"alternatives":[{"transcript":"call",
                        "words":[{"word":"call","start":0.1,"end":0.4}]}]}]}}"#;
                    let answer = format!(
                        "HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
                        body.len()
                    );
                    socket.write_all(answer.as_bytes()).await.unwrap();
                });
            }
        });
        let whole = Whole::new(&service(whole_at)).unwrap();
        let (to, sounds) = mpsc::unbounded_channel();
        to.send(Sound::Heard(vec![0; 5 * SECOND])).unwrap();
        to.send(Sound::Beside {
            call: Some(4 * SECOND),
            service: service(live_at),
        })
        .unwrap();
        let reads = tokio::spawn(async move { read(None.into(), &whole, sounds, |_| ()).await });
        for _ in 0..26 * 5 {
            to.send(Sound::Heard(vec![0; SECOND / 5])).unwrap();
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(given.recv().await.unwrap() >= 25 * SECOND);
        let again = given.recv().await.unwrap();
        reads.abort();
        assert!(
            again < 5 * SECOND,
            "{:.1} s of old sound",
            again as f64 / SECOND as f64
        );
    }

    /// A reader that didn't answer once is asked again right away, with nobody pausing.
    #[tokio::test]
    async fn what_follows_the_name_is_read_once_more_when_it_was_not_heard() {
        let (told, asked) = followed_by(1).await;
        assert!(matches!(told, Told::SinceName(_)), "{told:?}");
        assert_eq!(asked, 2);
    }

    /// One that stays gone is asked exactly once more, and then it is said, as before.
    #[tokio::test]
    async fn a_reader_that_stays_gone_is_asked_exactly_once_more() {
        let (told, asked) = followed_by(usize::MAX).await;
        assert!(matches!(told, Told::NotFollowed), "{told:?}");
        assert_eq!(asked, 2);
    }

    /// A line of two seconds of speech with a pause after the first, each heard with 200 ms of quiet after it.
    async fn line(live: impl Into<Live>, whole: &Whole) -> Vec<Told> {
        let mut told = line_and_sure(live, whole).await;
        told.retain(|one| !matches!(one, Told::Sure(..)));
        told
    }

    async fn line_and_sure(live: impl Into<Live>, whole: &Whole) -> Vec<Told> {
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

    /// Tells on what a line brings, but for what only the journal gets.
    fn but_the_journal(tells: &mpsc::UnboundedSender<Told>) -> impl FnMut(Told) {
        move |one| {
            if !matches!(one, Told::Sure(..)) {
                tells.send(one).unwrap();
            }
        }
    }

    fn words(words: &str) -> Told {
        Told::Read(Read::Words(words.into()), None)
    }

    /// What comes with no word in it, before the first and not asked for, is written with how much sound there was and how far it had
    /// listened. An answer at a pause is none of those, nor is what comes behind a word.
    #[test]
    fn what_came_with_no_word_before_the_first_is_for_the_journal() {
        let result = |words: &str, to: f64, asked_for: bool| crate::words::Heard {
            words: words.into(),
            each: Vec::new(),
            sure: None,
            r#final: false,
            asked_for,
            from: 0.0,
            to,
        };
        let sound = [0; 48_000];
        let mut none = NoneSoFar::default();
        let mut timed = result("no", 1.9, false);
        timed.each.push(Word {
            word: "no".into(),
            from: 1.6,
            to: 1.8,
        });
        let mut other = Empties::default();
        other.came(&timed, &sound[..32_000], false);
        assert_eq!(other.word, Some((2.0, Some(1.6))));
        none.0[0].came(&result("", 0.9, false), &sound[..16_000], false);
        none.0[0].came(&result("", 1.2, false), &sound[..20_000], true);
        none.0[0].came(&result("", 1.5, true), &sound[..24_000], true);
        none.0[0].came(&result("no", 1.9, false), &sound[..32_000], false);
        none.0[0].came(&result("", 2.9, false), &sound, false);
        for _ in 0..19 {
            none.0[1].came(&result("", 0.5, false), &sound[..16_000], false);
        }
        none.0[1].came(&result("", 2.9, false), &sound, false);
        assert_eq!(
            none.to_string(),
            "at the pauses not there; in one piece not there; of 0.00 s"
        );
        none.0[0].there = true;
        none.0[1].there = true;
        none.1 = 3.0;
        let many = " 1.00/0.50".repeat(11);
        assert_eq!(
            none.to_string(),
            format!(
                "at the pauses 2 1.00/0.90 1.25/1.20p, first word 2.00 from -; in one piece 20{many} 3.00/2.90, no word; of 3.00 s"
            )
        );
    }

    /// How many words the line has and how sure their reader was of them, for the journal: nothing where it says none of that.
    #[tokio::test]
    async fn how_sure_a_lines_reader_was_of_its_words_is_told_before_them() {
        let whole = whole("500 Not asked", "").await;
        let said = sure_of(&[("May you roy", 0.6), ("hey.", 0.5)]).await;
        let told = line_and_sure(said, &whole).await;
        let [.., Told::Sure(many, Some((mean, least)), _), Told::Read(..)] = &told[..] else {
            panic!("{told:?}");
        };
        // The least of all the line's words, not of its last results alone.
        assert_eq!((*many, (mean * 1_000.0).round(), *least), (4, 575.0, 0.5));
        let said = sure_of(&[("May you", 0.3), ("roy hey.", 0.9)]).await;
        let told = line_and_sure(said, &whole).await;
        assert!(
            matches!(&told[..], [.., Told::Sure(4, Some((_, least)), _), Told::Read(..)] if *least == 0.3),
            "{told:?}"
        );
        let unsaid = live(&["May you roy", "hey."], Then::Stays).await;
        let told = line_and_sure(Some(unsaid), &whole).await;
        assert!(
            matches!(&told[..], [.., Told::Sure(4, None, _), Told::Read(..)]),
            "{told:?}"
        );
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
        let reads = read(live, &whole, sounds, but_the_journal(&tells));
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
        };
        let (says, sounds) = mpsc::unbounded_channel();
        let (tells, mut told) = mpsc::unbounded_channel();
        let reads = read(live, &whole, sounds, but_the_journal(&tells));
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

    /// They were done at a pause, and that is known only as somebody speaks on: the line has the words it was told with there, and nobody is asked
    /// for them again. Of another moment than that pause it is read whole.
    #[tokio::test]
    async fn done_at_the_pause_before_its_words_are_the_lines() {
        for (spoke, words) in [(1.0, Some("Turn it off.")), (0.5, None)] {
            let live = Live {
                at_pauses: Some(live(&["Turn it off.", "And then she said"], Then::Slow).await),
                in_one: None,
                second: None,
            };
            let whole = whole("500 Not asked", "").await;
            let (says, sounds) = mpsc::unbounded_channel();
            let (tells, mut told) = mpsc::unbounded_channel();
            let reads = read(live, &whole, sounds, |one| drop(tells.send(one)));
            let speaks = async {
                says.send(Sound::Speaks).unwrap();
                says.send(Sound::Heard(vec![9; 16_000])).unwrap();
                says.send(Sound::Heard(vec![0; 3_200])).unwrap();
                says.send(Sound::Pause {
                    since_us: 7,
                    spoke: 1.0,
                })
                .unwrap();
                while !matches!(told.recv().await.unwrap(), Told::Paused(..)) {}
                says.send(Sound::Speaks).unwrap();
                says.send(Sound::Heard(vec![9; 3_200])).unwrap();
                says.send(Sound::Another { spoke, words: None }).unwrap();
                loop {
                    match told.recv().await.unwrap() {
                        Told::Read(Read::Words(words), _) => return Some(words),
                        Told::Read(..) | Told::Whole(..) => return None,
                        _ => {}
                    }
                }
            };
            let (read, ended) = tokio::join!(speaks, reads);
            assert_eq!(read.as_deref(), words, "{spoke}");
            assert_eq!(
                ended.unwrap().0.len(),
                (spoke * 16_000.0) as usize,
                "theirs alone"
            );
        }
    }

    /// The one in one piece has all their words first, and hears a murmur behind them before the pieces' last words are here: it has them
    /// still, so they are told at this pause and not only at the end (1 Jan, 14 of 160 on a crowded machine).
    #[tokio::test]
    async fn a_murmur_behind_the_words_in_one_piece_takes_none_of_them_back() {
        const ALL: &str = "Get me ice cream.";
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (heard, mut murmured) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
            let mut samples = 0;
            // All they say is here before they pause, and the murmur once the pause goes on.
            for (after, settled, to, words) in [(1, true, 2.2, ALL), (38_401, false, 2.6, "Uh")] {
                while samples < after {
                    if let Message::Binary(sound) = socket.next().await.unwrap().unwrap() {
                        samples += sound.len() / 2;
                    }
                }
                let said = serde_json::json!({"type": "Results", "is_final": settled, "start": 0.0, "duration": to,
                    "channel": {"alternatives": [{"transcript": words}]}});
                socket.send(Message::text(said.to_string())).await.unwrap();
            }
            heard.send(()).unwrap();
            while socket.next().await.is_some() {}
        });
        let service = service(format!("ws://{address}/listen"));
        let live = Live {
            at_pauses: Some(live(&["Get me", "I scream."], Then::Slow).await),
            in_one: Some(Stream::open(&service).await.unwrap()),
            second: None,
        };
        let whole = whole("500 Not asked", "").await;
        let (says, sounds) = mpsc::unbounded_channel();
        let (tells, mut told) = mpsc::unbounded_channel();
        let reads = read(live, &whole, sounds, |one| drop(tells.send(one)));
        let speaks = async {
            for (since_us, spoke) in [(7, 1.0), (8, 2.2)] {
                says.send(Sound::Speaks).unwrap();
                says.send(Sound::Heard(vec![9; 16_000])).unwrap();
                says.send(Sound::Heard(vec![0; 3_200])).unwrap();
                says.send(Sound::Pause { since_us, spoke }).unwrap();
                if since_us == 8 {
                    says.send(Sound::Heard(vec![0; 1_600])).unwrap();
                    murmured.recv().await.unwrap();
                }
                while !matches!(told.recv().await.unwrap(), Told::Paused(..)) {}
            }
            let after = tokio::time::timeout(Duration::from_millis(500), told.recv()).await;
            drop(says);
            after.ok().flatten()
        };
        let (after, _) = tokio::join!(speaks, reads);
        assert_eq!(after, Some(Told::InOne(8, ALL.to_owned(), None)));
    }

    /// The one asked at the pauses broke off: the other has had all of the sound, and nobody reads the line whole.
    #[tokio::test]
    async fn the_other_reader_has_the_line_when_one_breaks_off() {
        let whole = whole("500 Not asked", "").await;
        let live = Live {
            at_pauses: None,
            in_one: Some(live(&["Hey Lamp, what time is it?"], Then::Stays).await),
            second: None,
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
        let reads = read(Some(live).into(), &whole, sounds, but_the_journal(&tells));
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

    /// Its words so far seem to be for the lamp: read whole from the pause on, as a called one. Once they don't, what is still out is let
    /// go and nobody waits for it, unless the line is called: before that or behind it, in the same pause.
    #[tokio::test]
    async fn a_line_that_seems_to_be_for_the_lamp_is_read_whole_for_as_long_as_it_does() {
        let pause = || Sound::Pause {
            since_us: 7,
            spoke: 1.0,
        };
        for (comes, is_read) in [
            (vec![Sound::Seems(true), pause()], true),
            (vec![pause(), Sound::Seems(true)], true),
            (vec![pause()], false),
            (
                vec![Sound::Seems(true), Sound::Seems(false), pause()],
                false,
            ),
            (
                vec![Sound::Seems(true), pause(), Sound::Seems(false)],
                false,
            ),
            (
                vec![
                    Sound::Seems(true),
                    pause(),
                    Sound::Seems(false),
                    Sound::Called,
                ],
                true,
            ),
            (vec![Sound::Called, pause(), Sound::Seems(false)], true),
        ] {
            let case = format!("{} sounds, read: {is_read}", comes.len());
            let whole = whole("200 OK", "What's this?").await;
            let live = live(&["what is", "not asked for"], Then::Stays).await;
            let (says, sounds) = mpsc::unbounded_channel();
            says.send(Sound::Heard(vec![9; 16_000])).unwrap();
            for sound in comes {
                says.send(sound).unwrap();
            }
            says.send(Sound::Over { spoke: 1.0 }).unwrap();
            let read = read(Some(live).into(), &whole, sounds, |_| {}).await;
            let (_, mut ahead) = read.expect("the line's sound");
            let ahead = ahead.join_next().await.map(|read| read.unwrap().0);
            let words = Read::Words("What's this?".into());
            assert_eq!(ahead, is_read.then_some(words), "{case}");
        }
    }

    /// The reading answers at once, the judge takes its word back later, and the line ends in that pause.
    #[tokio::test]
    async fn taken_back_after_the_reading_has_answered_nothing_goes_with_the_line() {
        let whole = whole("200 OK", "What's this?").await;
        let live = live(&["what is", "not asked for"], Then::Stays).await;
        let (says, sounds) = mpsc::unbounded_channel();
        says.send(Sound::Heard(vec![9; 16_000])).unwrap();
        says.send(Sound::Seems(true)).unwrap();
        says.send(Sound::Pause {
            since_us: 7,
            spoke: 1.0,
        })
        .unwrap();
        let later = async {
            tokio::time::sleep(Duration::from_millis(500)).await;
            says.send(Sound::Seems(false)).unwrap();
            says.send(Sound::Over { spoke: 1.0 }).unwrap();
        };
        let ((), read) = tokio::join!(later, read(Some(live).into(), &whole, sounds, |_| {}));
        let (_, mut ahead) = read.expect("the line's sound");
        let ahead = ahead.join_next().await.map(|read| read.unwrap().0);
        assert_eq!(ahead, None);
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

    /// The service for whole lines whose connection is kept after its first answer and then says nothing, as one does whose
    /// network is gone; it takes no new one. The first line is read before it is given.
    async fn kept() -> Whole {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/whole", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            // No new connection after this one.
            drop(listener);
            let (mut got, mut piece) = (0, [0; 65_536]);
            while got < 32_000 {
                got += socket.read(&mut piece).await.unwrap();
            }
            let body =
                r#"{"results":{"channels":[{"alternatives":[{"transcript":"Hey Lamp."}]}]}}"#;
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(answer.as_bytes()).await.unwrap();
            // It takes the next request and says nothing, as one does whose network is gone.
            while socket.read(&mut piece).await.unwrap_or(0) > 0 {}
        });
        let whole = Whole::new(&service(address)).unwrap();
        assert!(whole.read(&[0; 16_000]).await.unwrap().is_some());
        whole
    }

    /// The internet was cut while the connection of the line before was kept (E25 on Kai, 29 Dec: a called line of 3.6 s waited
    /// 10002 ms on it, and a stop came before its trouble line). A line whose live reading broke is read whole on a new
    /// connection, which fails at once where the network is gone.
    #[tokio::test]
    async fn a_line_whose_live_reading_broke_waits_on_no_kept_connection() {
        let whole = kept().await;
        let told = tokio::time::timeout(Duration::from_secs(3), line(None, &whole))
            .await
            .expect("the whole reading waited on the kept connection");
        assert_eq!(told.last(), Some(&Told::Whole(Read::Failed, None)));
    }

    /// RED at 191153951b: the same line, called by its name: its second reading begins at the pause it ends with, on the kept connection.
    #[tokio::test]
    async fn a_called_lines_second_reading_waits_on_no_kept_connection_either() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/whole", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            drop(listener);
            let (mut got, mut piece) = (0, [0; 65_536]);
            while got < 32_000 {
                got += socket.read(&mut piece).await.unwrap();
            }
            let body =
                r#"{"results":{"channels":[{"alternatives":[{"transcript":"Hey Lamp."}]}]}}"#;
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(answer.as_bytes()).await.unwrap();
            while socket.read(&mut piece).await.unwrap_or(0) > 0 {}
        });
        let whole = Whole::new(&service(address)).unwrap();
        assert!(whole.read(&[0; 16_000]).await.unwrap().is_some());
        let (to, sounds) = mpsc::unbounded_channel();
        for sound in [
            Sound::Heard(vec![0; 32_000]),
            Sound::Called,
            Sound::Pause {
                since_us: 1,
                spoke: 2.0,
            },
        ] {
            to.send(sound).unwrap();
        }
        let (tells, _told) = mpsc::unbounded_channel();
        let reads = read(None.into(), &whole, sounds, |one| drop(tells.send(one)));
        let over = async {
            tokio::time::sleep(Duration::from_millis(500)).await;
            to.send(Sound::Over { spoke: 2.0 }).unwrap();
        };
        let (read, ()) = tokio::join!(tokio::time::timeout(Duration::from_secs(3), reads), over);
        let (_, mut ahead) = read.expect("the first reading waited").unwrap();
        let began = std::time::Instant::now();
        let second = tokio::time::timeout(Duration::from_secs(12), ahead.join_next()).await;
        let took = began.elapsed();
        assert!(second.is_ok(), "the second reading is still waited for");
        assert!(
            took < Duration::from_secs(3),
            "the second reading waited {took:?} on the kept connection"
        );
    }

    /// What the reading begun at the pause had answered before the network went is kept. The live reading is up at the
    /// pause, so that reading rides the kept connection, and the line is over at once: it answers while the live reading
    /// waits for its last words, which never come, after the loop has stopped looking at it.
    #[tokio::test]
    async fn a_second_reading_that_answered_before_the_cut_is_kept() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/whole", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            drop(listener);
            let body =
                r#"{"results":{"channels":[{"alternatives":[{"transcript":"Hey Lamp."}]}]}}"#;
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            );
            let mut piece = [0; 65_536];
            // The one that opens the connection, then the one at the pause.
            for bytes in [32_000, 64_000] {
                let mut got = 0;
                while got < bytes {
                    got += socket.read(&mut piece).await.unwrap();
                }
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
            while socket.read(&mut piece).await.unwrap_or(0) > 0 {}
        });
        let whole = Whole::new(&service(address)).unwrap();
        assert!(whole.read(&[0; 16_000]).await.unwrap().is_some());
        let live = live(&[], Then::Hangs).await;
        let (to, sounds) = mpsc::unbounded_channel();
        for sound in [
            Sound::Heard(vec![0; 32_000]),
            Sound::Called,
            Sound::Pause {
                since_us: 1,
                spoke: 2.0,
            },
            Sound::Over { spoke: 2.0 },
        ] {
            to.send(sound).unwrap();
        }
        let (tells, mut told) = mpsc::unbounded_channel();
        let reads = read(Some(live).into(), &whole, sounds, |one| {
            drop(tells.send(one))
        });
        let read = tokio::time::timeout(Duration::from_secs(5), reads).await;
        let (_, mut ahead) = read.expect("the first reading waited").unwrap();
        // The line's own read went out on a new connection and failed, so the loop never saw the second one answer.
        let mut last = None;
        while let Ok(one) = told.try_recv() {
            assert!(!matches!(one, Told::Better(..)), "the loop saw it answer");
            last = Some(one);
        }
        assert_eq!(last, Some(Told::Whole(Read::Failed, None)));
        let second = ahead.join_next().await.expect("it was let go").unwrap();
        assert!(matches!(second.0, Read::Words(_)));
    }

    /// The net goes while they speak, and the live reading notices it only behind the pause: by then the second reading of the called line has begun,
    /// on the connection kept from before. Nobody may wait for that one either.
    #[tokio::test]
    async fn a_live_reading_that_breaks_behind_the_pause_leaves_no_second_one_waiting() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/whole", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            drop(listener);
            let (mut got, mut piece) = (0, [0; 65_536]);
            while got < 32_000 {
                got += socket.read(&mut piece).await.unwrap();
            }
            let body =
                r#"{"results":{"channels":[{"alternatives":[{"transcript":"Hey Lamp."}]}]}}"#;
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(answer.as_bytes()).await.unwrap();
            while socket.read(&mut piece).await.unwrap_or(0) > 0 {}
        });
        let whole = Whole::new(&service(address)).unwrap();
        assert!(whole.read(&[0; 16_000]).await.unwrap().is_some());
        let live = live(&[], Then::Hangs).await;
        let (to, sounds) = mpsc::unbounded_channel();
        for sound in [
            Sound::Heard(vec![9; 32_000]),
            Sound::Called,
            Sound::Pause {
                since_us: 1,
                spoke: 2.0,
            },
        ] {
            to.send(sound).unwrap();
        }
        let (tells, _told) = mpsc::unbounded_channel();
        let reads = read(Some(live).into(), &whole, sounds, |one| {
            drop(tells.send(one))
        });
        let over = async {
            tokio::time::sleep(Duration::from_millis(1_500)).await;
            to.send(Sound::Over { spoke: 2.0 }).unwrap();
        };
        let (read, ()) = tokio::join!(tokio::time::timeout(Duration::from_secs(8), reads), over);
        let (_, mut ahead) = read.expect("the first reading waited").unwrap();
        let second = tokio::time::timeout(Duration::from_secs(3), ahead.join_next()).await;
        assert!(second.is_ok(), "the second reading is still waited for");
    }

    /// The network went in the middle of the line: "Hey Lamp," was there, and is told as what it is.
    #[tokio::test]
    async fn words_from_before_it_broke_off_are_told_when_nobody_can_read_it() {
        let whole = whole("503 Busy", "").await;
        let told = line(Some(live(&["Hey Lamp,"], Then::Closes).await), &whole).await;
        let early = Told::Read(Read::Early("Hey Lamp,".into()), None);
        assert_eq!(told.last(), Some(&early), "{told:?}");
        let mut lines = crate::line::Lines::new("run".into());
        lines.began(
            1,
            pai_msgs::HeardBy::Nova,
            pai_msgs::OpenedBy::Person,
            false,
        );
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
}
