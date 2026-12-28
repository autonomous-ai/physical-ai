//! Whether the lamp's own words bring up once more what somebody has left open. The thinking wishes for the
//! same thing anew every few seconds and isn't told of its own words: it asked a stranger's name eight times in
//! six minutes, and 35 of its 77 remarks in an hour and a half were about one bag (#12964, #12992, 26 Dec). Told
//! how often it had asked, it still did 9 times of 30; and a line of its own for what it had made up its mind
//! about it never wrote.
//!
//! - **Asked here,** before they are said, the last of it beside [`crate::guest`]'s question: the
//!   model that words a remark and judges at once whether to say it says it.
//! - **In small questions,** each with one thing to judge. May somebody be hurt? At the same time, what is it
//!   about, and which line was about that too? Then, side by side, was that line about the thing it named,
//!   and did anybody take it up since? All in one question found 82 of 100 and silenced a new face's greeting 4 times
//!   in 5 (Bench M2). Asked for the same sentence, a bag with twenty questions in it was new each time. It names
//!   the thing first: picking the number alone it missed every second one. And the line is held to that name: that
//!   two lines are about the same thing it denied of two about one bag (#12992).
//! - **Of the wish, while it is being worded.** A talk has 3 s, its words take 1.3 of them, and after those two
//!   rounds came too late two times of three. Only what the words alone can tell waits for them, in one round: do
//!   they tell of a change, and are they about one of its lines too? Asked of the wish, "You watered the plant!"
//!   told of no change; and without the second look at the words it took an orange for a bag.
//! - **What it is held against:** its last lines, and every remark of its own while whoever is there now was there.
//!   In the last lines alone, answers among them, the bag was gone after five minutes: of 77 remarks 52 would have
//!   been said, even by a judge that is never wrong, 14 of them on the bag. With the remarks of the visit 26, and 4.
//! - **An answer is kept as long as the remark** it was to: what was heard right after each, till the next. In the
//!   last lines alone "Yes, I made it" was gone after ten minutes, and the bag stood there as left open.
//! - **What can be known isn't asked:** the lamp's own lines are those said while whoever is there now was there.
//!   With none of them there is nothing it can have brought up, and nobody is asked. Nor whether it was taken
//!   up, when nobody has said a word since.
//! - **The very same words are the same thing,** whoever is asked. Which line it was isn't asked then, of any line of the
//!   visit: held against its last line alone, one sentence in between was enough for a word-for-word repeat. One question
//!   decides, whether anything since is a reason to say them once more: "Welcome back!" is right at nine and at two. It is
//!   asked too where somebody may be hurt: a "yes" to that, of a bag, let every repeat out (#13006, 27 Dec).
//! - **Only a known repeat is reported as one.** An unanswered last check keeps the remark quiet for
//!   lack of an answer. Where somebody may be hurt it is asked as often as the lamp likes.
use crate::for_me::quoted;
use crate::model::{A_WORD, Ask, Piece};
use crate::{Mind, Own, Sayer, ago};
use pai_msgs::WorldHappened;
use serde::Deserialize;
use serde_json::Value;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

/// What is it about, and which of its lines was about that too, if any?
const SAME: &str = include_str!("same_again.md");
/// Was that line about the thing it named?
const THING: &str = include_str!("same_thing.md");
/// Does it tell that something about it has changed since?
const CHANGED: &str = include_str!("has_changed.md");
/// Did anybody take that one up since?
const TAKEN: &str = include_str!("taken_up.md");
/// Is there a reason to say the very same words once more?
const SAME_WORDS: &str = include_str!("same_words.md");
/// May somebody there be hurt?
const HURT: &str = include_str!("may_be_hurt.md");

/// A gap in presence says nothing about who comes back. Remember the last
/// company, not the room's occupancy clock. No words or names are kept here.
#[derive(Default)]
pub(crate) struct Company {
    people: Vec<Listener>,
    since_us: u64,
    heard_us: u64,
    observed_us: u64,
    // Previous known listeners whose new face may not have a name yet.
    earlier: Vec<(String, u64)>,
}

/// Whose earlier questions to keep. A continuing track is evidence for
/// keeping quiet, never an identity to give to memory or to the model.
struct Listener {
    who: Sayer,
    track: Option<String>,
    since_us: u64,
    /// Since when the world has them there, if it says so.
    there_us: Option<u64>,
}

impl Listener {
    fn continues(&self, next: &Self) -> bool {
        match (&self.who.person, &next.who.person) {
            (Some(a), Some(b)) => a == b,
            _ => {
                self.who.face_n.is_some() && self.who.face_n == next.who.face_n
                    || self.track.is_some() && self.track == next.track
            }
        }
    }
}

impl Listener {
    /// Since when they have heard what is said here, as `old` a look ago. The same face under another track is somebody the world
    /// had taken for another by the time alone, and no longer does, or has known again since: then its own word on it counts.
    fn heard_since(&self, old: &Self) -> u64 {
        self.there_us
            .filter(|_| self.was_taken_for_another(old))
            .unwrap_or(old.since_us)
    }

    fn was_taken_for_another(&self, old: &Self) -> bool {
        let named = self.who.person.is_some() && self.who.person == old.who.person;
        let another = self.track.is_some() && old.track.is_some() && self.track != old.track;
        another && !named
    }
}

impl Company {
    // While recognition is pending, keep the earlier lines but do not
    // show them to the judge for a possibly different person.
    fn keep_us(&self) -> u64 {
        self.earlier
            .iter()
            .fold(self.since_us, |at, (_, then)| at.min(*then))
    }

    fn last_speaker(&mut self, world: &Value) -> Option<Listener> {
        let mut speaker = None;
        for entry in world["happened"]["entries"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let Some(at) = entry["at_us"].as_u64() else {
                continue;
            };
            if at <= self.heard_us || at <= self.since_us {
                continue;
            }
            let Some(id) = entry["heard"]["person"]
                .as_str()
                .filter(|id| pai_msgs::known::is_person_id(id))
            else {
                continue;
            };
            self.heard_us = at;
            let who = Sayer {
                person: Some(id.into()),
                face_n: entry["face"]["n"].as_u64(),
                face: None,
            };
            speaker = Some(Listener {
                who,
                track: None,
                since_us: at,
                there_us: None,
            });
        }
        speaker
    }

    pub(crate) fn observe(&mut self, world: &Value, now_us: u64, forgot_us: u64) {
        if now_us < self.observed_us {
            return;
        }
        let last_look = self.observed_us;
        self.observed_us = now_us;
        if forgot_us > self.keep_us() {
            self.people.clear();
            self.earlier.clear();
            self.since_us = forgot_us;
        }
        let mut here = Vec::new();
        for one in world["people"].as_array().into_iter().flatten() {
            let who = Sayer::in_view(one);
            let track = one["track"]
                .as_str()
                .filter(|t| !t.is_empty())
                .map(str::to_owned);
            if who.face_n.is_none() && who.person.is_none() && track.is_none() {
                continue;
            }
            // An undated sighting gives no reason to discard the history.
            let there_us = one["here_s"].as_u64().map(|age| {
                let at = now_us.saturating_sub(age.saturating_mul(1_000_000));
                at.max(forgot_us)
            });
            let since_us = there_us.map_or(self.since_us, |at| at.max(last_look));
            here.push(Listener {
                who,
                track,
                since_us,
                there_us,
            });
        }
        if let Some(speaker) = self.last_speaker(world) {
            if let Some(seen) = here.iter_mut().find(|p| p.continues(&speaker)) {
                seen.who.person = speaker.who.person;
                seen.since_us = seen.since_us.min(speaker.since_us);
            } else {
                here.push(speaker);
            }
        }
        if here.is_empty() {
            return;
        }

        let mut unknown_arrived = false;
        for person in &mut here {
            if let Some(old) = self.people.iter().find(|old| old.continues(person)) {
                person.since_us = person.heard_since(old);
                if person.who.person.is_none() {
                    // A name they had only by that mistake stays with whose it is, who may come back.
                    if person.was_taken_for_another(old) {
                        unknown_arrived = true;
                    } else {
                        person.who.person.clone_from(&old.who.person);
                    }
                }
            } else if person.who.person.is_none() {
                unknown_arrived = true;
            }
            if let Some(id) = &person.who.person
                && let Some((_, then)) = self.earlier.iter().find(|(known, _)| known == id)
            {
                person.since_us = person.since_us.min(*then);
            }
        }
        if unknown_arrived {
            self.earlier = self
                .people
                .iter()
                .filter_map(|p| Some((p.who.person.clone()?, p.since_us)))
                .collect();
        }
        if here.iter().all(|p| p.who.person.is_some()) {
            self.earlier.clear();
        }
        // Ana can still hear a repeat when Ben joins. When Ana leaves,
        // only what Ben was there for counts.
        if let Some(at) = here.iter().map(|p| p.since_us).min() {
            self.since_us = at;
        }
        self.people = here;
    }
}

/// What the lamp may be about to bring up again.
pub(crate) struct Before {
    /// Its own lines, oldest first, that whoever is there now was there for.
    its: Vec<Own>,
    /// What was heard right after each thing it brought up by itself ([`crate::Senses::own_remarks`]).
    next: Vec<Own>,
    /// All that was said lately, as the wording is told it, and what that was made of.
    lately: String,
    own: Vec<Own>,
    now: Sayer,
    world: Option<Value>,
}

/// The earlier remark a new one is about, and what became of it, as it was judged ([`Mind::left_open`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    /// The voice's ask that carried it.
    pub ask: String,
    /// Whether anybody took it up since, where that is known.
    pub taken_up: Option<bool>,
}

/// What the final words of a remark are, beside the earlier one its wish was about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Words {
    /// The same once more: they stay unsaid.
    Again,
    /// To be said: something has changed, or that one wasn't left open.
    New,
    /// Nobody could tell in time, and nothing says that they are news: they stay unsaid.
    Unknown,
    /// To be said, and about something else than the wish was.
    Another,
}

/// A positive answer about danger clears both the repeat and conversation checks.
#[derive(Debug)]
pub(crate) struct Warning;

/// Once we know which earlier line and have the draft, the last two
/// questions can start even while the middle two are being answered.
struct Comparison {
    same: mpsc::Receiver<Piece>,
    changed: mpsc::Receiver<Piece>,
}

/// Two independent reasons to check the final words of a remark.
pub(crate) struct Open {
    /// The one it is about, open or not. For who hears of the decision: nothing here goes by it.
    about: Option<About>,
    /// The last complete line when nothing has been heard or happened since.
    exact: Option<String>,
    /// Nobody could tell whether it was said before or taken up, and it is no danger: it waits.
    unknown: bool,
    /// A subject judged left open, with the lines as the questions have them.
    subject: Option<(Own, String, usize)>,
    early: Option<Comparison>,
    /// Somebody may be hurt: it is said, unless it said just that already.
    pub(crate) danger: bool,
    /// What it is held against.
    before: Before,
}

impl Open {
    /// The last time it said just these words. Somebody may have talked into them: it has brought that up all the same.
    fn said_before(&self, words: &str) -> Option<&Own> {
        let bare = bare(words);
        let mut its = self.before.its.iter().rev();
        its.find(|line| {
            let whole = format!("{} {}", line.text, line.unheard);
            !bare.is_empty() && self::bare(&whole) == bare
        })
    }

    /// The earlier remark that one of these words is about.
    pub(crate) fn about(&self, words: &str) -> Option<About> {
        let same = self.said_before(words).and_then(|line| line.of.last());
        let known = self
            .about
            .as_ref()
            .filter(|about| same.is_none_or(|ask| *ask == about.ask));
        known.cloned().or_else(|| {
            same.map(|ask| About {
                ask: ask.clone(),
                taken_up: None,
            })
        })
    }
}

/// What [`Mind::judged`] says of a wish, as [`Open`] has it.
#[derive(Default)]
struct Judged {
    about: Option<About>,
    exact: Option<String>,
    unknown: bool,
    subject: Option<(Own, String, usize)>,
    early: Option<Comparison>,
}

/// Words as they sound: without how they are written.
fn bare(words: &str) -> Vec<String> {
    (words.split(|c: char| !c.is_alphanumeric()))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// By the lamp's last lines, `own`, what it brought up by itself, `remarks`, and who `world` has there `now`.
/// None when it has said nothing to them.
pub(crate) fn before(
    own: &[Own],
    remarks: &[Own],
    now: &Sayer,
    lately: &str,
    world: Option<&Value>,
    together: Duration,
) -> Option<Before> {
    // A remark is among the last lines too: once, by the ask it was said for.
    let older = |remark: &&Own| {
        !own.iter()
            .any(|own| !own.of.is_empty() && own.of == remark.of)
    };
    let next = remarks
        .iter()
        .filter(|line| line.theirs && line.ago <= together)
        .cloned()
        .collect();
    let mut its: Vec<Own> = (remarks.iter().filter(older).chain(own))
        .filter(|own| own.lamps() && !own.text.trim().is_empty())
        .filter(|line| line.ago <= together)
        .cloned()
        .collect();
    its.sort_by_key(|own| std::cmp::Reverse(own.ago));
    (!its.is_empty()).then(|| Before {
        its,
        next,
        lately: lately.trim().to_owned(),
        own: own.to_vec(),
        now: now.clone(),
        world: world.cloned(),
    })
}

impl Before {
    /// What was heard right after `line`, until the lamp's next remark, but for what `since` tells already: their
    /// answer is gone from the last lines ten minutes later, and the remark isn't.
    fn right_after(&self, line: &Own, since: &str) -> String {
        let later = self.its.iter().map(|own| own.ago);
        let later = later
            .filter(|ago| *ago < line.ago)
            .max()
            .unwrap_or_default();
        let next = self.next.iter();
        let next = next.filter(|own| own.ago < line.ago && own.ago > later);
        next.map(|own| (own.ago, quoted(&own.text)))
            .filter(|(_, words)| !since.contains(words.as_str()))
            .map(|(when, words)| format!("- {}, somebody said: {words}\n", ago(when)))
            .collect()
    }

    /// Whether anybody has said a word less than `since` ago that may have been for the lamp: by whose each kept
    /// line is, and by what the room heard and this program's own last word on it. What was for somebody else
    /// takes up nothing. Never by how a line reads.
    fn said_since(&self, since: Duration) -> bool {
        let theirs = (self.own.iter()).any(|own| own.theirs && own.ago < since);
        let happened = self.world.as_ref().and_then(|world| world.get("happened"));
        let happened = happened.and_then(|list| WorldHappened::deserialize(list).ok());
        let from_us = u64::try_from(since.as_micros())
            .map_or(0, |since| crate::clock::now_us().saturating_sub(since));
        theirs
            || happened.is_some_and(|list| {
                let mut heard = (list.entries.iter()).filter(|entry| entry.heard.is_some());
                heard.any(|line| line.at_us > from_us && list.to_the_lamp(line) != Some(false))
            })
    }
}

/// Its own lines as the question has them, each with its number.
fn numbered(its: &[Own]) -> String {
    let line =
        |(at, own): (usize, &Own)| format!("{}. {}: {}", at + 1, ago(own.ago), quoted(&own.text));
    let lines: Vec<String> = its.iter().enumerate().map(line).collect();
    lines.join("\n")
}

/// What it is about to say, beside its own lines, `its`.
fn same_of(its: &str, words: &str) -> String {
    format!("It has said:\n{its}\nIt is about to say: {}", quoted(words))
}

/// The first word or number of an answer.
fn first(text: &str) -> Option<String> {
    let mut words = text.split(|c: char| !c.is_alphanumeric());
    words.find(|word| !word.is_empty()).map(str::to_lowercase)
}

/// The thing and the line's number in "the bag: 12": none in "the bag: no".
fn which(answer: &str) -> Option<(&str, usize)> {
    let (thing, line) = answer.rsplit_once(':')?;
    Some((thing.trim(), first(line)?.parse().ok()?))
}

impl Mind {
    /// Keep the same boundary for long-held remarks and the recent lines
    /// that may contain a second copy of them.
    pub(crate) async fn remarks(&self) -> (Vec<Own>, Duration) {
        let (keep_us, company_us) = self
            .company
            .lock()
            .map_or((0, 0), |company| (company.keep_us(), company.since_us));
        let together = if company_us == 0 {
            Duration::MAX
        } else {
            Duration::from_micros(crate::clock::now_us().saturating_sub(company_us))
        };
        let senses = self.senses.clone();
        let remarks = tokio::task::spawn_blocking(move || senses.own_remarks(keep_us)).await;
        let mut remarks = remarks.unwrap_or_default();
        for remark in &mut remarks {
            if let Some(secret) = self.untold(&remark.of) {
                remark.text = secret.told().to_owned();
            }
        }
        (remarks, together)
    }

    /// The wish is known before the words are. Only a clear yes makes it a
    /// warning, including when this is the lamp's first remark in the room.
    pub(crate) async fn may_be_hurt(
        &self,
        lately: &str,
        wish: &str,
        until: Instant,
    ) -> Result<Option<String>, Warning> {
        let hurt = format!(
            "Said:\n{}\nThe lamp is about to say: {}",
            lately.trim(),
            quoted(wish)
        );
        let answer = self.small_word(HURT, hurt, until).await;
        if answer.as_deref() == Some("yes") {
            eprintln!("pai-mind: somebody may be hurt, so the warning need not wait");
            return Err(Warning);
        }
        Ok(answer)
    }

    /// Keep the last uninterrupted line even if no question about the wish is
    /// answered. A clear indication that somebody may be hurt overrides both checks.
    pub(crate) async fn left_open(
        &self,
        before: Before,
        draft: oneshot::Receiver<String>,
        wish: &str,
        until: Instant,
    ) -> Open {
        let (judged, danger) = match self.judged(&before, draft, wish, until).await {
            Ok(judged) => (judged, false),
            Err(Warning) => (Judged::default(), true),
        };
        Open {
            about: judged.about,
            exact: judged.exact,
            unknown: judged.unknown,
            subject: judged.subject,
            early: judged.early,
            danger,
            before,
        }
    }

    /// What the wish alone tells, where nobody may be hurt.
    async fn judged(
        &self,
        before: &Before,
        draft: oneshot::Receiver<String>,
        wish: &str,
        until: Instant,
    ) -> Result<Judged, Warning> {
        let world = before.world.as_ref();
        let exact = before.its.last().filter(|line| {
            !line.cut
                && !before.next.iter().any(|other| other.ago < line.ago)
                && !before.said_since(line.ago)
                && self
                    .lately_since(&before.own, &before.now, world, line.ago, &[])
                    .is_empty()
        });
        let mut check = Judged {
            exact: exact.map(|line| line.text.clone()),
            ..Judged::default()
        };
        let its = numbered(&before.its);
        // Danger depends only on the wish and the room. Give it the whole
        // first round even if the subject is unknown or never comes back.
        let subject = async {
            let Some(same) = self.small_answer(SAME, same_of(&its, wish), until).await else {
                return Err(());
            };
            let named = which(&same)
                .and_then(|(thing, n)| Some((thing, before.its.get(n.checked_sub(1)?)?)));
            let Some((thing, line)) = named else {
                // Without its words: a no, or an answer that names none of them, which reads as one.
                let said = same.rsplit_once(':').and_then(|(_, word)| first(word));
                eprintln!(
                    "pai-mind: what it wishes to bring up is about none of the {} things it said to them: {}",
                    before.its.len(),
                    match said.as_deref() {
                        Some("no") => "no",
                        _ => "the answer names no line of them",
                    }
                );
                return Ok(None);
            };
            let since = self.lately_since(&before.own, &before.now, world, line.ago, &[]);
            let next = before.right_after(line, &since);
            let silent = next.is_empty() && !before.said_since(line.ago);
            let taken = async {
                // Its own words are no answer to it.
                if silent {
                    return Some("no".to_owned());
                }
                let said = format!("The lamp said, {}: {}", ago(line.ago), quoted(&line.text));
                let taken = format!("{said}\nSaid since:\n{next}{}", since.trim());
                self.small_word(TAKEN, taken, until).await
            };
            let about = format!("The thing: {thing}\nThe lamp said: {}", quoted(&line.text));
            let judged = async { tokio::join!(taken, self.small_word(THING, about, until)) };
            tokio::pin!(judged);
            let (taken, about) = tokio::select! {
                biased;
                ready = &mut judged => ready,
                Ok(words) = draft => {
                    if check.exact.as_ref() != Some(&words) {
                        check.early = Some(self.compare(line, &its, &words));
                    }
                    judged.await
                }
            };
            Ok(Some((line, taken, about)))
        };
        // On a clear yes, let the words through without waiting for the subject.
        let danger = self.may_be_hurt(&before.lately, wish, until);
        let (matched, hurt) = tokio::try_join!(async { Ok(subject.await) }, danger)?;
        // A remark waits where nobody could tell, and a warning goes out. Without a word on "hurt?" it may be one, unless it
        // is known to be said already and left open: the first warning of a thing always goes.
        let waits = hurt.as_deref() == Some("no");
        let (line, taken, about) = match matched {
            Ok(Some(matched)) => matched,
            Ok(None) => return Ok(check),
            Err(()) => {
                check.unknown = waits;
                return Ok(check);
            }
        };
        let is = |word: &Option<String>, what: &str| word.as_deref() == Some(what);
        let open = is(&about, "yes") && is(&taken, "no");
        let clear = is(&about, "no") || is(&taken, "yes");
        check.unknown = waits && !open && !clear;
        eprintln!(
            "pai-mind: it wishes to bring up what it said {}: about the same thing: {about:?}, taken up since: {taken:?}, somebody may be hurt: {hurt:?}",
            ago(line.ago),
        );
        if about.as_deref() == Some("yes") {
            check.about = line.of.last().map(|ask| About {
                ask: ask.clone(),
                taken_up: match taken.as_deref() {
                    Some("yes") => Some(true),
                    Some("no") => Some(false),
                    _ => None,
                },
            });
        }
        check.subject = open.then(|| (line.clone(), its, before.its.len()));
        Ok(check)
    }

    fn compare(&self, line: &Own, its: &str, words: &str) -> Comparison {
        let changed = format!(
            "The lamp said, {}: {}\nIt is about to say: {}",
            ago(line.ago),
            quoted(&line.text),
            quoted(words)
        );
        Comparison {
            same: self.small_ask(SAME, same_of(its, words)),
            changed: self.small_ask(CHANGED, changed),
        }
    }

    /// Use a comparison only when this subject was actually left open.
    /// An exact repeat still needs no further question.
    pub(crate) async fn words_are(&self, open: &mut Open, words: &str, by: Instant) -> Words {
        if open.exact.as_deref() == Some(words) && !open.danger {
            return Words::Again;
        }
        if let Some(line) = open.said_before(words) {
            return self.once_more(open, line, words, by).await;
        }
        if open.danger {
            return Words::New;
        }
        let Some((line, its, count)) = &open.subject else {
            if open.unknown {
                return Words::Unknown;
            }
            return Words::New;
        };
        let comparison = open
            .early
            .take()
            .unwrap_or_else(|| self.compare(line, its, words));
        let subject = async {
            let same = Self::small_reply(comparison.same, by).await;
            let answer = same.as_deref().and_then(|s| s.rsplit_once(':'));
            let word = answer.and_then(|(_, word)| first(word));
            if word.as_deref() == Some("no") {
                return Err(Words::Another);
            }
            let n = word.and_then(|s| s.parse::<usize>().ok());
            Ok(n.filter(|n| (1..=*count).contains(n)))
        };
        let change = async {
            let answer = Self::small_reply(comparison.changed, by).await;
            match answer.as_deref().and_then(first).as_deref() {
                Some("yes") => Err(Words::New),
                Some("no") => Ok(Some(())),
                _ => Ok(None),
            }
        };
        // Either piece of news ends the wait. A repeat needs both answers.
        let are = match tokio::try_join!(biased; subject, change) {
            Err(news) => news,
            Ok((Some(_), Some(()))) => Words::Again,
            _ => Words::Unknown,
        };
        eprintln!(
            "pai-mind: it has brought this up before, {}: {}",
            ago(line.ago),
            match are {
                Words::Again => "its words are left unsaid",
                Words::New => "its words are said",
                Words::Another => "its words are about something else, and said",
                Words::Unknown => "no conclusive answer about the final words, kept quiet",
            }
        );
        are
    }

    /// The very same words as `line`: said only for a reason since. Without an answer they wait, and a warning goes out.
    async fn once_more(&self, open: &Open, line: &Own, words: &str, by: Instant) -> Words {
        let before = &open.before;
        let since = self.lately_since(
            &before.own,
            &before.now,
            before.world.as_ref(),
            line.ago,
            &[],
        );
        let next = before.right_after(line, &since);
        let since = match format!("{next}{}", since.trim()) {
            none if none.is_empty() => "- nothing".to_owned(),
            since => since,
        };
        let (when, words) = (ago(line.ago), quoted(words));
        let cut = match line.cut {
            true => format!(" They heard only {} of it.", quoted(&line.text)),
            false => String::new(),
        };
        let asked = format!(
            "The lamp said, {when}: {words}{cut}\nSince then:\n{since}\nIt is about to say again: {words}"
        );
        let reason = self.small_word(SAME_WORDS, asked, by).await;
        let are = match reason.as_deref() {
            Some("yes") => Words::New,
            Some("no") => Words::Again,
            _ if open.danger => Words::New,
            _ => Words::Unknown,
        };
        eprintln!(
            "pai-mind: it said just these words {when}: a reason to say them once more: {reason:?}, {are:?}"
        );
        are
    }

    /// The model's one word to a small question, or none by `until`.
    async fn small_word(&self, question: &str, asked: String, until: Instant) -> Option<String> {
        first(&self.small_answer(question, asked, until).await?)
    }

    /// The model's answer to a small question, or none by `until`.
    async fn small_answer(&self, question: &str, asked: String, until: Instant) -> Option<String> {
        Self::small_reply(self.small_ask(question, asked), until).await
    }

    fn small_ask(&self, question: &str, asked: String) -> mpsc::Receiver<Piece> {
        let ask = Ask::line(question.trim_end(), &asked, Vec::new())
            .of("a small one before its own words", A_WORD);
        self.model.ask(ask)
    }

    async fn small_reply(mut pieces: mpsc::Receiver<Piece>, until: Instant) -> Option<String> {
        let whole = async {
            let mut text = String::new();
            while let Some(piece) = pieces.recv().await {
                match piece {
                    Piece::Text(more) => text.push_str(&more),
                    Piece::Done => return Some(text).filter(|text| !text.trim().is_empty()),
                    _ => return None,
                }
            }
            None
        };
        let word = tokio::time::timeout_at(until.into(), whole).await.ok();
        if word.as_ref().is_none_or(Option::is_none) {
            eprintln!("pai-mind: whether it brought this up before isn't known");
        }
        word.flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sayer;
    use serde_json::json;

    const ANA: &str = "p-0123456789abcdef";
    const BEN: &str = "p-0123456789abcdee";
    const S: u64 = 1_000_000;

    #[test]
    fn a_voice_is_not_somebody_new_each_time_the_room_went_quiet() {
        let mut company = Company::default();
        for visit in 1..=16 {
            let at = visit * 360 * S;
            let unseen = json!({"here":{"someone":true,"since_us":at,"heard_us":at},
                "happened":{"entries":[{"at_us":at,"heard":{"unseen":true}}]}});
            company.observe(&unseen, at, 0);
            assert_eq!(company.since_us, 0);
            company.observe(&json!({"here":{"someone":false}}), at + 90 * S, 0);
        }
        let heard = |person: &str, at: u64| json!({"happened":{"entries":[{"at_us":at,"heard":{"person":person}}]}});
        let at = 6000 * S;
        company.observe(&heard(ANA, at), at, 0);
        company.observe(&json!({}), at + S, 0);
        company.observe(&heard(ANA, at + 100 * S), at + 101 * S, 0);
        assert_eq!(company.since_us, at);
        company.observe(&heard(BEN, at + 200 * S), at + 201 * S, 0);
        assert_eq!(company.since_us, at + 200 * S);
        company.observe(&heard(ANA, at + 100 * S), at + 202 * S, 0);
        assert_eq!(company.since_us, at + 200 * S, "an old event is no arrival");
    }

    #[test]
    fn somebody_in_view_does_not_make_an_unseen_speaker_new_each_time() {
        let mut company = Company::default();
        for at in [10 * S, 100 * S, 500 * S] {
            let room = json!({
                "people":[{"face":{"n":3},"person":ANA,"here_s":at/S}],
                "happened":{"entries":[{"at_us":at,"heard":{"person":BEN}}]},
            });
            company.observe(&room, at, 0);
            assert_eq!(
                company.since_us, 0,
                "the other listener was here from the start"
            );
        }
    }

    #[test]
    fn a_stranger_turns_away_and_the_track_goes_on_with_a_new_face_number() {
        let mut company = Company::default();
        let one = |n, t: &str, age| json!({"people":[{"face":{"n":n},"track":t,"here_s":age}]});
        company.observe(&one(1, "f1", 10), 20 * S, 0);
        company.observe(&json!({"people":[]}), 30 * S, 0);
        company.observe(&one(2, "f1", 22), 32 * S, 0);
        assert_eq!(company.since_us, 10 * S);
        company.observe(&one(3, "f3", 1), 100 * S, 0);
        assert_eq!(company.since_us, 99 * S);
    }

    /// Somebody leaves, and a second later another comes. By the time alone the world takes them for the one who left, for some
    /// seconds, and then takes it back: from then on only what was said since they came is told already.
    #[test]
    fn who_was_taken_for_the_one_who_left_has_heard_nothing_from_before_they_came() {
        let one =
            |n: u64, t: &str, age: u64| json!({"people":[{"face":{"n":n},"track":t,"here_s":age}]});
        let mut company = Company::default();
        company.observe(&one(1, "f1", 0), 10 * S, 0);
        company.observe(&one(1, "f1", 90), 100 * S, 0);
        company.observe(&json!({"people":[]}), 101 * S, 0);
        for at in 102..108 {
            company.observe(&one(2, "f1", at - 10), at * S, 0);
            assert_eq!(company.since_us, 10 * S, "it may be them, back");
        }
        company.observe(&one(2, "f2", 6), 108 * S, 0);
        assert_eq!(company.since_us, 102 * S);
        // And the other way: a print says that the new one is who was here before.
        company.observe(&json!({"people":[]}), 110 * S, 0);
        company.observe(&one(3, "f3", 0), 120 * S, 0);
        assert_eq!(company.since_us, 120 * S);
        company.observe(&one(3, "f2", 19), 121 * S, 0);
        assert_eq!(company.since_us, 102 * S);
        // Whoever is known by name has heard all since they were first here, also once the world gives them their old track.
        let ana = |n: u64, t: &str, age: u64| {
            let mut room = one(n, t, age);
            room["people"][0]["person"] = json!(ANA);
            room
        };
        let mut company = Company::default();
        company.observe(&ana(1, "f1", 0), 10 * S, 0);
        company.observe(&json!({"people":[]}), 20 * S, 0);
        for (at, track) in [(900, "f2"), (901, "f1")] {
            company.observe(&ana(2, track, at - 900), at * S, 0);
            assert_eq!(company.since_us, 10 * S, "{track}");
        }
    }

    /// Ana leaves, and somebody the lamp doesn't know is taken for her for some seconds. Her name isn't theirs once the world has
    /// taken that back, and when she is there again she has heard all she had heard before.
    #[test]
    fn who_was_taken_for_ana_doesnt_keep_her_name_from_her() {
        let ana = |age: u64| json!({"face":{"n":1},"track":"f1","here_s":age,"person":ANA});
        let other = |t: &str, age: u64| json!({"face":{"n":2},"track":t,"here_s":age});
        let mut company = Company::default();
        company.observe(&json!({"people":[ana(0)]}), 10 * S, 0);
        company.observe(&json!({"people":[ana(90)]}), 100 * S, 0);
        company.observe(&json!({"people":[]}), 101 * S, 0);
        company.observe(&json!({"people":[other("f1", 92)]}), 102 * S, 0);
        company.observe(&json!({"people":[other("f2", 6)]}), 108 * S, 0);
        company.observe(&json!({"people":[ana(0), other("f2", 12)]}), 114 * S, 0);
        assert_eq!(company.since_us, 10 * S, "she can still hear a repeat");
    }

    #[test]
    fn the_eyes_recognize_somebody_back_from_coffee_after_the_first_look() {
        let face = |n, person: Option<&str>| json!({"people":[{"face":{"n":n},"person":person,"here_s":0}]});
        for (who, forget, since) in [(ANA, 0, 10), (BEN, 0, 60), (ANA, 61, 62)] {
            let mut company = Company::default();
            company.observe(&face(1, Some(ANA)), 10 * S, 0);
            company.observe(&json!({"people":[]}), 30 * S, 0);
            company.observe(&face(2, None), 60 * S, 0);
            assert_eq!(company.since_us, 60 * S, "a new face gets its hello");
            assert_eq!(company.keep_us(), 10 * S, "the question is still held");
            company.observe(&face(2, Some(who)), 62 * S, forget * S);
            assert_eq!(company.since_us, since * S);
            assert_eq!(company.keep_us(), since * S);
        }
    }

    #[test]
    fn a_new_face_still_gets_its_hello_and_a_known_one_keeps_its_question() {
        let mut company = Company::default();
        let face =
            |n, person: Option<&str>, age| json!({"face":{"n":n},"person":person,"here_s":age});
        let one = |who: Value| json!({"people":[who]});
        company.observe(&one(face(1, Some(ANA), 10)), 20 * S, 0);
        company.observe(&json!({"people":[]}), 120 * S, 0);
        company.observe(&one(face(2, Some(ANA), 0)), 900 * S, 0);
        company.observe(&one(face(2, None, 2)), 902 * S, 0);
        assert_eq!(company.since_us, 10 * S);
        let two = json!({"people":[face(2,Some(ANA),5),face(3,None,1)]});
        company.observe(&two, 905 * S, 0);
        assert_eq!(
            company.since_us,
            10 * S,
            "Ana can still hear it when Ben joins"
        );
        company.observe(&one(face(3, Some(BEN), 2)), 906 * S, 0);
        assert_eq!(company.since_us, 904 * S, "recognition came later");
        company.observe(&one(face(4, None, 90)), 907 * S, 0);
        assert_eq!(company.since_us, 906 * S, "a new face in a held seat");
        company.observe(&json!({}), 908 * S, 907 * S);
        assert!(company.people.is_empty());
        assert_eq!(company.since_us, 907 * S);
    }

    /// What it brought up by itself is held against it for the whole visit, once, though its last lines are others.
    #[test]
    fn a_remark_of_an_hour_ago_is_among_its_lines_for_whoever_heard_it() {
        let line = |s: u64, text: &str, of: &str| Own {
            ago: Duration::from_secs(s),
            theirs: false,
            by: Sayer::default(),
            text: text.into(),
            cut: false,
            as_is: false,
            of: vec![of.to_owned()],
            unheard: String::new(),
        };
        let own = [
            line(120, "Ten past three.", "d-9"),
            line(60, "Is it raining?", "d-10"),
        ];
        let remarks = [
            line(3_000, "A red bag!", "d-1"),
            line(60, "Is it raining?", "d-10"),
        ];
        let its = |here_s: u64| {
            // Someone just spoke again out of sight. Neither the answers nor
            // the older remarks are limited to the most recent presence.
            let world =
                json!({"here":{"someone":true,"since_us":3599*S}, "people": [{"here_s": 1}]});
            let before = before(
                &own,
                &remarks,
                &Sayer::default(),
                "",
                Some(&world),
                Duration::from_secs(here_s),
            )
            .unwrap();
            before
                .its
                .iter()
                .map(|own| own.text.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            its(3_600),
            ["A red bag!", "Ten past three.", "Is it raining?"]
        );
        assert_eq!(
            its(600),
            ["Ten past three.", "Is it raining?"],
            "they came since"
        );
    }

    /// A call beside it takes up nothing: what is known to be for somebody else is no answer, by the last word on
    /// it. What isn't settled yet may be one.
    #[test]
    fn words_for_somebody_else_take_nothing_up() {
        let now_us = crate::clock::now_us();
        let for_it = |called: &Value, stop: bool| json!(called["open"] == true || stop);
        let told = |called: Value, judged: Option<Value>, stop: bool| {
            let mut entries = vec![
                json!({"n": 1, "kind": "heard", "at_us": now_us, "since_us": now_us,
                "ref": "l-1", "heard": {"words": "The blue folder.", "faced": false}}),
            ];
            if !called.is_null() {
                entries[0]["to_the_lamp"] = for_it(&called, stop);
                entries[0]["heard"]["called"] = called;
            }
            entries.extend(judged.map(|judged| {
                json!({"n": 2, "kind": "judged", "at_us": now_us, "since_us": now_us,
                    "ref": "l-1", "to_the_lamp": for_it(&judged, stop), "judged": judged})
            }));
            let before = Before {
                its: Vec::new(),
                next: Vec::new(),
                lately: String::new(),
                own: Vec::new(),
                now: Sayer::default(),
                world: Some(json!({"happened": {"n": 2, "entries": entries}})),
            };
            assert!(
                WorldHappened::deserialize(&before.world.as_ref().unwrap()["happened"]).is_ok()
            );
            before.said_since(Duration::from_secs(60))
        };
        let since = |called, judged| told(called, judged, false);
        let (closed, open) = (json!({"open": false}), json!({"open": true, "why": "name"}));
        // A stop is a word to it, though it opens nothing.
        assert!(told(closed.clone(), None, true));
        assert!(told(Value::Null, Some(closed.clone()), true));
        assert!(since(Value::Null, None), "not known yet");
        assert!(!since(closed.clone(), None));
        assert!(!since(Value::Null, Some(closed.clone())));
        assert!(since(closed.clone(), Some(open.clone())));
        assert!(!since(open, Some(closed)));
    }

    /// Its own lines count for whoever heard them: not those from before they came, nor another's.
    #[test]
    fn it_has_said_nothing_to_somebody_who_has_just_come() {
        let line = |s: u64, text: &str, theirs: bool| Own {
            ago: Duration::from_secs(s),
            theirs,
            by: Sayer::default(),
            text: text.into(),
            cut: false,
            as_is: false,
            of: Vec::new(),
            unheard: String::new(),
        };
        let own = [
            line(240, "Ooh, a red bag!", false),
            line(180, "What time is it?", true),
            line(170, "Ten.", false),
            line(20, "", false),
        ];
        let now = Sayer::default();
        let its = |world: Value| {
            let mut company = Company::default();
            let now_us = 1_000_000_000;
            company.observe(&world, now_us, 0);
            let before = before(
                &own,
                &[],
                &now,
                "",
                Some(&world),
                Duration::from_micros(now_us - company.since_us),
            )?;
            Some(numbered(&before.its))
        };
        let here = |s: &[u64]| {
            let people: Vec<Value> = s
                .iter()
                .enumerate()
                .map(|(n, s)| json!({"here_s": s, "face":{"n":n+1}}))
                .collect();
            its(json!({"people": people}))
        };
        let all = Some("1. 4 min ago: \"Ooh, a red bag!\"\n2. 2 min ago: \"Ten.\"".to_owned());
        assert_eq!(here(&[600]), all);
        assert_eq!(here(&[30, 600]), all, "one of them was there");
        assert_eq!(here(&[200]), Some("1. 2 min ago: \"Ten.\"".to_owned()));
        assert_eq!(here(&[30]), None);
        assert_eq!(its(json!({})), all, "nobody it sees");
        assert!(before(&own[1..2], &[], &now, "", None, Duration::MAX).is_none());
    }
}
