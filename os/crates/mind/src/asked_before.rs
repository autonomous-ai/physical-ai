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
//! - **An answer is mostly the end of it.** "Are you okay?", "I'm fine.", "Okay. Good.", and nine seconds later "You look really
//!   tired" (the test lamp, 30 Dec, #13270): taken up counted as leave to say it again, and a small worry went out as a warning
//!   does. So where they took it up, its words are held against their answer: have they answered just that? What follows from
//!   what they said is said, and so is a remark that nobody could tell in time.
//! - **Only a known repeat is reported as one.** An unanswered last check keeps the remark quiet for
//!   lack of an answer. Where somebody may be hurt, and it can't wait or is a danger by itself, it is asked as often as the lamp
//!   likes.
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
/// They took it up: have they answered just what it is about to say?
const SETTLED: &str = include_str!("settled.md");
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
    // Who left while somebody nobody knows is here: that face may turn out to be them. Of the unnamed only who left last.
    earlier: Vec<Listener>,
}

/// Whose earlier questions to keep. A continuing track is evidence for
/// keeping quiet, never an identity to give to memory or to the model.
struct Listener {
    /// Under a name only once their own face or voice had it.
    who: Sayer,
    track: Option<String>,
    /// Since when this very face has been here, whoever it is.
    own_us: u64,
    /// Whom they are taken for, as they have that one's track: their name, if it was known, and since when they had heard. Only for
    /// as long as they have it: the world gives it to whoever comes next, by the time alone, and can take it back.
    taken_for: Option<(Option<String>, u64)>,
    /// Since when whoever has their name has heard it: never by a guess, or it would outlast that.
    named_us: u64,
    /// Since when they have heard what the lamp says, by all of that.
    since_us: u64,
}

impl Listener {
    /// One very face, by its number, which no other gets.
    fn is_face(&self, other: &Self) -> bool {
        match (self.who.face_n, other.who.face_n) {
            (Some(one), Some(two)) => one == two,
            _ => self.has_track_of(other),
        }
    }

    fn has_track_of(&self, other: &Self) -> bool {
        self.track.is_some() && self.track == other.track
    }

    /// Whose its track is, and since when they had heard: whoever has it by a guess hands on nothing of their own.
    fn of_its_track(&self) -> (Option<String>, u64) {
        let own = || (self.who.person.clone(), self.since_us);
        self.taken_for.clone().unwrap_or_else(own)
    }

    fn is_named_as(&self, other: &Self) -> bool {
        self.who.person.is_some() && self.who.person == other.who.person
    }

    fn is(&self, other: &Self) -> bool {
        let unnamed = self.who.person.is_none() || other.who.person.is_none();
        self.is_named_as(other) || unnamed && self.is_face(other)
    }
}

impl Company {
    // While recognition is pending, keep the earlier lines but do not
    // show them to the judge for a possibly different person.
    fn keep_us(&self) -> u64 {
        self.earlier
            .iter()
            .fold(self.since_us, |at, one| at.min(one.since_us))
    }

    fn known(&self) -> impl Iterator<Item = &Listener> {
        self.people.iter().chain(&self.earlier)
    }

    /// Somebody in view now, there since `there_us` by the world's word, beside who was here a look ago, at `last_look`.
    fn met(&self, one: &Value, there_us: Option<u64>, last_look: u64) -> Option<Listener> {
        let track = one["track"].as_str().filter(|t| !t.is_empty());
        let mut now = Listener {
            who: Sayer::in_view(one),
            track: track.map(str::to_owned),
            own_us: 0,
            taken_for: None,
            named_us: 0,
            since_us: 0,
        };
        if now.who.face_n.is_none() && now.who.person.is_none() && now.track.is_none() {
            return None;
        }
        let old = self.known().find(|old| old.is_face(&now));
        if let Some(old) = old
            && (now.track.is_none() || old.track.is_none() || now.has_track_of(old))
        {
            (now.own_us, now.taken_for) = (old.own_us, old.taken_for.clone());
        } else {
            // Told as itself, under its newest passing id: the time told is its own. In whole seconds, so never later than it was seen.
            let itself = track.is_some()
                && one["ids"].as_array().and_then(|ids| ids.last()?.as_str()) == track;
            let seen_us = old.map(|old| old.own_us);
            if itself {
                now.own_us = (seen_us.into_iter().chain(there_us).min()).unwrap_or(self.since_us);
            } else {
                let theirs = (self.known())
                    .filter(|other| now.has_track_of(other) && !other.is_face(&now))
                    .map(Listener::of_its_track)
                    .min_by_key(|(_, since_us)| *since_us);
                // Known again since, the world tells since when they were there, of whom nothing is kept here any more.
                let again = there_us.filter(|_| old.is_some()).map(|at| (None, at));
                now.taken_for = theirs.or(again);
                now.own_us = match (seen_us, there_us) {
                    (Some(seen_us), _) => seen_us,
                    _ if now.taken_for.is_some() => self.observed_us,
                    (None, Some(at)) => at.max(last_look),
                    // An undated sighting gives no reason to discard the history.
                    (None, None) => self.since_us,
                };
                // Of whom isn't known here any more: they hand on no more than they have by it.
                let own_us = now.own_us;
                (now.taken_for).get_or_insert((None, own_us));
            }
        }
        if now.who.person.is_none() {
            now.who.person = old.and_then(|old| old.who.person.clone());
        }
        Some(now)
    }

    /// Since when `one` has heard what the lamp says: their face has, and whoever had their name has. And whom they may be has.
    fn hears_since(&self, one: &mut Listener) {
        let named = self.known().filter(|old| old.is_named_as(one));
        let named = named.map(|old| old.named_us);
        one.named_us = named.fold(one.own_us, u64::min);
        one.since_us = one.named_us;
        if let Some((name, since_us)) = &one.taken_for
            && (name.is_none() || one.who.person.is_none() || *name == one.who.person)
        {
            one.since_us = one.since_us.min(*since_us);
        }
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
                own_us: at,
                taken_for: None,
                named_us: at,
                since_us: at,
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
            let there_us = one["here_s"].as_u64().map(|age| {
                let at = now_us.saturating_sub(age.saturating_mul(1_000_000));
                at.max(forgot_us)
            });
            here.extend(self.met(one, there_us, last_look));
        }
        if let Some(speaker) = self.last_speaker(world) {
            if let Some(seen) = here.iter_mut().find(|p| p.is(&speaker)) {
                seen.who.person = speaker.who.person;
                seen.own_us = seen.own_us.min(speaker.own_us);
            } else {
                here.push(speaker);
            }
        }
        if here.is_empty() {
            return;
        }

        for person in &mut here {
            self.hears_since(person);
        }
        let stayed = |old: &Listener| {
            here.iter()
                .any(|now| now.is_face(old) || now.is_named_as(old))
        };
        let (_, gone): (Vec<_>, Vec<_>) =
            (std::mem::take(&mut self.people).into_iter()).partition(|old| stayed(old));
        self.earlier.retain(|old| {
            old.who.person.is_some() && !stayed(old) || old.who.person.is_none() && gone.is_empty()
        });
        self.earlier.extend(gone);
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
    /// They have answered just that: they stay unsaid.
    Answered,
    /// To be said: something has changed, or that one was neither left open nor answered.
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
    /// Somebody may be hurt, and it is no danger: only as a repeat is it left unsaid.
    pub(crate) worry: bool,
    /// The one it is about, open or not. For who hears of the decision: nothing here goes by it.
    about: Option<About>,
    /// The last complete line when nothing has been heard or happened since.
    exact: Option<String>,
    /// Nobody could tell whether it was said before or taken up, and it is no danger: it waits.
    unknown: bool,
    /// A subject judged left open, with the lines as the questions have them.
    subject: Option<(Own, String, usize)>,
    /// One that they took up, with what was said since.
    answered: Option<(Own, String)>,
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
    /// Somebody may be hurt, and it is no danger.
    worry: bool,
    about: Option<About>,
    exact: Option<String>,
    unknown: bool,
    subject: Option<(Own, String, usize)>,
    answered: Option<(Own, String)>,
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

/// In the place of "somebody may be hurt?": somebody may, and it is no danger.
const A_WORRY: &str = "a worry";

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
            answered: judged.answered,
            early: judged.early,
            worry: judged.worry,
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
            let heard = format!("{next}{}", since.trim());
            let taken = async {
                // Its own words are no answer to it.
                if silent {
                    return Some("no".to_owned());
                }
                let said = format!("The lamp said, {}: {}", ago(line.ago), quoted(&line.text));
                let taken = format!("{said}\nSaid since:\n{heard}");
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
            Ok(Some((line, taken, about, heard.clone())))
        };
        // On a clear yes, let the words through without waiting for the subject. A small worry is asked about once: about the
        // stuffy air a lamp asked three times in 28 s, and nobody had answered (28 Dec, #13038).
        let danger = async {
            match self.may_be_hurt(&before.lately, wish, until).await {
                Err(Warning) if !self.is_danger(&before.lately, wish, until).await => {
                    Ok(Some(A_WORRY.to_owned()))
                }
                hurt => hurt,
            }
        };
        let (matched, hurt) = tokio::try_join!(async { Ok(subject.await) }, danger)?;
        // A remark waits where nobody could tell, and a warning goes out. Without a word on "hurt?" it may be one, unless it
        // is known to be said already and left open: the first warning of a thing always goes.
        let waits = hurt.as_deref() == Some("no");
        // A small worry is held back only as a repeat of what they left open. All else of it goes as a warning does.
        check.worry = hurt.as_deref() == Some(A_WORRY);
        let (line, taken, about, heard) = match matched {
            Ok(Some(matched)) => matched,
            _ if check.worry => return Err(Warning),
            Ok(None) => return Ok(check),
            Err(()) => {
                check.unknown = waits;
                return Ok(check);
            }
        };
        let is = |word: &Option<String>, what: &str| word.as_deref() == Some(what);
        let open = is(&about, "yes") && is(&taken, "no");
        let clear = is(&about, "no") || is(&taken, "yes");
        let answered = is(&about, "yes") && is(&taken, "yes");
        if check.worry && !open && !answered {
            return Err(Warning);
        }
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
        check.answered = answered.then(|| (line.clone(), heard));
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
        if let Some((line, heard)) = &open.answered {
            return self.have_answered(line, heard, words, by).await;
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
                Words::Again | Words::Answered => "its words are left unsaid",
                Words::New => "its words are said",
                Words::Another => "its words are about something else, and said",
                Words::Unknown => "no conclusive answer about the final words, kept quiet",
            }
        );
        are
    }

    /// They took `line` up, with what was `heard` since: whether that answers `words` too. Only a yes keeps them back.
    async fn have_answered(&self, line: &Own, heard: &str, words: &str, by: Instant) -> Words {
        let when = ago(line.ago);
        let asked = format!(
            "The lamp said, {when}: {}\nSaid since:\n{heard}\nIt is about to say: {}",
            quoted(&line.text),
            quoted(words)
        );
        let settled = self.small_word(SETTLED, asked, by).await;
        eprintln!(
            "pai-mind: they took up what it said {when}: have they answered just this: {settled:?}"
        );
        match settled.as_deref() {
            Some("yes") => Words::Answered,
            _ => Words::New,
        }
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

    /// Ana leaves at 100 and somebody comes at 102, for some seconds taken for her. What the reviewers of the first mend played:
    /// each look with who is in view, their face's number, their track, since when, and their name.
    #[test]
    fn whoever_is_taken_for_ana_takes_nothing_of_hers_and_leaves_her_everything() {
        type Seen<'a> = (u64, &'a str, u64, Option<&'a str>);
        // The newcomer's passing id is f2, whatever number their face has.
        let id = |n: u64| {
            if n == 4 {
                "f2".to_owned()
            } else {
                format!("f{n}")
            }
        };
        let look = |company: &mut Company, at_ms: u64, seen: &[Seen<'_>]| {
            let people: Vec<Value> = (seen.iter())
                .map(|(n, track, came_ms, person)| {
                    json!({"face": {"n": n}, "track": track, "ids": [id(*n)], "person": person, "here_s": (at_ms - came_ms) / 1000})
                })
                .collect();
            company.observe(&json!({"people": people}), at_ms * 1000, 0);
            (company.since_us / 1000, company.keep_us() / 1000)
        };
        let begun = |ana: Option<&str>| {
            let mut company = Company::default();
            look(&mut company, 10_000, &[(1, "f1", 10_000, ana)]);
            look(&mut company, 100_000, &[(1, "f1", 10_000, ana)]);
            look(&mut company, 101_000, &[]);
            for at in 0..6 {
                let taken = look(
                    &mut company,
                    102_100 + at * 1000,
                    &[(2, "f1", 10_000, None)],
                );
                assert_eq!(taken, (10_000, 10_000), "it may be her");
            }
            company
        };
        // With her name known, and with neither of them ever known.
        for ana in [Some(ANA), None] {
            // Told in whole seconds, the time they came isn't put behind what they were seen to hear.
            let mut company = begun(ana);
            let taken_back = look(&mut company, 108_900, &[(2, "f2", 102_100, None)]);
            assert_eq!(taken_back, (102_100, 10_000), "her lines are kept: {ana:?}");
            // She comes back, in either order, at once under her track or first as somebody new, and each is left alone.
            for (ben_first, at_once, alone) in [
                (true, true, 3),
                (true, true, 2),
                (false, true, 3),
                (false, true, 2),
                (true, false, 3),
                (false, false, 3),
            ] {
                let mut company = begun(ana);
                let mut there = |at: u64, her: Seen<'_>| {
                    let mut seen = [(2, "f2", 102_100, None), her];
                    if !ben_first {
                        seen.reverse();
                    }
                    look(&mut company, at, &seen)
                };
                if !at_once {
                    there(108_100, (3, "f3", 108_100, None));
                }
                for at in [109_100, 110_100] {
                    assert_eq!(there(at, (3, "f1", 10_000, ana)).0, 10_000);
                }
                let one: Seen<'_> = match alone {
                    3 => (3, "f1", 10_000, ana),
                    _ => (2, "f2", 102_100, None),
                };
                for at in [111_100, 120_100] {
                    let since = look(&mut company, at, &[one]).0;
                    let case = format!("{ana:?} {ben_first} {at_once} {alone} {at}");
                    assert_eq!(since, [102_100, 10_000][alone as usize - 2], "{case}");
                }
            }
        }
        // They get a name of their own in the very look that takes it back, or a look later; or it was her after all.
        let mut company = begun(Some(ANA));
        let ben = look(&mut company, 108_100, &[(2, "f2", 102_100, Some(BEN))]);
        assert_eq!(ben, (102_100, 102_100));
        for (track, came, who, since) in
            [("f2", 102_100, BEN, 102_100), ("f1", 10_000, ANA, 10_000)]
        {
            let mut company = begun(Some(ANA));
            look(&mut company, 108_100, &[(2, "f2", 102_100, None)]);
            let named = look(&mut company, 109_100, &[(2, track, came, Some(who))]);
            assert_eq!(named, (since, since), "{who}");
        }
        // Neither knew her name, and theirs is told a look before the world takes her track back.
        let mut company = begun(None);
        let named = look(&mut company, 107_100, &[(2, "f1", 10_000, Some(BEN))]);
        assert_eq!(named.0, 10_000, "it may still be the one who left");
        for at in [108_100, 109_100] {
            let ben = look(&mut company, at, &[(2, "f2", 102_100, Some(BEN))]);
            assert_eq!(ben, (102_100, 102_100), "{at}");
        }
        // Ana is taken for a stranger who left, and gives the track back to them: what she had heard before they came stays hers.
        let mut company = Company::default();
        look(&mut company, 10_000, &[(1, "f1", 10_000, Some(ANA))]);
        let both = [(1, "f1", 10_000, Some(ANA)), (2, "f2", 20_000, None)];
        look(&mut company, 20_000, &both);
        look(&mut company, 21_000, &both[1..]);
        look(&mut company, 22_000, &[]);
        look(&mut company, 25_000, &[(3, "f2", 20_000, Some(ANA))]);
        look(
            &mut company,
            27_000,
            &[(3, "f3", 25_000, Some(ANA)), (5, "f2", 20_000, None)],
        );
        let stranger = look(&mut company, 28_000, &[(5, "f2", 20_000, None)]);
        assert_eq!(stranger, (20_000, 10_000));
        // The same with a stranger nobody keeps any more: the time told is theirs, and Ana hands on none of hers.
        let mut company = Company::default();
        look(&mut company, 10_000, &[(1, "f1", 10_000, Some(ANA))]);
        look(&mut company, 39_000, &[]);
        look(&mut company, 40_000, &[(3, "f2", 5_000, Some(ANA))]);
        let stranger = look(&mut company, 50_000, &[(5, "f2", 5_000, None)]);
        assert_eq!(
            stranger,
            (39_000, 10_000),
            "since the look before she was seen"
        );
        // Named by their voice while they still have her track: her lines are no lines of theirs.
        let mut company = begun(Some(ANA));
        let named = look(&mut company, 108_100, &[(2, "f1", 10_000, Some(BEN))]);
        assert_eq!(named, (102_100, 102_100));
        // Told as somebody new, then taken for her after all, and then not: nothing of hers is left on them.
        let mut company = begun(None);
        look(&mut company, 108_100, &[(2, "f2", 102_100, None)]);
        for (at, track, came, since) in [
            (115_100, "f3", 115_100, 115_100),
            // Hers isn't kept any more, and the world tells it in whole seconds.
            (116_100, "f1", 10_000, 10_100),
            (117_100, "f3", 115_100, 115_100),
        ] {
            let told = look(&mut company, at, &[(3, track, came, None)]);
            assert_eq!(told.0, since, "{at}");
        }
        // Her very face is back, not a new one: since when she was there isn't put later by the whole seconds.
        let mut company = begun(None);
        look(&mut company, 108_900, &[(2, "f2", 102_100, None)]);
        let back = look(&mut company, 111_500, &[(1, "f1", 10_000, None)]);
        assert_eq!(back.0, 10_000);
        // A line that is put to her face under another name takes nothing from her.
        let room = |heard: Value| {
            json!({"people": [{"face": {"n": 2}, "track": "f1", "person": ANA, "here_s": 0}],
                "happened": {"entries": [heard]}})
        };
        let mut company = Company::default();
        look(&mut company, 10_000, &[(1, "f1", 10_000, Some(ANA))]);
        look(&mut company, 20_000, &[]);
        company.observe(&room(json!({})), 900 * S, 0);
        let bens = json!({"at_us": 901 * S, "heard": {"person": BEN}, "face": {"n": 2}});
        company.observe(&room(bens), 902 * S, 0);
        assert_eq!(company.since_us, 10 * S);
        // Of strangers only who left last is kept, however many come by while one stays.
        let mut company = Company::default();
        for at in 0..100 {
            let (now, by) = (10_000 + at * 1000, format!("f{at}"));
            let seen = [(0, "f", 10_000, None), (at + 1, by.as_str(), now, None)];
            look(&mut company, now, &seen);
        }
        assert_eq!(company.earlier.len(), 1);
        // Followed by its place, their face had her number, and gets one of its own as it is taken back.
        let mut company = begun(Some(ANA));
        let new_n = look(&mut company, 108_100, &[(4, "f2", 102_100, None)]);
        assert_eq!(new_n, (102_100, 10_000));
    }

    /// Ana, whom it knows, and somebody nobody ever names come and go in any order. Each new face is for some looks somebody new or
    /// taken for whoever left last, as `pai-world` does it. Held against who was really there: once it is settled who is in view,
    /// what counts is never from before the look in which the first of them hadn't come yet. All that somebody was there for since they came in counts at any
    /// time, and once Ana's name is told all since she first came, which is never thrown away.
    #[test]
    fn in_any_order_of_coming_and_going_everybody_has_heard_what_they_were_there_for() {
        struct Face {
            named: bool,
            who: usize,
            n: u64,
            track: String,
            told_ms: u64,
            came_ms: u64,
            settles: u64,
            settled: bool,
        }
        let mut dice = 0x9e37_79b9_7f4a_7c15_u64;
        let mut roll = |sides: u64| {
            dice ^= dice << 13;
            dice ^= dice >> 7;
            dice ^= dice << 17;
            dice % sides
        };
        let mut settled_looks = 0;
        for story in 0..3_000 {
            let mut company = Company::default();
            let mut now_ms = 10_000 + roll(1_000);
            let mut n = 0;
            // Of each: when they first came, their track, since when the world has it there, and when they were seen last.
            let mut each: [Option<(u64, String, u64, u64)>; 2] = [None, None];
            let mut last_gone: Option<usize> = None;
            let mut view: Vec<Face> = Vec::new();
            let mut looks = vec![0];
            // Since when Ana was there by her name, whatever track she had.
            let mut named_ms = None;
            for _ in 0..40 {
                now_ms += 900 + roll(400) + if roll(12) == 0 { roll(120_000) } else { 0 };
                let who = usize::from(roll(2) == 0);
                if roll(4) == 0 {
                    if let Some(at) = view.iter().position(|face| face.who == who) {
                        view.remove(at);
                        last_gone = Some(who);
                    } else {
                        n += 1;
                        let own = format!("f{n}");
                        let lost = last_gone.and_then(|gone| each[gone].clone());
                        let lost = lost.filter(|(_, track, _, seen_ms)| {
                            now_ms - seen_ms < 80_000
                                && view.iter().all(|face| face.track != *track)
                        });
                        let (track, told_ms) = match lost {
                            Some((_, track, since_ms, _)) if roll(4) > 0 => (track, since_ms),
                            _ => (own, now_ms),
                        };
                        view.push(Face {
                            named: who == 0 && roll(2) == 0,
                            who,
                            n,
                            track,
                            told_ms,
                            came_ms: now_ms,
                            settles: roll(4),
                            settled: false,
                        });
                    }
                }
                for at in 0..view.len() {
                    let face = &mut view[at];
                    if face.settles > 0 {
                        face.settles -= 1;
                        continue;
                    }
                    face.settled = true;
                    let (who, came_ms) = (face.who, face.came_ms);
                    let own = format!("f{}", face.n);
                    let known = each[who].get_or_insert((came_ms, own, came_ms, now_ms));
                    // Away for longer, their stay begins anew.
                    if came_ms.saturating_sub(known.3) >= 80_000 {
                        known.2 = came_ms;
                    }
                    known.3 = now_ms;
                    (face.track, face.told_ms) = (known.1.clone(), known.2);
                    let track = face.track.clone();
                    // Whoever was only taken for them is told as themselves in the same look.
                    for other in view
                        .iter_mut()
                        .filter(|one| one.who != who && one.track == track)
                    {
                        (other.track, other.told_ms) = (format!("f{}", other.n), other.came_ms);
                    }
                }
                if roll(2) == 0 {
                    view.reverse();
                }
                let people: Vec<Value> = (view.iter())
                    .map(|face| {
                        let name = (face.named || face.settled && face.who == 0).then_some(ANA);
                        json!({"face": {"n": face.n}, "track": face.track, "ids": [format!("f{}", face.n)], "person": name,
                            "here_s": (now_ms - face.told_ms) / 1000})
                    })
                    .collect();
                company.observe(&json!({"people": people}), now_ms * 1000, 0);
                if let Some(face) = view.iter().find(|face| face.named) {
                    named_ms.get_or_insert(face.came_ms);
                }
                for face in &view {
                    let first_ms = match &each[face.who] {
                        Some((first_ms, ..)) if face.who == 0 && face.settled => *first_ms,
                        _ => face.came_ms,
                    };
                    assert!(
                        company.since_us <= first_ms * 1000,
                        "story {story} at {now_ms}: {} heard it",
                        face.who
                    );
                }
                if let Some((first_ms, ..)) = &each[0] {
                    assert!(
                        company.keep_us() <= first_ms * 1000,
                        "story {story} at {now_ms}: hers are kept"
                    );
                }
                if !view.is_empty() && view.iter().all(|face| face.settled) {
                    settled_looks += 1;
                    let first = view.iter().filter_map(|face| {
                        let named_ms = named_ms.filter(|_| face.who == 0);
                        named_ms
                            .into_iter()
                            .chain(Some(each[face.who].as_ref()?.0))
                            .min()
                    });
                    let first = first.min().unwrap();
                    // They may have come at any time since the look before they were first seen.
                    let from = looks.iter().rfind(|look| **look < first).unwrap();
                    assert!(
                        company.since_us >= from * 1000,
                        "story {story} at {now_ms}: nobody here heard that"
                    );
                }
                looks.push(now_ms);
            }
        }
        assert!(settled_looks > 10_000, "{settled_looks}");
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
