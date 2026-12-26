//! Whether the lamp's own words bring up once more what somebody has left open. The thinking wishes for the
//! same thing anew every few seconds and isn't told of its own words: it asked a stranger's name eight times in
//! six minutes, and 35 of its 77 remarks in an hour and a half were about one bag (#12964, #12992, 26 Dec). Told
//! how often it had asked, it still did 9 times of 30; and a line of its own for what it had made up its mind
//! about it never wrote.
//!
//! - **Asked here,** before they are said, the last of it beside [`crate::guest`]'s question: the
//!   model that words a remark and judges at once whether to say it says it.
//! - **In small questions,** each with one thing to judge: what is it about, and which of its lines was about that
//!   too; then, side by side, was that line about the thing it named, did anybody take it up since, and may
//!   somebody there be hurt. All of it in one question found 82 of 100 and silenced a new face's greeting 4 times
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
//! - **Only the repeat stays unsaid,** and the thinking is told why. Where somebody may be hurt it is asked as
//!   often as the lamp likes.
use crate::for_me::quoted;
use crate::model::{Ask, Piece};
use crate::{Mind, Own, Sayer, ago};
use pai_msgs::{Happened, WorldHappened};
use serde::Deserialize;
use serde_json::Value;
use std::time::{Duration, Instant};

/// What is it about, and which of its lines was about that too, if any?
const SAME: &str = include_str!("same_again.md");
/// Was that line about the thing it named?
const THING: &str = include_str!("same_thing.md");
/// Does it tell that something about it has changed since?
const CHANGED: &str = include_str!("has_changed.md");
/// Did anybody take that one up since?
const TAKEN: &str = include_str!("taken_up.md");
/// May somebody there be hurt?
const HURT: &str = include_str!("may_be_hurt.md");

/// A gap in presence says nothing about who comes back. Remember the last
/// company, not the room's occupancy clock. No words or names are kept here.
#[derive(Default)]
pub(crate) struct Company {
    people: Vec<Sayer>,
    since_us: u64,
    heard_us: u64,
    observed_us: u64,
    earlier: Option<Earlier>,
}

/// The eyes can give a face its number before they know who it is. The
/// earlier remarks must stay out of the question until we know it was
/// the same company, but they must still be there to ask about then.
struct Earlier {
    since_us: u64,
    known: Vec<String>,
    waiting: Vec<u64>,
}

impl Company {
    fn keep_us(&self) -> u64 {
        self.earlier
            .as_ref()
            .map_or(self.since_us, |old| old.since_us)
    }

    fn recognized(&mut self, who: &Sayer) {
        let (Some(old), Some(face), Some(id)) = (&mut self.earlier, who.face_n, &who.person) else {
            return;
        };
        if !old.waiting.contains(&face) {
            return;
        }
        if !old.known.contains(id) {
            self.earlier = None;
            return;
        }
        old.waiting.retain(|n| *n != face);
        if old.waiting.is_empty() {
            self.since_us = old.since_us;
            self.earlier = None;
        }
    }

    /// Keep an identity across a new face track, and across recognition
    /// coming or going on the very same face.
    fn present(&mut self, who: &Sayer) -> bool {
        let same = |then: &&mut Sayer| match (&then.person, &who.person) {
            (Some(a), Some(b)) => a == b,
            _ => then.face_n.is_some() && then.face_n == who.face_n,
        };
        let Some(then) = self.people.iter_mut().find(same) else {
            return false;
        };
        then.face_n = who.face_n.or(then.face_n);
        if who.person.is_some() {
            then.person.clone_from(&who.person);
            self.recognized(who);
        }
        true
    }

    pub(crate) fn observe(&mut self, world: &Value, now_us: u64, forgot_us: u64) {
        if now_us < self.observed_us {
            return;
        }
        let last_look = self.observed_us;
        self.observed_us = now_us;
        if forgot_us > self.keep_us() {
            self.earlier = None;
            self.people.clear();
            self.since_us = forgot_us;
        }
        // A known speaker may already be out of view by the next look.
        // A heard line without an identity is never evidence of a change.
        let mut speaker = None;
        let entries = world["happened"]["entries"].as_array();
        for entry in entries.into_iter().flatten() {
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
            if !self.present(&who) {
                self.earlier = None;
                self.people = vec![who.clone()];
                self.since_us = at;
            }
            speaker = Some(who);
        }
        let Some(people) = world["people"].as_array() else {
            return;
        };
        let mut here = Vec::new();
        let mut arrived = None;
        let mut newcomers = Vec::new();
        for one in people {
            let who = Sayer::in_view(one);
            if who.face_n.is_none() && who.person.is_none() {
                continue;
            }
            if !self.present(&who)
                && let Some(age) = one["here_s"].as_u64()
            {
                newcomers.push(who.clone());
                let at = now_us.saturating_sub(age.saturating_mul(1_000_000));
                // A seat's held track can predate its new occupant (0.270).
                // They weren't among the people at the preceding look.
                arrived = Some(at.max(arrived.unwrap_or(last_look)));
            }
            here.push(who);
        }
        if let Some(at) = arrived {
            // Hold one previous boundary only while the new tracks could
            // all belong to people who were here. A definite arrival ends it.
            let known: Vec<_> = self
                .people
                .iter()
                .filter_map(|p| p.person.as_ref())
                .filter(|id| !here.iter().any(|p| p.person.as_ref() == Some(id)))
                .cloned()
                .collect();
            self.earlier = (known.len() >= newcomers.len()
                && newcomers.iter().all(|p| p.person.is_none()))
            .then(|| Earlier {
                since_us: self.since_us,
                known,
                waiting: newcomers.iter().filter_map(|p| p.face_n).collect(),
            });
            self.since_us = self.since_us.max(at);
            self.people = here;
            // Somebody speaking beside the camera can share the room with
            // somebody in view. Keep both for the speaker's next line.
            if let Some(who) = speaker
                && !self.present(&who)
            {
                self.people.push(who);
            }
        } else if self.people.is_empty() {
            self.people = here;
        }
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

/// What somebody has left open, and the lamp's lines as the questions have them.
pub(crate) struct Open {
    line: Own,
    its: String,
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
        let entries = happened.map(|list| list.entries).unwrap_or_default();
        let elsewhere = |line: &Happened| {
            let first = line.heard.as_ref().and_then(|heard| heard.called);
            let later = (entries.iter().rev())
                .find(|entry| entry.judged.is_some() && entry.r#ref == line.r#ref)
                .and_then(|entry| entry.judged);
            later.or(first).is_some_and(|called| !called.open)
        };
        let mut heard = (entries.iter()).filter(|entry| entry.heard.is_some());
        theirs || heard.any(|line| line.at_us > from_us && !elsewhere(line))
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

    /// The line of the lamp's own that they left open and that the thinking's `wish` brings up once more, known by
    /// `until`: none for anything new, nor where somebody there may be hurt. With a question nobody answers there
    /// is none either: nothing is lost to it.
    pub(crate) async fn left_open(
        &self,
        before: Before,
        wish: &str,
        until: Instant,
    ) -> Option<Open> {
        let its = numbered(&before.its);
        let same = self.small_answer(SAME, same_of(&its, wish), until).await?;
        let (thing, n) = which(&same)?;
        let line = before.its.get(n.checked_sub(1)?)?;
        let world = before.world.as_ref();
        let since = self.lately_since(&before.own, &before.now, world, line.ago);
        let next = before.right_after(line, &since);
        let taken = async {
            // Its own words are no answer to it.
            if next.is_empty() && !before.said_since(line.ago) {
                return Some("no".to_owned());
            }
            let said = format!("The lamp said, {}: {}", ago(line.ago), quoted(&line.text));
            let taken = format!("{said}\nSaid since:\n{next}{}", since.trim());
            self.small_word(TAKEN, taken, until).await
        };
        let hurt = format!(
            "Said:\n{}\nThe lamp is about to say: {}",
            before.lately,
            quoted(wish)
        );
        let about = format!("The thing: {thing}\nThe lamp said: {}", quoted(&line.text));
        let (taken, about, hurt) = tokio::join!(
            taken,
            self.small_word(THING, about, until),
            self.small_word(HURT, hurt, until)
        );
        let no = |word: &Option<String>| word.as_deref() == Some("no");
        let open = about.as_deref() == Some("yes") && no(&taken) && no(&hurt);
        eprintln!(
            "pai-mind: it wishes to bring up what it said {}: about the same thing: {about:?}, taken up since: {taken:?}, somebody may be hurt: {hurt:?}",
            ago(line.ago),
        );
        let line = line.clone();
        open.then_some(Open { line, its })
    }

    /// Whether its own `words`, worded by now, bring up nothing but what was left `open`: they are about one of
    /// its lines, and tell of no change since. Known by `until`, else they are said.
    pub(crate) async fn nothing_new(&self, open: &Open, words: &str, until: Instant) -> bool {
        let Open { line, its } = open;
        let changed = format!(
            "The lamp said, {}: {}\nIt is about to say: {}",
            ago(line.ago),
            quoted(&line.text),
            quoted(words)
        );
        let (same, changed) = tokio::join!(
            self.small_answer(SAME, same_of(its, words), until),
            self.small_word(CHANGED, changed, until)
        );
        let same = same.as_deref().and_then(which).is_some();
        let again = same && changed.as_deref() == Some("no");
        eprintln!(
            "pai-mind: it has brought this up before, {}: its words are about that too: {same}, they tell of a change: {changed:?}: it is {}",
            ago(line.ago),
            if again { "left unsaid" } else { "said" }
        );
        again
    }

    /// The model's one word to a small question, or none by `until`.
    async fn small_word(&self, question: &str, asked: String, until: Instant) -> Option<String> {
        first(&self.small_answer(question, asked, until).await?)
    }

    /// The model's answer to a small question, or none by `until`.
    async fn small_answer(&self, question: &str, asked: String, until: Instant) -> Option<String> {
        let ask = Ask::line(question.trim_end(), &asked, Vec::new());
        let mut pieces = self.model.ask(ask);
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
            assert_eq!(company.since_us, 10 * S);
        }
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
        assert_eq!(company.since_us, 904 * S, "somebody else joined them");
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
        let since = |called: Value, judged: Option<Value>| {
            let mut entries = vec![
                json!({"n": 1, "kind": "heard", "at_us": now_us, "since_us": now_us,
                "ref": "l-1", "heard": {"words": "The blue folder.", "faced": false}}),
            ];
            if !called.is_null() {
                entries[0]["heard"]["called"] = called;
            }
            entries.extend(judged.map(|judged| {
                json!({"n": 2, "kind": "judged", "at_us": now_us, "since_us": now_us,
                    "ref": "l-1", "judged": judged})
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
        let (closed, open) = (json!({"open": false}), json!({"open": true, "why": "name"}));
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
        assert_eq!(here(&[30, 600]), None, "a new face joined them");
        assert_eq!(here(&[200]), Some("1. 2 min ago: \"Ten.\"".to_owned()));
        assert_eq!(here(&[30]), None);
        assert_eq!(its(json!({})), all, "nobody it sees");
        assert!(before(&own[1..2], &[], &now, "", None, Duration::MAX).is_none());
    }
}
