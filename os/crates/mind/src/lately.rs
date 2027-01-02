//! What happened lately, as the talk is told it: what was said and what came to pass in the room, in
//! one list by its time. The lines are the mind's own ([`Own`]), as only it knows which words it may
//! say again; the rest is `world/state`'s `happened`, which has each thing once and lets go of what
//! was forgotten. Asked "did anybody come by while I was away?", the talk had only the last four
//! changes, each for 30 s, and its last acts with neither a time nor who had asked (26 Dec).
use crate::held::Deed;
use crate::now::for_how_long;
use crate::{Mind, OWN_CHARS, OWN_KEEPS, Own, Sayer, ago, person_with};
use pai_msgs::{
    Change, Effect, Happened, HappenedAct, HappenedLine, RobotOutcome, Went, WorldEventKind,
    WorldHappened,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

/// Whose words they are when they are the one's who is there now.
const THEY: &str = "they said";
/// Whose words they are when nobody can tell: "they" is the one speaking now alone.
const SOMEONE: &str = "someone said";
/// The same, once that face has gone out of view: not known to be the one speaking now, nor not to be.
const SOMEONE_GONE: &str = "someone, whose face has gone out of view since, said";

/// Behind a mute and a shut slide: what they are. "You were muted" alone left it to be guessed, and asked "Have you
/// been listening the whole time?" the talk said that it hears everything, also while muted.
const SHUT: &str = ", and from then on you heard and saw nothing";

/// Told right behind the lamp's last words when they were a question, beside that exchange as messages of its own
/// ([`Mind::as_talk`]). With the question in the list alone, a yes to what the lamp had offered was done in 10 of
/// 36 answers, and most of the others said that it was; with both, in 35 of 36. Two answers in a row asked in 39 of
/// 90 chances, before in 68 (26 Dec, #12992).
pub(crate) const ASKED: &str = "Your last words were a question, and now they have spoken. What you \
offered and they say yes to, you do now, by its function, with what the two of you said: what nobody has \
said yet, like how long, you ask first. To anything else you say what you think of it: this time you don't \
keep the talk going by asking.";

/// What [`ASKED`] says of anything but a yes.
const ELSE: &str = " To anything else you say what you think of it";
/// And before that, of a question that a skill had it ask. It will ask again, and a no to it is more than words: with
/// [`ASKED`] alone "Okay, I won't ask again" turned nothing off.
/// That it asks again was told nowhere near: "will you ask me that again?" got "I can't do it on my own".
const A_SKILL_ASKED: &str = " That question came from a skill, which asks it again by itself when its moment comes, on \
another day too. With turn_skills, off_until_tomorrow pauses it for today. \
With off it stays off until somebody turns it on again.";

/// Before the lamp's last deeds ([`Mind::deeds`]), which are the last of what the model is told: so [`renew`] finds them.
const DEEDS: &str = "\n\nWhat you have done lately, newest last, what it was -> what it is since:";

/// `told`, the message with what is so now, with its [`Mind::deeds`] as they are now, `deeds`.
pub(crate) fn renew(told: &mut Value, deeds: &str) {
    if let Value::String(text) = &mut told["content"] {
        // No words in it are told with an empty line of their own ([`quoted`]).
        if let Some(at) = text.rfind(DEEDS) {
            text.truncate(at);
        }
        text.push_str(deeds);
    }
}

/// For whom the list is told, and from what.
#[derive(Clone, Copy, Debug, Default)]
pub struct Told<'a> {
    /// The one who speaks now.
    pub now: Option<&'a Sayer>,
    pub world: Option<&'a Value>,
    /// The lines being answered, which the model is given by themselves.
    pub answering: &'a [&'a str],
    /// Whether a person has just spoken, nothing hard, and to no question that something waits for: only
    /// then is it told [`ASKED`]. Somebody who may be hurt is asked what has to be known.
    pub spoke: bool,
    /// What was before this was forgotten, though the world may not know of it yet.
    pub forgot_us: u64,
    /// Whether the lamp's own acts are told by themselves ([`Mind::deeds`]) and not in this list.
    pub deeds_apart: bool,
    /// Whether whoever is here may be told every word said here (`PAI_PRIVATE_ROOM`). Elsewhere words
    /// older than the mind's own last lines, or not said to the lamp, are for the one who said them.
    pub private_room: bool,
    pub now_us: u64,
    /// The names of who was here, by memory's ids ([`crate::stays`]); none where nobody asked for them.
    pub names: Option<&'a crate::stays::Names>,
}

/// One line said lately, by either side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub ago: Duration,
    /// The person's; else the lamp's.
    pub theirs: bool,
    /// As the list tells it: whose words, and the words.
    pub told: String,
    /// The words alone, whole: whether a thing was said already may lie in the last of them.
    pub words: String,
    /// It was cut off, and these are the words that were heard of it.
    pub cut: bool,
    /// Of one of the lamp's: nobody who is in view now was so as it was said ([`crate::before_whom`]).
    pub others: bool,
}

impl Mind {
    /// Try the newest complete exchange first. Never look past a change of
    /// speaker, a gap, or words that could not go with the job themselves.
    pub(crate) fn task_exchanges(
        &self,
        own: &[Own],
        now: &Sayer,
        world: Option<&Value>,
    ) -> Vec<pai_msgs::TaskExchange> {
        if own.iter().any(|line| self.said_in_need(&line.of).is_some()) {
            return Vec::new();
        }
        let mut lines = own.to_vec();
        lines.sort_by_key(|line| std::cmp::Reverse(line.ago));
        let told = Told {
            now: Some(now),
            world,
            spoke: true,
            ..Told::default()
        };
        let mut pairs = Vec::new();
        for pair in lines.rchunks_exact(2) {
            let Some(exchange) = self.task_exchange(pair, &told) else {
                break;
            };
            pairs.push(exchange);
        }
        pairs
    }

    fn task_exchange(&self, pair: &[Own], told: &Told<'_>) -> Option<pai_msgs::TaskExchange> {
        let (Some(they), you) = just_said(pair, told, None)? else {
            return None;
        };
        if they.cut
            || they.text.trim().is_empty()
            || !they.of.iter().any(|id| you.of.contains(id))
            || self.untold(you.of.iter().chain(&they.of)).is_some()
            || self.held.from_a_picture(&you.of)
            || self
                .held
                .did_for(&you.of)
                .iter()
                .any(|(c, _)| c.args[crate::acts::BETWEEN_US] == true)
        {
            return None;
        }
        Some(pai_msgs::TaskExchange {
            they: they.text.clone(),
            you: you.text.clone(),
        })
    }

    /// [`Mind::lately`] without the lamp's own acts, and those by themselves ([`Mind::deeds`]).
    pub(crate) fn lately_and_deeds(
        &self,
        own: &[Own],
        now: &Sayer,
        (world, names): (Option<&Value>, &crate::stays::Names),
        answering: &[&str],
        spoke: bool,
    ) -> (String, String) {
        let told = Told {
            names: Some(names),
            answering,
            spoke,
            deeds_apart: true,
            ..self.told_to(now, world)
        };
        (note_with(own, &told, Some(self)), self.deeds(now, world))
    }

    fn told_to<'a>(&self, now: &'a Sayer, world: Option<&'a Value>) -> Told<'a> {
        Told {
            now: Some(now),
            world,
            forgot_us: self.senses.forgot_us(),
            private_room: self.senses.private_room(),
            now_us: crate::clock::now_us(),
            ..Told::default()
        }
    }

    /// What the lamp has done lately, the newest last: how long ago, whose words asked for it, what it was done to, what
    /// that was and what it is since, and how it ended. As the last exchange's calls and "you did light.red" among what
    /// was said, "put your light back how it was" and "a bit more" had nothing to go by: 11 of 18 such lines were
    /// answered rightly, with this 67 of 72, and of forty others 99 and 105 of 120 (Qwen, 27 Dec). It is what was before
    /// that does it: without it, 27 of 54. The calls of the last exchange stay beside it ([`Mind::as_talk`]): with the
    /// list alone a deed was done twice, and one promised and not done.
    ///
    /// Somebody else's, one done for words of need, and one between the two of them are told by their kind alone, as an
    /// act nobody asked for is. Empty for none.
    pub(crate) fn deeds(&self, now: &Sayer, world: Option<&Value>) -> String {
        let told = self.told_to(now, world);
        let list = world.and_then(|world| world.get("happened"));
        let list = list.and_then(|list| WorldHappened::deserialize(list).ok());
        let since = |at_us: u64| Duration::from_micros(told.now_us.saturating_sub(at_us));
        // Asked how a skill stands: nothing was turned. Its end in the world's list is told to nobody, whoever asked.
        let (looks, mut kept): (Vec<Deed>, Vec<Deed>) =
            (self.held.deeds().into_iter()).partition(|deed| crate::acts::only_asks(&deed.call));
        kept.retain(|deed| {
            let of = std::slice::from_ref(&deed.line);
            deed.said_us > told.forgot_us
                && since(deed.at_us) < OWN_KEEPS
                && is_now(&deed.by, &told) != Some(false)
                && self.said_in_need(of).is_none()
                && self.untold(of).is_none()
                && deed.call.args[crate::acts::BETWEEN_US] != true
        });
        let mut all: Vec<(Duration, String)> = Vec::new();
        if let (Some(world), Some(wall)) = (world, crate::clock::wall_ms()) {
            let to = if told.private_room {
                crate::timers::To::Room
            } else {
                crate::timers::To::One(now.person.as_deref())
            };
            all.extend(crate::timers::deliveries(
                world,
                to,
                wall,
                told.now_us,
                told.forgot_us,
                true,
            ));
        }
        for entry in list.iter().flat_map(|list| &list.entries) {
            let known = |deed: &Deed| entry.r#ref.as_ref() == Some(&deed.ask);
            if let Some(act) = &entry.went
                && entry.at_us > told.forgot_us
                && !looks.iter().chain(&kept).any(known)
                && let Some(words) = act_in_words(act, &told)
            {
                all.push((since(entry.at_us), words));
            }
        }
        let work = world.and_then(crate::work::of).unwrap_or_default();
        for deed in &mut kept {
            let mut end = last_end(list.as_ref(), &deed.ask).cloned();
            let theirs = is_now(&deed.by, &told) == Some(true);
            // To somebody who isn't known to have asked, another's wish, or what they had it keep or handed over, is
            // told as done, and not what it was. The light and the voice are everybody's.
            if !theirs && of_theirs_alone(&deed.call.name) {
                deed.call.args = json!({});
                crate::acts::unworded(&mut deed.result);
                if let Some(end) = &mut end {
                    end.changes.clear();
                }
                if let Some(result) = deed.result.get_mut("result") {
                    crate::acts::unworded(result);
                }
            }
            // Work goes on long after its call: the list of it says how it stands, and this says the same.
            let mut asked = work.iter();
            let stands = asked.find(|one| one.ask.as_ref() == Some(&deed.ask));
            let stands = stands.map(|one| crate::work::stands(one, None));
            all.push((
                since(deed.at_us),
                deed_in_words(deed, theirs, end.as_ref(), stands.as_deref()),
            ));
        }
        if all.is_empty() {
            return String::new();
        }
        all.sort_by_key(|(age, _)| std::cmp::Reverse(*age));
        let mut text = DEEDS.to_owned();
        for (age, words) in all {
            text.push_str(&format!("\n- {}, {words}", ago(age)));
        }
        text
    }

    /// [`note`] of `own` and of `world`, for an answer to `now`'s lines `answering`, with the `names` of who was here.
    pub(crate) fn lately(
        &self,
        own: &[Own],
        now: &Sayer,
        (world, names): (Option<&Value>, &crate::stays::Names),
        answering: &[&str],
        spoke: bool,
    ) -> String {
        let told = Told {
            names: Some(names),
            answering,
            spoke,
            ..self.told_to(now, world)
        };
        note_with(own, &told, Some(self))
    }

    /// The lamp's last words, for the one who heard them to hear once more ([`crate::say_again`]): said to their end, and none that
    /// are told to nobody again ([`Mind::untold`]). Those that came from a picture or from memory too, as what was said then: with what
    /// they came from.
    pub(crate) fn last_words<'a>(
        &self,
        own: &'a [Own],
        now: &Sayer,
        world: Option<&Value>,
    ) -> Option<(&'a str, crate::held::CameFrom)> {
        let told = Told {
            now: Some(now),
            world,
            spoke: true,
            ..Told::default()
        };
        let (_, said) = just_said(own, &told, Some(self))?;
        let words = (said.text.trim(), self.held.came_from(&said.of));
        self.untold(&said.of).is_none().then_some(words)
    }

    /// What the lamp last said to the one who speaks now, and their line before it, as the talk it was: each a
    /// message of its own, before the line that is answered. With what it did then. In the list alone
    /// "No thanks, I'll watch it myself", right after "Four minutes, starting now", was no word on that timer:
    /// cancelled in 6 of 20, with this in 15 of 15 ([`crate::undone`] beside both). With what it thought back to for
    /// that line too ([`crate::held::ThoughtBack`]), for the answer to `line`; the kept things told so join `kept`, as a correction may name them.
    pub(crate) fn as_talk(
        &self,
        own: &[Own],
        now: &Sayer,
        world: Option<&Value>,
        line: &str,
        kept: &mut Vec<(u64, String)>,
    ) -> Vec<Value> {
        let told = Told {
            now: Some(now),
            world,
            spoke: true,
            ..Told::default()
        };
        // One that came from a picture is told so, in the list alone: as plain words the talk copied it and left out
        // the look ([`crate::held::you`]).
        let last = just_said(own, &told, Some(self));
        let Some((before, said)) = last.filter(|(_, said)| !self.held.from_a_picture(&said.of))
        else {
            return Vec::new();
        };
        let message = |role: &str, words: String| json!({"role": role, "content": words});
        let theirs = before.is_some();
        let mut talk: Vec<Value> = (before.map(|line| message("user", quoted(&line.text))))
            .into_iter()
            // Whole, or "say that again" has only its first [`OWN_CHARS`] to go by.
            .chain([message("assistant", in_a_row(&said.text))])
            .collect();
        // With what it did then. In words alone "Warmer, like this?" had done nothing for all the model could see, and at
        // a "Thanks!" the light went warmer again, 12 times of 12, and a second timer was set, 8 of 12; with its calls 0
        // of 72 (27 Dec). An answer whose words are told as others ([`Mind::untold`]) goes without them: they are as much
        // of it as its words are.
        let mut did = match self.untold(&said.of) {
            Some(_) => Vec::new(),
            None => {
                // The same ask can end after the reply. Keep private
                // measurements out when the speaker is unknown.
                let mut deeds = self.held.deeds_for(&said.of).peekable();
                let list = world
                    .filter(|_| deeds.peek().is_some())
                    .and_then(|world| world.get("happened"))
                    .and_then(|list| WorldHappened::deserialize(list).ok());
                deeds
                    .map(|deed| {
                        let mut result = deed.result;
                        // A job has its own check by ask and requester below.
                        if deed.call.name != crate::tasks::START_TASK {
                            if !theirs {
                                crate::acts::unworded(&mut result);
                            }
                            if let Some(end) = last_end(list.as_ref(), &deed.ask) {
                                result = crate::outcomes::since(result, end);
                            }
                        }
                        (deed.call, result)
                    })
                    .collect()
            }
        };
        let set = !did.is_empty();
        let mut held_back = None;
        if self.untold(&said.of).is_none() {
            let person = now.person.as_deref();
            let thought = self.held.thought_back_for(&said.of, line, person);
            let mut at = 0;
            for one in thought {
                match one.told_to(person) {
                    Ok((call, result, told)) => {
                        kept.extend(told);
                        did.insert(at, (call, result));
                        at += 1;
                    }
                    Err(why) => held_back = Some(why),
                }
            }
            // A look that found nothing stands beside its words too: without it "Let me think back. I don't have that." is a
            // whole answer, and the next one is made the same, with no look.
            if at == 0
                && held_back.is_none()
                && let Some(call) = self.held.found_nothing(&said.of, person)
            {
                let why = crate::remembered::why::NOTHING_FOUND;
                did.insert(0, (call, json!({"ok": false, "why": why})));
            }
        }
        if let Some(last) = talk.last_mut().filter(|_| !did.is_empty()) {
            let id = |at: usize| format!("before-{at}");
            if did
                .iter()
                .any(|(call, _)| call.name == crate::tasks::START_TASK)
            {
                let jobs = world
                    .and_then(|w| self.current_work(w).or_else(|| crate::work::of(w)))
                    .unwrap_or_default();
                let to = if self.senses.private_room() {
                    crate::timers::To::Room
                } else {
                    crate::timers::To::One(now.person.as_deref())
                };
                let asker = before
                    .filter(|line| line.of.iter().any(|id| said.of.contains(id)))
                    .and_then(|line| line.by.person.as_deref());
                for (call, result) in &mut did {
                    if call.name != crate::tasks::START_TASK {
                        continue;
                    }
                    if let Some(change) = crate::work::job_change(result, &jobs, to, asker) {
                        *result = change;
                    } else {
                        // The call must stay beside the promise, even at an unnamed
                        // speaker's "Thanks!". Neither side may repeat the private work.
                        call.args = json!({});
                        *result = if result["ask"].is_string() {
                            json!({"state":"asked"})
                        } else {
                            json!({"ok":false})
                        };
                    }
                }
            }
            let calls = did.iter().enumerate().map(|(at, (call, _))| {
                json!({"id": id(at), "type": "function",
                    "function": {"name": call.name, "arguments": call.args.to_string()}})
            });
            last["tool_calls"] = calls.collect();
            talk.extend(did.iter().enumerate().map(|(at, (_, result))| {
                json!({"role": "tool", "tool_call_id": id(at), "content": crate::outcomes::nobody_in_words(result).to_string()})
            }));
        }
        // A newer line ended the look back at it: "I'll remind you at nine", "Thanks", and nobody knew that no reminder
        // was set (Reviewer 1, 27 Dec). Not where it had called a move alone, which is among what happened and not here.
        let open = self.held.is_open(&said.of);
        if self.untold(&said.of).is_none()
            && let Some(called) = open.filter(|called| *called == set)
        {
            let fact = crate::undone::fact(called);
            talk.push(json!({"role": "user", "content": fact}));
        }
        if let Some(why) = held_back {
            talk.push(json!({"role": "user", "content": why}));
        }
        talk
    }

    /// The lines of `own` said no longer than `from` ago, oldest first, as [`Self::lately`] tells them. Words
    /// of somebody in need are left out before anybody who isn't known to have said them.
    pub(crate) fn lines_since(
        &self,
        own: &[Own],
        now: &Sayer,
        world: Option<&Value>,
        from: Duration,
    ) -> Vec<Line> {
        let told = Told {
            now: Some(now),
            world,
            forgot_us: self.senses.forgot_us(),
            ..Told::default()
        };
        let mut lines: Vec<Line> = (own.iter())
            .filter(|line| line.ago <= from && !line.as_is && !line.text.trim().is_empty())
            .filter(|line| {
                let in_need = self.said_in_need(&line.of);
                in_need.is_none_or(|by| is_now(&by, &told) == Some(true))
            })
            .map(|line| Line {
                ago: line.ago,
                theirs: line.theirs,
                told: own_line(line, &told, Some(self)),
                words: in_a_row(&line.text),
                cut: line.cut,
                others: !line.theirs && self.said_to_others(&line.of, world),
            })
            .collect();
        lines.sort_by_key(|line| std::cmp::Reverse(line.ago));
        lines
    }

    /// The same as [`Self::lately`], of what came less than `since` ago, without the lines `answering`.
    pub(crate) fn lately_since(
        &self,
        own: &[Own],
        now: &Sayer,
        world: Option<&Value>,
        since: Duration,
        answering: &[&str],
    ) -> String {
        let own: Vec<Own> = own.iter().filter(|own| own.ago < since).cloned().collect();
        let now_us = crate::clock::now_us();
        let since_us = u64::try_from(since.as_micros()).unwrap_or(u64::MAX);
        let told = Told {
            now: Some(now),
            world,
            answering,
            spoke: false,
            // Nothing from before then, as nothing from before a forget.
            forgot_us: now_us.saturating_sub(since_us).max(self.senses.forgot_us()),
            private_room: self.senses.private_room(),
            now_us,
            ..Told::default()
        };
        note_with(&own, &told, Some(self))
    }
}

/// Whether the one who is there `now` has said anything lately that shows the language they speak with
/// the lamp: a line of theirs, or one nobody can tell whose it is.
pub(crate) fn has_theirs(own: &[Own], now: &Sayer, world: Option<&Value>, forgot_us: u64) -> bool {
    let told = Told {
        now: Some(now),
        world,
        forgot_us,
        ..Told::default()
    };
    let newer = (own.iter().filter(|line| line.theirs && !line.as_is))
        .any(|line| matches!(they_said(&line.by, &told), THEY | SOMEONE));
    let list = world.and_then(|world| world.get("happened"));
    let list = list.and_then(|list| WorldHappened::deserialize(list).ok());
    newer
        || list.is_some_and(|list| {
            let entries = list.entries.iter().filter(|one| one.at_us > forgot_us);
            entries
                .filter_map(|one| Some((one, one.heard.as_ref()?)))
                .filter(|(_, line)| line.words.is_some() && !line.care)
                .filter(|(one, _)| list.to_the_lamp(one) == Some(true))
                .any(|(_, line)| {
                    // Older than the mind's own lines, so by name: the eyes begin their ids anew.
                    let by = Sayer {
                        person: line.person.clone(),
                        ..Sayer::default()
                    };
                    is_now(&by, &told) == Some(true)
                })
        })
}

/// The list, oldest first. Empty when there is nothing in it.
pub fn note(own: &[Own], told: &Told<'_>) -> String {
    note_with(own, told, None)
}

fn note_with(own: &[Own], told: &Told<'_>, mind: Option<&Mind>) -> String {
    // Words of a care turn, and the lamp's answers to them, are whoever's said them to tell: one entry
    // stands for them all, before somebody else.
    let mut stands: Vec<Sayer> = Vec::new();
    let asked = just_said(own, told, mind)
        .map(|(_, said)| said)
        .filter(|said| is_question(said));
    let lines = own.iter().filter_map(|line| {
        let in_need = mind.and_then(|mind| mind.said_in_need(&line.of));
        let Some(by) = in_need else {
            let mut words = own_line(line, told, mind);
            if asked.is_some_and(|asked| std::ptr::eq(asked, line)) {
                words.push('\n');
                let a_skills = mind.is_some_and(|mind| mind.held.skill_of(&line.of).is_some());
                words.push_str(&match a_skills {
                    true => ASKED.replacen(ELSE, &format!("{A_SKILL_ASKED}{ELSE}"), 1),
                    false => ASKED.to_owned(),
                });
            }
            return Some((line.ago, words));
        };
        match is_now(&by, told) {
            Some(false) if stands.contains(&by) => None,
            Some(false) => {
                stands.push(by);
                Some((line.ago, crate::care::TALKED_WITH.to_owned()))
            }
            None if line.theirs => {
                let words = own_line(line, told, mind);
                Some((line.ago, format!("{words}{}", crate::care::IF_ANOTHER)))
            }
            _ => Some((line.ago, own_line(line, told, mind))),
        }
    });
    let mut all: Vec<(Duration, String)> = lines.chain(happened(own, told, mind)).collect();
    // Who was here says itself from when to when.
    let list = told.world.and_then(|world| world.get("happened"));
    let list = list.and_then(|list| WorldHappened::deserialize(list).ok());
    let stays = (list.iter()).flat_map(|list| crate::stays::told(list, told));
    let mut stays: Vec<(Duration, String)> = stays
        .map(|(at_us, words)| {
            (
                Duration::from_micros(told.now_us.saturating_sub(at_us)),
                words,
            )
        })
        .collect();
    if all.is_empty() && stays.is_empty() {
        return String::new();
    }
    all.sort_by_key(|(ago, _)| std::cmp::Reverse(*ago));
    stays.sort_by_key(|(ago, _)| std::cmp::Reverse(*ago));
    let mut text = String::from("\n\nWhat was said and what happened lately, oldest first");
    if all.iter().any(|(_, words)| words.starts_with(SOMEONE)) {
        text.push_str(
            " (\"someone said\" is whoever you can't tell by their face: the one here now, or another)",
        );
    }
    text.push(':');
    let mut stays = stays.into_iter().peekable();
    for (since, words) in all {
        while let Some((_, stay)) = stays.next_if(|(began, _)| *began >= since) {
            text.push_str(&format!("\n- {stay}"));
        }
        text.push_str(&format!("\n- {}, {words}", ago(since)));
    }
    for (_, stay) in stays {
        text.push_str(&format!("\n- {stay}"));
    }
    text
}

/// The lamp's own words, heard to their end, when they were the last thing said before the one who speaks now, and not
/// known to have been for somebody else; with the line they came after, when it is known to be of the same one. None
/// with anybody's hard words among them: then it may have to ask.
fn just_said<'a>(
    own: &'a [Own],
    told: &Told<'_>,
    mind: Option<&Mind>,
) -> Option<(Option<&'a Own>, &'a Own)> {
    let hard = |line: &Own| mind.is_some_and(|mind| mind.said_in_need(&line.of).is_some());
    if !told.spoke || own.iter().any(hard) {
        return None;
    }
    let last = own.iter().rev().min_by_key(|line| line.ago)?;
    let before = (own.iter().rev().filter(|line| line.theirs)).min_by_key(|line| line.ago);
    let anothers = before.is_some_and(|line| is_now(&line.by, told) == Some(false));
    let words = before.filter(|line| !line.as_is && is_now(&line.by, told) == Some(true));
    let whole = last.lamps() && !last.cut && !last.as_is && !last.text.trim().is_empty();
    (whole && !anothers).then_some((words, last))
}

/// Whether `line` is the lamp's, heard to its end, and ends by asking something.
fn is_question(line: &Own) -> bool {
    line.lamps() && !line.cut && asks(&line.text)
}

/// Whether what the lamp said ends by asking them something.
pub(crate) fn asks(said: &str) -> bool {
    said.trim_end().ends_with('?')
}

fn own_line(line: &Own, told: &Told<'_>, mind: Option<&Mind>) -> String {
    if line.as_is {
        return line.text.clone();
    }
    let words = quoted(&line.text);
    if !line.theirs {
        let from = mind.map_or(crate::held::CameFrom::Itself, |mind| {
            mind.held.came_from(&line.of)
        });
        let waits = mind.is_some_and(|mind| mind.held.waits(&line.of, line.ago, told.world));
        let unheard = if waits && !told.private_room {
            String::new()
        } else {
            quoted(&line.unheard)
        };
        let said = crate::held::you_said_from(from, &words, &unheard, line.cut);
        let said = match is_question(line) {
            true => said.replacen("you said: ", "you asked: ", 1),
            false => said,
        };
        // Told apart from its own words: "stop that" is said of what a skill does, and by its name it is turned off.
        return match mind.and_then(|mind| mind.held.skill_of(&line.of)) {
            Some(skill) => {
                let why = mind.and_then(|mind| mind.held.why_it_did(&line.of));
                let why = why.map_or(String::new(), |why| {
                    format!(". Why you did it then: {}", in_a_row(&why))
                });
                format!("{said} (one of your skills: {skill}){why}")
            }
            None => said,
        };
    }
    format!("{}: \"{words}\"", they_said(&line.by, told))
}

/// Another's words than the one's speaking now only when their faces or names say so
/// ([`Sayer::is`]).
fn they_said(by: &Sayer, told: &Told<'_>) -> &'static str {
    let gone = |n: u64| {
        let list = |at: &str| told.world.and_then(|world| world.pointer(at)?.as_array());
        let has =
            |at: &str, is: &dyn Fn(&Value) -> bool| list(at).is_some_and(|all| all.iter().any(is));
        has("/happened/entries", &|one| {
            one["kind"] == "face_gone" && one["face"]["n"] == n
        }) && !has("/people", &|one| one["face"]["n"] == n)
    };
    match is_now(by, told) {
        None if by.face_n.is_some_and(gone) => SOMEONE_GONE,
        Some(true) => THEY,
        Some(false) => "another person, not the one speaking to you now, said",
        None => SOMEONE,
    }
}

/// Whether `who` is the one speaking now; none when nobody can tell.
fn is_now(who: &Sayer, told: &Told<'_>) -> Option<bool> {
    who.is(told.now?, told.world)
}

pub(crate) fn quoted(words: &str) -> String {
    let words: String = words.trim().chars().take(OWN_CHARS).collect();
    in_a_row(&words)
}

pub(crate) fn in_a_row(words: &str) -> String {
    words.trim().replace('"', "'").replace(['\n', '\r'], " ")
}

/// What `world/state` has beside the mind's `own` lines, each with how long ago. What came at one
/// moment is one entry: somebody came, and their face was known.
fn happened(own: &[Own], told: &Told<'_>, mind: Option<&Mind>) -> Vec<(Duration, String)> {
    let list = told.world.and_then(|world| world.get("happened"));
    let Some(list) = list.and_then(|list| WorldHappened::deserialize(list).ok()) else {
        return Vec::new();
    };
    let mut all: Vec<(u64, String)> = Vec::new();
    for entry in &list.entries {
        if entry.at_us <= told.forgot_us || crate::stays::is_of_a_stay(entry.kind) {
            continue;
        }
        let Some(words) = in_words(entry, &list, own, told, mind) else {
            continue;
        };
        match all.last_mut() {
            Some((at, before)) if *at == entry.at_us => {
                before.push_str("; ");
                before.push_str(&words);
            }
            _ => all.push((entry.at_us, words)),
        }
    }
    let since = |at: u64| Duration::from_micros(told.now_us.saturating_sub(at));
    all.into_iter()
        .map(|(at, words)| (since(at), words))
        .collect()
}

fn in_words(
    entry: &Happened,
    list: &WorldHappened,
    own: &[Own],
    told: &Told<'_>,
    mind: Option<&Mind>,
) -> Option<String> {
    let id = entry.r#ref.as_deref();
    if let Some(line) = &entry.heard {
        let words = line.words.as_deref().filter(|_| !line.care)?;
        // A newer one the mind has itself is told as its own.
        let since = Duration::from_micros(told.now_us.saturating_sub(entry.at_us));
        let called = called_by(entry, line, list);
        let why = called.and_then(|call| call.why);
        let confirmed = mind
            .zip(id)
            .is_some_and(|(mind, id)| mind.name_in(id, words, why));
        let words = crate::call::addressed(words, confirmed);
        // The mind may already have the verdict while the world's copy is still unjudged.
        let has = |line: &Own| {
            since < OWN_KEEPS
                && line.theirs
                && (id.is_some_and(|id| line.of.iter().any(|known| known == id))
                    || line.text.trim() == words.trim())
        };
        if id.is_some_and(|id| told.answering.contains(&id)) || own.iter().any(has) {
            return None;
        }
        let to_it = list.to_the_lamp(entry);
        let mut by = of_entry(entry, line.face.as_deref(), told.world);
        if since >= OWN_KEEPS {
            // The eyes begin their ids anew when they start again, so who said it then goes by name.
            by = Sayer::default();
        }
        by.person = by.person.or_else(|| line.person.clone());
        let lately_to_it = to_it == Some(true) && since < OWN_KEEPS;
        if !(told.private_room || lately_to_it || is_now(&by, told) == Some(true)) {
            return None;
        }
        return Some(format!(
            "{}{}: \"{}\"",
            they_said(&by, told),
            if to_it == Some(false) {
                ", not to you"
            } else {
                ""
            },
            quoted(&words)
        ));
    }
    if let Some(said) = &entry.said {
        // No words entered the mind's own list. Tell the event once at every age.
        if said.withheld == Some(pai_msgs::memory_record::Withheld::PrivateRead) {
            let cut = if said.cut { " (cut short)" } else { "" };
            return told.private_room.then(|| {
                format!(
                    "you read aloud from a private account with {}{cut}. The words are withheld",
                    said.app.as_deref().unwrap_or("a skill")
                )
            });
        }
        // The newer ones are the mind's own to tell, which knows what of them may be said again.
        let since = Duration::from_micros(told.now_us.saturating_sub(entry.at_us));
        let old = told.private_room && since >= OWN_KEEPS && !said.care && said.withheld.is_none();
        let cut = if said.cut { " (cut short)" } else { "" };
        let from = mind
            .zip(said.answers.as_ref())
            .map_or(crate::held::CameFrom::Itself, |(mind, line)| {
                mind.held.came_from(std::slice::from_ref(line))
            });
        let (you, it) = crate::held::you(from);
        return (old && !said.text.trim().is_empty())
            .then(|| format!("{you} said{it}: \"{}\"{cut}", quoted(&said.text)));
    }
    if let Some(sign) = &entry.sign {
        let lasted = Duration::from_micros(entry.at_us.saturating_sub(entry.since_us));
        return crate::sign::over(sign.what, &sign.looks, lasted);
    }
    if let Some(act) = &entry.went {
        return act_in_words(act, told).filter(|_| !told.deeds_apart);
    }
    use WorldEventKind::{Facing, FacingAway, MovedBack, Near};
    // How those in view stand and look now is said by `people`.
    if matches!(entry.kind, Facing | FacingAway | MovedBack | Near) {
        return None;
    }
    let mut words = entry.kind.in_words()?.to_owned();
    let long = match entry.kind {
        WorldEventKind::Muted | WorldEventKind::SlideShut => Some(SHUT.to_owned()),
        WorldEventKind::Unmuted => Some(shut_for(WorldEventKind::Muted, entry, list)),
        WorldEventKind::SlideOpen => Some(shut_for(WorldEventKind::SlideShut, entry, list)),
        _ => None,
    };
    if let Some(long) = long {
        words.push_str(&long);
    }
    Some(match is_now(&of_entry(entry, id, told.world), told) {
        Some(true) => format!("{words}: the one speaking to you now"),
        Some(false) => format!("{words}: not the one speaking to you now"),
        None => words,
    })
}

/// The mind's last word on `line`, which may have come later as an entry of its own; none while nobody has said.
fn called_by(
    entry: &Happened,
    line: &HappenedLine,
    list: &WorldHappened,
) -> Option<pai_msgs::Called> {
    let later = (list.entries.iter().rev())
        .filter(|one| one.r#ref.is_some() && one.r#ref == entry.r#ref)
        .find_map(|one| one.judged);
    later.or(line.called)
}

/// What the mute or the shut slide that ended with `entry` had been, and for how long when the list still has its
/// beginning, a `shut`.
fn shut_for(shut: WorldEventKind, entry: &Happened, list: &WorldHappened) -> String {
    let mut before = list.entries.iter().filter(|one| one.n < entry.n);
    let Some(began) = before.rfind(|one| one.kind == shut) else {
        return ", and until then you heard and saw nothing".to_owned();
    };
    let long = for_how_long(entry.at_us.saturating_sub(began.at_us));
    format!(", after {long} in which you heard and saw nothing")
}

/// Whose face `entry` is about: by the number `pai-world` wrote with it, since its `id` may be the
/// first one of somebody who came back under another.
fn of_entry(entry: &Happened, id: Option<&str>, world: Option<&Value>) -> Sayer {
    let Some(face) = entry.face else {
        return Sayer::seen(id, world);
    };
    Sayer {
        face: id.map(str::to_owned),
        face_n: Some(face.n),
        person: person_with(Some(face.n), world),
    }
}

/// The list is oldest first. Both accounts use the last end of this exact ask.
fn last_end<'a>(list: Option<&'a WorldHappened>, ask: &str) -> Option<&'a HappenedAct> {
    list?
        .entries
        .iter()
        .rev()
        .filter(|entry| entry.r#ref.as_deref() == Some(ask))
        .find_map(|entry| entry.went.as_ref())
}

/// How an act of the lamp's went, and whether a person had asked for it.
/// Nothing for its words, which are told as said.
fn act_in_words(act: &HappenedAct, told: &Told<'_>) -> Option<String> {
    if act.is_speech() {
        return None;
    }
    if let Some(sign) = sign_in_words(act) {
        return Some(sign);
    }
    let name = act.what.strip_prefix("act.").unwrap_or(&act.what);
    let why = (act.why.as_deref()).map_or_else(String::new, |why| format!(" ({why})"));
    let went = match act.outcome {
        _ if RobotOutcome::is_not_known(act.outcome, act.why.as_deref()) => {
            format!("nobody can tell whether your {name} was done")
        }
        Went::Did => match act.effect.and_then(pai_msgs::Effect::in_words) {
            Some(effect) => format!("you did {name}, {effect}"),
            None => format!("you did {name}"),
        },
        Went::Cut => format!("your {name} was cut short{why}"),
        Went::Failed => format!("your {name} didn't work{why}"),
        Went::Dropped => format!("your {name} didn't start{why}"),
    };
    let went = match Change::in_words(&act.changes) {
        Some(changes) => format!("{went} ({changes})"),
        None => went,
    };
    Some(if act.asked_by.is_some() {
        format!("{went}, which a person had asked for")
    } else if let Some(why) = own_reason(act, told) {
        format!("{went}, by yourself, as you thought: \"{why}\"")
    } else {
        went
    })
}

/// A sign the ring gave over its light, and what it was for. None of any other act.
fn sign_in_words(act: &HappenedAct) -> Option<String> {
    use pai_msgs::{ActRequest, Actor, SignMoves};
    let cause = act.cause.as_deref().filter(|_| act.who == Actor::Light)?;
    let sign = match cause {
        ActRequest::CALLED => "your ring got brighter, as somebody called you",
        ActRequest::TOUCHED => "your ring got brighter, as somebody touched you",
        ActRequest::NOTICED => "your ring got brighter, as you noticed somebody",
        ActRequest::STARTLED => "your ring flinched, as you started at a sudden sound",
        ActRequest::WAITS => {
            "a light went round your ring once, as you needed somebody's answer before you could go on with their work"
        }
        ActRequest::THINKS => "a point of light went round your ring, as you were thinking",
        _ => return None,
    };
    // At its brightest it has nowhere to go but down, and says so itself.
    let darker = (act.looks.as_ref()).is_some_and(|looks| looks.moves == SignMoves::Darker);
    let sign = match darker {
        true => sign.replace("got brighter", "got darker"),
        false => sign.to_owned(),
    };
    Some(match act.outcome {
        _ if RobotOutcome::is_not_known(act.outcome, act.why.as_deref()) => {
            format!("{sign}, but nobody can tell whether it showed")
        }
        Went::Did | Went::Cut => sign,
        Went::Failed | Went::Dropped => format!("{sign}, but it didn't show"),
    })
}

/// Why the thinking asked for `act`, in the words of the very step that did ([`pai_msgs::MindState::chose`]).
fn own_reason(act: &HappenedAct, told: &Told<'_>) -> Option<String> {
    let mind = crate::mind_in(told.world?)?;
    let why = (mind.chose.iter()).find(|why| Some(&why.step) == act.cause.as_ref())?;
    (why.notice.forgot_us.unwrap_or(0) >= told.forgot_us).then(|| in_a_row(&why.notice.what))
}

/// Whether what a call of `name` was asked is theirs who asked it: their wishes, what they had it keep, their jobs.
fn of_theirs_alone(name: &str) -> bool {
    name == crate::tasks::START_TASK || crate::acts::keeps(name)
}

/// One deed of an answer's, asked for by whoever speaks now (`theirs`) or by nobody knows whom, with its `end` once its
/// actor told that, or as the work it began `stands` now. What it was and what it is are its actor's words
/// ([`changed`]); one that doesn't say is told by its call.
fn deed_in_words(
    deed: &Deed,
    theirs: bool,
    end: Option<&HappenedAct>,
    stands: Option<&str>,
) -> String {
    let asked = match theirs {
        true => format!("as they asked (\"{}\")", quoted(&deed.words)),
        false => "as somebody asked".to_owned(),
    };
    // With its end told, or as work that the list has, nobody has to guess any more ([`crate::outcomes::not_known`]).
    let mut result = deed.result.clone();
    let lost = end.is_some_and(|end| RobotOutcome::is_not_known(end.outcome, end.why.as_deref()));
    if lost {
        result["ok"] = "maybe".into();
    } else if (end.is_some() || stands.is_some()) && crate::outcomes::is_open(&result) {
        crate::outcomes::settles(&mut result);
    }
    let result = &result;
    let field = |name: &str| {
        let found = [&result[name], &result["result"][name]]
            .into_iter()
            // A job tells more than a word there; how it stands is told beside it.
            .find(|value| !value.is_null() && !value.is_object())?;
        Some(found.as_str().map_or_else(|| found.to_string(), quoted))
    };
    // What was forgotten is told to nobody, not by its words either.
    let forgot = [crate::acts::FORGET, crate::acts::FORGET_ME].contains(&deed.call.name.as_str());
    let changes = changed(result, end).filter(|_| !forgot);
    let whole = changes.is_some();
    let thing = changes.or_else(|| field("thing").filter(|_| !forgot));
    let named = thing.is_some();
    let mut told = match thing {
        _ if forgot => format!("{asked}: {}", deed.call.name),
        Some(thing) => format!("{asked}: {thing}"),
        None => {
            let id = match &result["result"]["id"] {
                Value::Null => String::new(),
                id => format!(" (id {id})"),
            };
            format!("{asked}: {} {}{id}", deed.call.name, deed.call.args)
        }
    };
    match (field("was"), field("now")) {
        _ if forgot || whole => {}
        (Some(was), Some(now)) => told.push_str(&format!(", {was} -> {now}")),
        (Some(was), None) => told.push_str(&format!(", it was {was}")),
        // Without a thing it is a word to the model on work just begun, of that moment alone.
        (None, Some(now)) if named => told.push_str(&format!(", now {now}")),
        (None, _) => {}
    }
    let why = |why: Option<&str>| why.map_or_else(String::new, |why| format!(" ({why})"));
    let state = result["state"].as_str();
    // A job that was handed over, or whose report came first, is answered by its state alone, with no `ok`.
    let refused = result["ok"] != true && (!result["ok"].is_null() || state.is_none());
    let ended = match end.map(|end| (end.outcome, end.why.as_deref())) {
        _ if refused => match result["why"].as_str() {
            // By its code alone it reads as if this were being done.
            Some(crate::tasks::UNDER_WAY) => {
                "nothing new was begun, as what they had asked for before was the same work"
                    .to_owned()
            }
            Some(crate::tasks::UNCONFIRMED) => {
                "nothing new was begun, as they had asked for the same work before, and that isn't \
                 known to have begun"
                    .to_owned()
            }
            Some(crate::tasks::NOT_COMPARED) => {
                "not begun, as you couldn't tell whether it was the work going already".to_owned()
            }
            code => format!("not done{}", why(code)),
        },
        _ if stands.is_some() => stands.unwrap_or_default().to_owned(),
        Some((Went::Cut, code)) => format!("cut short{}", why(code)),
        Some((Went::Failed, code)) => format!("it didn't work{}", why(code)),
        Some((Went::Dropped, code)) => format!("it didn't start{}", why(code)),
        None if state.is_some_and(|state| state != "done") => {
            format!(
                "{}{}",
                state.unwrap_or_default(),
                why(result["why"].as_str())
            )
        }
        // Taken, and something is still wanted of them: which of two, or when.
        // A completed act's next field can be guidance for wording its answer.
        None if state != Some("done") && field("next").is_some() => "not done yet".to_owned(),
        Some((Went::Did, _)) | None => {
            let effect = end
                .and_then(|end| end.effect)
                .or_else(|| Effect::of_reply(result))
                .or_else(|| Effect::of_reply(&result["result"]));
            if effect.is_none()
                && (result["effect"] == crate::outcomes::UNMEASURED
                    || end.is_some_and(|act| crate::outcomes::volume(&act.what)))
            {
                return format!("{told}, done, {}", crate::outcomes::UNMEASURED);
            }
            match effect.and_then(Effect::in_words) {
                Some(effect) => format!("done, {effect}"),
                None => "done".to_owned(),
            }
        }
    };
    let ended = match result["ok"] == "maybe" {
        true if lost => "and nobody can tell whether it was done",
        true => "and nobody can tell yet whether it was done",
        false => &ended,
    };
    told.push_str(&format!(", {ended}"));
    told
}

/// Each thing one deed changed, what it was and what it is, in the words every act has ([`Change::in_words`]). The
/// answer to whoever asked says most, a timer's label too; an actor that knows only at the end says it there.
fn changed(result: &Value, end: Option<&HappenedAct>) -> Option<String> {
    let said = [result, &result["result"]]
        .into_iter()
        .map(Change::of_reply);
    let said = said.chain(end.map(|end| end.changes.clone()));
    let words = said.into_iter().find_map(|each| Change::in_words(&each))?;
    Some(in_a_row(&words))
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    /// `entries` as `world/state` has them, beside the one who speaks now (face `a`) and another (`b`).
    fn world(entries: &[Value]) -> Value {
        let entry = |(n, entry): (usize, &Value)| {
            let mut entry = entry.clone();
            entry["n"] = json!(n + 1);
            entry["since_us"] = entry["at_us"].clone();
            // As `pai-world` tells every judgment but a stop's, which a test gives itself.
            let called = [&entry["judged"], &entry["heard"]["called"]];
            let open = called.iter().find_map(|called| called["open"].as_bool());
            if let (Some(open), None) = (open, entry.get("to_the_lamp")) {
                entry["to_the_lamp"] = json!(open);
            }
            entry
        };
        let entries: Vec<Value> = entries.iter().enumerate().map(entry).collect();
        let world = json!({"people": [{"face": {"n": 1, "ids": ["a"]}}, {"face": {"n": 2, "ids": ["b"]}}],
            "happened": {"n": entries.len(), "entries": entries}});
        let read = WorldHappened::deserialize(&world["happened"]);
        assert!(read.is_ok(), "not as the world tells it: {read:?}");
        world
    }

    fn heard(at_s: u64, line: &str, words: &str, more: Value) -> Value {
        let mut heard = json!({"words": words, "faced": true});
        for (field, value) in more.as_object().into_iter().flatten() {
            heard[field] = value.clone();
        }
        json!({"kind": "heard", "at_us": at_s * S, "ref": line, "heard": heard})
    }

    fn went(at_s: u64, who: &str, what: &str, outcome: &str, more: Value) -> Value {
        let mut went = json!({"who": who, "what": what, "outcome": outcome});
        for (field, value) in more.as_object().into_iter().flatten() {
            went[field] = value.clone();
        }
        json!({"kind": "outcome", "at_us": at_s * S, "ref": "ask", "went": went})
    }

    fn told(own: &[Own], world: &Value, answering: &[&str], forgot_s: u64) -> String {
        let told = Told {
            now: Some(&Sayer::seen(Some("a"), Some(world))),
            world: Some(world),
            answering,
            spoke: false,
            forgot_us: forgot_s * S,
            private_room: true,
            now_us: 1_000 * S,
            deeds_apart: false,
            names: None,
        };
        note(own, &told)
    }

    /// It couldn't make out sounds, it could, and nobody says: only the first is told, as only that is known for certain
    /// (contract 0.497).
    #[test]
    fn that_it_couldnt_make_out_sounds_is_told_and_nothing_is_made_of_silence() {
        let words = |listening: Value| {
            let mut world = world(&[]);
            world["signals"]["listening"] = listening;
            crate::now::Now::of(&world).words(1_000 * S)
        };
        let couldnt = "You haven't been able to tell the sounds in the room for 3 min, as you have too much else to do. \
                       Whether there were any since, you don't know.";
        let told = words(json!({"since_us": 820 * S, "cannot": "busy"}));
        assert!(told.contains(couldnt), "{told}");
        for silent in [json!({"since_us": 400 * S}), Value::Null] {
            assert_eq!(words(silent), words(Value::Null));
        }
    }

    /// "What was that red light?", minutes later: how the ring looked, for how long and why, by the program that drew it.
    #[test]
    fn a_sign_that_is_over_is_told_with_how_it_looked_and_why() {
        let entry = json!({"n": 1, "kind": "sign", "at_us": 700 * S, "since_us": 520 * S,
            "sign": {"what": "slide", "looks": {"colour": "red", "moves": "breathes"}}});
        let world = json!({"at_us": 1_000 * S, "happened": {"n": 1, "entries": [entry]}});
        WorldHappened::deserialize(&world["happened"]).unwrap();
        let text = told(&[], &world, &[], 0);
        let red = "your ring slowly breathed red, for 3 min, as your privacy slide was shut, so you could neither hear nor see";
        assert!(text.contains(red), "{text}");
    }

    /// A sign is told by what it was for, and a move of the thinking's own by what it thought: neither as a bare name.
    /// A reason from before a forget is told to nobody, and an act somebody asked for is theirs.
    #[test]
    fn a_sign_and_a_move_of_its_own_are_told_with_what_they_were_for() {
        use pai_msgs::ActRequest;
        let world = json!({"signals": {"mind": {"at_us": 9, "thinking": true, "since_us": 1, "chose": [
            {"step": "r1-4", "at_us": 5, "what": "his hand on my head, warm; I lean in"}]}}});
        let words = |act: Value, forgot_us: u64| {
            let told = Told {
                world: Some(&world),
                forgot_us,
                ..Told::default()
            };
            act_in_words(&serde_json::from_value(act).unwrap(), &told).unwrap()
        };
        let light = |cause: &str, outcome: &str| {
            words(
                json!({"who": "light", "what": "light.warm", "outcome": outcome, "cause": cause}),
                0,
            )
        };
        for (cause, told) in [
            (
                ActRequest::CALLED,
                "your ring got brighter, as somebody called you",
            ),
            (
                ActRequest::TOUCHED,
                "your ring got brighter, as somebody touched you",
            ),
            (
                ActRequest::NOTICED,
                "your ring got brighter, as you noticed somebody",
            ),
            (
                ActRequest::STARTLED,
                "your ring flinched, as you started at a sudden sound",
            ),
            (
                ActRequest::WAITS,
                "a light went round your ring once, as you needed somebody's answer before you could go on with their work",
            ),
            (
                ActRequest::THINKS,
                "a point of light went round your ring, as you were thinking",
            ),
            ("l-1", "you did light.warm"),
        ] {
            assert_eq!(light(cause, "did"), told);
        }
        assert!(light(ActRequest::NOTICED, "dropped").ends_with(", but it didn't show"));
        let lost = |why: &str| {
            words(
                json!({"who": "light", "what": "light.warm", "outcome": "failed", "why": why,
                "cause": ActRequest::NOTICED}),
                0,
            )
        };
        assert!(lost("uncertain").ends_with(", but nobody can tell whether it showed"));
        assert!(lost("servo").ends_with(", but it didn't show"));
        // At its brightest the ring can only go down for a call, and the program that drew it says so.
        let darker = json!({"who": "light", "what": "light.warm", "outcome": "did", "cause": ActRequest::CALLED,
            "looks": {"moves": "darker"}});
        assert_eq!(
            words(darker, 0),
            "your ring got darker, as somebody called you"
        );
        let lean =
            json!({"who": "body", "what": "move.lean_in", "outcome": "did", "cause": "r1-4"});
        assert_eq!(
            words(lean.clone(), 0),
            "you did move.lean_in, by yourself, as you thought: \"his hand on my head, warm; I lean in\""
        );
        assert_eq!(words(lean.clone(), 6), "you did move.lean_in");
        let mut asked = lean;
        asked["asked_by"] = json!("l-1");
        assert_eq!(
            words(asked, 0),
            "you did move.lean_in, which a person had asked for"
        );
    }

    /// What it was is what "put it back" goes by; a part that doesn't say is told by its call.
    #[test]
    fn a_deed_is_told_with_whose_words_what_it_was_and_how_it_ended() {
        let deed = |name: &str, args: Value, result: Value| Deed {
            line: "l-1".into(),
            said_us: S,
            at_us: S,
            ask: "d-1-a1".into(),
            correction: None,
            by: Sayer::default(),
            words: "Go \"red\"".into(),
            call: crate::model::Call {
                id: "c-1".into(),
                name: name.into(),
                args,
            },
            result,
        };
        let end = |outcome: &str, why: Value| -> HappenedAct {
            let act = json!({"who": "light", "what": "light.red", "outcome": outcome, "why": why});
            serde_json::from_value(act).unwrap()
        };
        let red = |result: Value| deed("light", json!({"to": "red"}), result);
        let was = json!({"ok": true, "state": "done", "result":
            {"thing": "your light", "was": "white at level 3 of 5", "now": "red at level 3 of 5"}});
        assert_eq!(
            deed_in_words(&red(was.clone()), true, None, None),
            "as they asked (\"Go 'red'\"): your light: white at level 3 of 5 -> red at level 3 of 5, done"
        );
        let cut = deed_in_words(
            &red(was),
            false,
            Some(&end("cut", json!("outranked"))),
            None,
        );
        assert!(cut.starts_with("as somebody asked: your light: "), "{cut}");
        assert!(cut.ends_with(", cut short (outranked)"), "{cut}");
        for (result, told) in [
            (json!({"ok": true, "state": "done"}), "done"),
            (
                json!({"ok":true, "state":"done", "effect":"already",
                    "result":{"already":true, "next":"Nothing changed."}}),
                "done, and nothing changed: it was so already",
            ),
            (
                json!({"ok": true, "state": "done", "effect": "already"}),
                "done, and nothing changed: it was so already",
            ),
            (json!({"ok": false, "why": "held"}), "not done (held)"),
            // The code of it alone was told as "it is being done" (the test lamp, 27 Dec).
            (
                json!({"ok": false, "why": crate::tasks::UNDER_WAY}),
                "nothing new was begun, as what they had asked for before was the same work",
            ),
            (
                json!({"ok": false, "why": crate::tasks::NOT_COMPARED}),
                "not begun, as you couldn't tell whether it was the work going already",
            ),
            (
                json!({"ok": true, "state": "started", "now": "It goes on."}),
                "started",
            ),
            (
                json!({"ok": true, "result": {"next": "ask which"}}),
                "not done yet",
            ),
        ] {
            assert_eq!(
                deed_in_words(&red(result), false, None, None),
                format!("as somebody asked: light {{\"to\":\"red\"}}, {told}")
            );
        }
        // Nobody answered: its end settles it, and where the end can't tell either it stays open.
        let ended = |outcome: &str, why: Option<&str>| -> HappenedAct {
            serde_json::from_value(
                json!({"who": "light", "what": "light.red", "outcome": outcome, "why": why}),
            )
            .unwrap()
        };
        let open = crate::acts::not_taken("no_answer");
        for (end, told) in [
            (None, "not done (no_answer)"),
            (Some(ended("did", None)), "done"),
            (
                Some(ended("failed", Some("not_known"))),
                "and nobody can tell whether it was done",
            ),
            (
                Some(ended("failed", Some("servo"))),
                "it didn't work (servo)",
            ),
            (
                Some(ended("dropped", Some("no_answer"))),
                "it didn't start (no_answer)",
            ),
        ] {
            let words = deed_in_words(&red(open.clone()), false, end.as_ref(), None);
            assert!(words.ends_with(&format!(", {told}")), "{words}");
        }
        let begun = json!({"ok": true, "state": "started"});
        let work = deed_in_words(&red(begun), false, None, Some("failed"));
        assert!(work.ends_with(", failed"), "{work}");
        // A job's answer without `ok` is no refusal: it is told as the job stands, or by its own state until then.
        for (answer, stands, told) in [
            (
                json!({"state": "taken", "begun": null}),
                Some("done"),
                "done",
            ),
            (json!({"state": "taken", "begun": null}), None, "taken"),
            (
                json!({"state": "asked", "begun": null}),
                Some("under way"),
                "under way",
            ),
            (
                json!({"state": "done", "reported_separately": true}),
                None,
                "done",
            ),
            (
                json!({"state": "failed", "begun": false, "why": "folder_missing"}),
                None,
                "failed (folder_missing)",
            ),
            (
                json!({"ok": false, "state": "failed", "why": "away"}),
                None,
                "not done (away)",
            ),
            // Nobody answered for it, and the list of work has it by now: how it stands there is so.
            (
                json!({"ok": false, "state": "failed", "why": "no_answer"}),
                Some("under way"),
                "under way",
            ),
            (
                json!({"ok": false, "state": "failed", "why": "no_answer"}),
                None,
                "not done (no_answer)",
            ),
            (json!({}), None, "not done"),
        ] {
            let job = deed(crate::tasks::START_TASK, json!({}), answer);
            assert_eq!(
                deed_in_words(&job, false, None, stands),
                format!("as somebody asked: start_agent_task {{}}, {told}")
            );
        }
        let set = json!({"ok": true, "state": "done", "result": {"id": 12, "was": 60, "now": 50}});
        let told = deed_in_words(
            &deed("set_timer", json!({}), set.clone()),
            false,
            None,
            None,
        );
        assert_eq!(
            told,
            "as somebody asked: set_timer {} (id 12), 60 -> 50, done"
        );
        // Two switches at once, one of them off before: each says what it was.
        let both = json!({"ok": true, "state": "done", "result": {"changes": [
            {"thing": "bedtime-morning skill", "was": "on", "now": "off", "kept": true},
            {"thing": "sit-back skill", "was": "off", "now": "off", "kept": true},
            {"thing": "breaks skill", "was": "on", "now": "off", "kept": false}]}});
        let told = deed_in_words(&deed("turn_skills", json!({}), both), false, None, None);
        assert_eq!(
            told,
            "as somebody asked: bedtime-morning skill: on -> off; sit-back skill: off as before; \
             breaks skill: on -> off, until you start again, done, but only a part of it changed"
        );
        // Known only at its end, and a number as it is; the answer to who asked goes before it.
        let mut quieter = end("did", Value::Null);
        quieter.changes = vec![Change {
            thing: "your voice's volume".into(),
            was: pai_msgs::State::Number(60),
            now: pai_msgs::State::Number(40),
            kept: None,
        }];
        let volume = |result: Value| deed("set_setting", json!({"volume": 40}), result);
        let told = |result| deed_in_words(&volume(result), false, Some(&quieter), None);
        assert_eq!(
            told(json!({"ok": true, "state": "started"})),
            "as somebody asked: your voice's volume: 60 -> 40, done"
        );
        let answered = json!({"ok": true, "result": {"thing": "volume", "was": 55, "now": 40}});
        assert_eq!(told(answered), "as somebody asked: volume: 55 -> 40, done");
        // Another's wish is told as done, the light's state to everybody.
        assert!(of_theirs_alone("from_now_on") && of_theirs_alone("remember"));
        assert!(of_theirs_alone(crate::tasks::START_TASK) && !of_theirs_alone("light"));
        // What they asked to be rid of isn't kept in the list of it.
        let forgot = deed("forget", json!({"words": "my divorce"}), set);
        assert_eq!(
            deed_in_words(&forgot, false, None, None),
            "as somebody asked: forget, done"
        );
    }

    #[test]
    fn the_deeds_are_read_anew_in_their_place() {
        let mut system = json!({"role": "system", "content": "You are Lamp."});
        let list = |what: &str| format!("{DEEDS}\n- 2 s ago, you did {what}");
        renew(&mut system, &list("nod"));
        renew(&mut system, &list("sway"));
        assert_eq!(system["content"], format!("You are Lamp.{}", list("sway")));
        renew(&mut system, "");
        assert_eq!(system["content"], "You are Lamp.");
    }

    /// "Did you turn it down?" is answered by what came of it, not by its having been asked.
    #[test]
    fn the_speakers_level_is_an_act_even_when_its_words_are_told_elsewhere() {
        let turn = |at, what, was: u8, now: u8| {
            went(
                at,
                "voice",
                what,
                "did",
                json!({"effect":"changed", "changes":[{"thing":"your volume", "was":was, "now":now}]}),
            )
        };
        let room = world(&[
            went(980, "voice", "say.mind", "did", json!({})),
            turn(981, "set_setting.volume", 60, 40),
            went(982, "voice", "talk", "did", json!({})),
            went(983, "voice", "talk", "dropped", json!({"why":"late"})),
            turn(984, "volume_down", 40, 20),
        ]);
        let words = told(&[], &room, &[], 0);
        assert!(words.contains("your volume: 60 -> 40"), "{words}");
        assert!(words.contains("your volume: 40 -> 20"), "{words}");
        assert!(!words.contains("say.mind"), "{words}");
        assert!(!words.contains("talk"), "{words}");
    }

    #[test]
    fn an_act_that_changed_nothing_is_told_so() {
        let dimmer = |effect: Value| {
            let world = world(&[went(990, "light", "light.dimmer", "did", effect)]);
            told(&[], &world, &[], 0)
        };
        for (effect, behind) in [
            (json!({}), ""),
            (json!({"effect": "changed"}), ""),
            (
                json!({"effect": "already"}),
                ", and nothing changed: it was so already",
            ),
            (
                json!({"effect": "changed", "changes": [{"thing": "your light",
                    "was": "white at level 3 of 5", "now": "white at level 2 of 5"}]}),
                " (your light: white at level 3 of 5 -> white at level 2 of 5)",
            ),
        ] {
            let told = dimmer(effect);
            let line = format!("you did light.dimmer{behind}\n");
            assert!(format!("{told}\n").contains(&line), "{told}");
        }
    }

    #[test]
    fn a_private_read_is_a_fact_at_every_age_and_never_quoted_as_words() {
        for age in [5, 60, 590, 610] {
            for cut in [false, true] {
                let world = world(&[json!({"kind":"said","at_us":(1000-age)*S,
                  "said":{"by":"skill","app":"morning-mail","text":"","withheld":"private_read","cut":cut}})]);
                let text = told(&[], &world, &[], 0);
                assert_eq!(text.matches("morning-mail").count(), 1, "{text}");
                assert!(text.contains("The words are withheld"), "{text}");
                assert_eq!(text.contains("(cut short)"), cut);
                assert!(!text.contains("you said"));
                assert!(!told(&[], &world, &[], 999).contains("morning-mail"));
            }
        }
    }

    #[test]
    fn what_happened_is_told_with_its_age_and_whether_a_person_asked() {
        let open = json!({"called": {"open": true, "why": "for_me"}, "face": "a"});
        let world = world(&[
            json!({"kind": "arrived", "at_us": 100 * S}),
            json!({"kind": "face_came", "at_us": 100 * S, "ref": "b"}),
            json!({"kind": "sudden_sound", "at_us": 400 * S}),
            heard(700, "l-1", "Dance for me", open),
            went(
                760,
                "body",
                "act.dance",
                "cut",
                json!({"cause": "l-1", "asked_by": "l-1", "why": "user_interrupted"}),
            ),
            // A nod in the answer to that line: its own.
            went(750, "body", "act.nod", "did", json!({"cause": "l-1"})),
            went(820, "body", "act.stretch", "did", json!({})),
            went(830, "voice", "say", "did", json!({})),
            heard(
                940,
                "l-2",
                "Close the \"window\"",
                json!({"face": "b", "called": {"open": false}}),
            ),
        ]);
        let told = told(&[], &world, &[], 0);
        let lines: Vec<&str> = told.trim().lines().collect();
        assert_eq!(
            lines,
            [
                "What was said and what happened lately, oldest first:",
                "- since 15 min ago, somebody else, a stranger to you, is here",
                "- 10 min ago, there was a sudden sound",
                "- 5 min ago, they said: \"Dance for me\"",
                "- 4 min ago, you did nod",
                "- 4 min ago, your dance was cut short (user_interrupted), which a person had asked for",
                "- 3 min ago, you did stretch",
                "- 1 min ago, another person, not the one speaking to you now, said, not to you: \
                 \"Close the 'window'\"",
            ]
        );
    }

    #[test]
    fn what_may_not_be_told_or_is_told_elsewhere_is_left_out() {
        let said = |at_s: u64, text: &str, more: Value| {
            let mut said = json!({"text": text, "by": "lamp"});
            for (field, value) in more.as_object().into_iter().flatten() {
                said[field] = value.clone();
            }
            json!({"kind": "said", "at_us": at_s * S, "ref": "d-1", "said": said})
        };
        let world = world(&[
            json!({"kind": "sudden_sound", "at_us": 40 * S}),
            said(100, "an old one", json!({})),
            said(110, "a tender one", json!({"care": true})),
            said(120, "a code", json!({"withheld": "sign_in"})),
            said(900, "a new one", json!({})),
            heard(910, "l-1", "I feel awful", json!({"care": true})),
            heard(920, "l-2", "What time is it?", json!({})),
            heard(990, "l-3", "And now?", json!({})),
            heard(991, "l-4", "Hey Lynn", json!({})),
            json!({"kind": "facing", "at_us": 995 * S, "ref": "a"}),
        ]);
        let own = [Own {
            ago: Duration::from_secs(80),
            theirs: true,
            by: Sayer::default(),
            text: "What time is it?".to_owned(),
            cut: false,
            as_is: false,
            of: Vec::new(),
            unheard: String::new(),
        }];
        let corrected = Own {
            text: "Hey Lamp".into(),
            of: vec!["l-4".into()],
            ..own[0].clone()
        };
        let text = told(&[own[0].clone(), corrected], &world, &["l-3"], 50);
        assert!(!text.contains("Lynn"));
        assert_eq!(text.matches("Hey Lamp").count(), 1);
        let told = told(&own, &world, &["l-3", "l-4"], 50);
        assert_eq!(
            told,
            "\n\nWhat was said and what happened lately, oldest first (\"someone said\" is \
             whoever you can't tell by their face: the one here now, or another):\n\
             - 15 min ago, you said: \"an old one\"\n- 1 min ago, someone said: \"What time is it?\""
        );
    }

    #[test]
    fn outside_a_private_room_words_not_said_to_it_or_long_ago_are_for_whoever_said_them() {
        let ana = "p-0123456789abcdef";
        let by = |face: &str, open: bool| match open {
            true => json!({"face": face, "called": {"open": true, "why": "for_me"}}),
            false => json!({"face": face, "called": {"open": false}}),
        };
        let mut mine = by("a", true);
        mine["person"] = json!(ana);
        let mut world = world(&[
            heard(100, "l-1", "theirs, long ago", by("b", true)),
            heard(110, "l-2", "mine, long ago", mine),
            json!({"kind": "sudden_sound", "at_us": 400 * S}),
            heard(900, "l-3", "theirs, to nobody here", by("b", false)),
            heard(910, "l-4", "nobody knows whose", by("c", false)),
            heard(920, "l-5", "theirs, to the lamp", by("b", true)),
        ]);
        world["people"][0]["person"] = json!(ana);
        let words = |now: &Sayer, private_room: bool| {
            let told = Told {
                now: Some(now),
                world: Some(&world),
                now_us: 1_000 * S,
                private_room,
                ..Told::default()
            };
            let told = note(&[], &told);
            let said = told.lines().filter_map(|line| line.split('"').nth(1));
            assert!(told.contains("there was a sudden sound"));
            said.filter(|said| *said != "someone said")
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let speaks = Sayer::seen(Some("a"), Some(&world));
        assert_eq!(
            words(&speaks, false),
            ["mine, long ago", "theirs, to the lamp"]
        );
        assert_eq!(words(&Sayer::default(), false), ["theirs, to the lamp"]);
        assert_eq!(words(&speaks, true).len(), 5);
    }

    /// A remark goes by the language of the one it is for: another's line shows none of theirs, and
    /// one of nobody known may be theirs. What they said to the lamp long ago counts by their name.
    #[test]
    fn another_persons_line_shows_nothing_of_the_language_of_who_is_here() {
        let ana = "p-0123456789abcdef";
        let mut world = world(&[json!({"kind": "face_gone", "at_us": 950 * S, "face": {"n": 2}})]);
        world["people"].as_array_mut().unwrap().truncate(1);
        world["people"][0]["person"] = json!(ana);
        let here = Sayer::alone(Some(&world));
        let of = |face_n: Option<u64>, person: Option<&str>| Own {
            ago: Duration::from_secs(60),
            theirs: true,
            by: Sayer {
                face: None,
                face_n,
                person: person.map(str::to_owned),
            },
            text: "Mẹ đi chợ nhé".into(),
            cut: false,
            as_is: false,
            of: Vec::new(),
            unheard: String::new(),
        };
        let shows = |own: Own| has_theirs(&[own], &here, Some(&world), 0);
        assert!(shows(of(Some(1), None)) && shows(of(None, None)));
        assert!(!shows(of(Some(2), None)) && !shows(of(None, Some("p-fedcba9876543210"))));
        let mine = json!({"person": ana, "called": {"open": true, "why": "for_me"}});
        let entry = heard(100, "l-1", "Chào bạn", mine);
        world["happened"]["entries"] = json!([entry]);
        world["happened"]["entries"][0]["n"] = json!(1);
        world["happened"]["entries"][0]["since_us"] = json!(100 * S);
        world["happened"]["n"] = json!(1);
        assert!(has_theirs(&[], &here, Some(&world), 0));
        assert!(!has_theirs(&[], &here, Some(&world), 200 * S));
    }

    #[test]
    fn a_question_of_its_own_is_told_as_one_and_that_it_asks_nothing_now_only_when_they_answer_it()
    {
        let world = world(&[]);
        let line = |ago: u64, theirs: bool, face: &str, text: &str| Own {
            ago: Duration::from_secs(ago),
            theirs,
            by: match theirs {
                true => Sayer::seen(Some(face), Some(&world)),
                false => Sayer::default(),
            },
            text: text.to_owned(),
            cut: false,
            as_is: false,
            of: Vec::new(),
            unheard: String::new(),
        };
        let told = |own: &[Own], spoke: bool| {
            let now = Sayer::seen(Some("a"), Some(&world));
            let told = Told {
                now: Some(&now),
                world: Some(&world),
                spoke,
                ..Told::default()
            };
            note(own, &told)
        };
        let first = line(20, true, "a", "I bought a plant.");
        let asked = line(9, false, "", "Ooh! What kind?");
        let both = [first.clone(), asked.clone()];
        assert_eq!(
            told(&both, true),
            format!(
                "\n\nWhat was said and what happened lately, oldest first:\n\
                 - 20 s ago, they said: \"I bought a plant.\"\n\
                 - 9 s ago, you asked: \"Ooh! What kind?\"\n{ASKED}"
            )
        );
        // A program's note, or somebody who may be hurt: the question is told, and it may ask.
        let text = told(&both, false);
        assert!(
            text.contains("you asked:") && !text.contains(ASKED),
            "{text}"
        );
        let without = [
            // Somebody else had been asked.
            vec![line(20, true, "b", "I bought a plant."), asked.clone()],
            // Taken up since, by them or by itself.
            vec![asked.clone(), line(3, true, "a", "A fern.")],
            vec![asked.clone(), line(3, false, "", "I like ferns.")],
            // Cut short, they may not have heard that it asked.
            vec![Own {
                cut: true,
                ..asked.clone()
            }],
        ];
        for own in without {
            let text = told(&own, true);
            assert!(!text.contains(ASKED), "{text}");
        }
    }

    #[test]
    fn the_worlds_verdict_alone_does_not_identify_a_word() {
        let world = world(&[
            heard(900, "l-1", "Hey Lynn", json!({})),
            json!({"kind": "judged", "at_us": 901 * S, "ref": "l-1", "judged": {"open": true, "why": "name"}}),
            heard(
                910,
                "l-2",
                "Hey Lynn, can you pass me that?",
                json!({"called": {"open": false}}),
            ),
            heard(
                920,
                "l-3",
                "Hey Helen",
                json!({"called": {"open": true, "why": "name"}}),
            ),
        ]);
        let text = told(&[], &world, &[], 0);
        assert!(!text.contains("Hey Lamp"), "{text}");
        assert_eq!(text.matches("Lynn").count(), 2, "{text}");
        assert!(text.contains("not to you: \"Hey Lynn, can you pass me that?\""));
        assert!(text.contains("Helen"));
    }

    #[test]
    fn whom_a_line_was_said_to_is_the_minds_last_word_which_may_come_later() {
        let judged = |at_s: u64, line: &str, called: Value| json!({"kind": "judged", "at_us": at_s * S, "ref": line, "judged": called});
        let world = world(&[
            heard(900, "l-1", "Dance for me", json!({"face": "a"})),
            judged(901, "l-1", json!({"open": true, "why": "for_me"})),
            heard(910, "l-2", "Pass the salt", json!({"face": "a"})),
            judged(911, "l-2", json!({"open": false})),
            heard(920, "l-3", "What about you?", json!({"face": "a"})),
        ]);
        let told = told(&[], &world, &[], 0);
        let lines: Vec<&str> = told.trim().lines().skip(1).collect();
        assert_eq!(
            lines,
            [
                "- 1 min ago, they said: \"Dance for me\"",
                "- 1 min ago, they said, not to you: \"Pass the salt\"",
                "- 1 min ago, they said: \"What about you?\"",
            ]
        );
    }

    /// A stop opens nothing, and it was for the lamp all the same: it isn't told as one for somebody else, wherever its
    /// verdict stands. Of a line that opened nothing and says no more nobody claims either.
    #[test]
    fn a_stop_was_for_the_lamp_though_it_opened_nothing() {
        let closed = json!({"called": {"open": false}});
        let mut within = heard(900, "l-1", "Stop.", closed.clone());
        within["to_the_lamp"] = json!(true);
        let mut later =
            json!({"kind": "judged", "at_us": 911 * S, "ref": "l-2", "judged": {"open": false}});
        later["to_the_lamp"] = json!(true);
        let mut unsaid = heard(920, "l-3", "Wait.", closed.clone());
        unsaid["to_the_lamp"] = Value::Null;
        let world = world(&[
            within,
            heard(910, "l-2", "Hold on.", json!({})),
            later,
            unsaid,
            heard(930, "l-4", "Pass the salt.", closed),
        ]);
        let told = told(&[], &world, &[], 0);
        let theirs = told.matches("not to you").count();
        assert_eq!(theirs, 1, "{told}");
        assert!(told.contains("not to you: \"Pass the salt.\""), "{told}");
    }

    #[test]
    fn words_of_long_ago_are_somebodys_by_their_name_alone() {
        let ana = "p-0123456789abcdef";
        let mut world = world(&[
            heard(
                100,
                "l-1",
                "with her name",
                json!({"face": "z", "person": ana}),
            ),
            heard(110, "l-2", "by an id given again", json!({"face": "a"})),
        ]);
        world["people"][0]["person"] = json!(ana);
        let told = told(&[], &world, &[], 0);
        assert!(told.contains("they said: \"with her name\""), "{told}");
        assert!(
            told.contains("someone said: \"by an id given again\""),
            "{told}"
        );
    }

    #[test]
    fn how_long_they_were_away_or_it_was_muted_and_that_a_face_has_gone_is_told() {
        let mut world = world(&[
            json!({"kind": "muted", "at_us": 100 * S}),
            json!({"kind": "unmuted", "at_us": 400 * S}),
            heard(
                500,
                "l-1",
                "Is nobody here?",
                json!({"face": "c", "called": {"open": false}}),
            ),
            json!({"kind": "face_gone", "at_us": 510 * S, "ref": "c", "face": {"n": 3}}),
            json!({"kind": "known", "at_us": 940 * S, "ref": "first", "face": {"n": 1, "away_s": 1_501}}),
            json!({"kind": "known", "at_us": 950 * S, "ref": "b"}),
        ]);
        // By the number alone, as the lamp has it: who left has no id in `people` any more.
        world["happened"]["entries"][2]["face"] = json!({"n": 3});
        let told = told(&[], &world, &[], 0);
        let lines: Vec<&str> = told.trim().lines().skip(1).collect();
        assert_eq!(
            lines,
            [
                "- 15 min ago, you were muted, and from then on you heard and saw nothing",
                "- 10 min ago, you were unmuted, after 5 min in which you heard and saw nothing",
                "- 8 min ago, someone, whose face has gone out of view since, said, not to you: \
                 \"Is nobody here?\"",
                "- until 8 min ago, somebody was here; you can't tell whether it was the one speaking to you now",
                "- since 1 min ago, the one speaking to you now is here",
                "- since 50 s ago, somebody else, a stranger to you, is here",
            ]
        );
    }

    /// They left when they were last there, and not a minute and more later, as it was told.
    #[test]
    fn a_leaving_is_as_old_as_the_last_sign_of_them() {
        let mut world = world(&[
            json!({"kind": "face_gone", "at_us": 702 * S}),
            json!({"kind": "sudden_sound", "at_us": 760 * S}),
            json!({"kind": "left", "at_us": 780 * S}),
        ]);
        world["happened"]["entries"][2]["since_us"] = json!(700 * S);
        let told = told(&[], &world, &[], 0);
        let lines: Vec<&str> = told.trim().lines().skip(1).collect();
        assert_eq!(lines.len(), 2, "{told}");
        assert!(
            lines[0].starts_with("- until 5 min ago, somebody was here"),
            "{told}"
        );
        assert!(lines[1].contains("sudden sound"), "{told}");
    }

    /// The slide shuts what a mute does. One that began before the list does says so too, only not for how long.
    #[test]
    fn that_it_heard_and_saw_nothing_is_told_of_the_slide_and_without_a_beginning() {
        let world = world(&[
            json!({"kind": "unmuted", "at_us": 100 * S}),
            json!({"kind": "slide_shut", "at_us": 400 * S}),
            json!({"kind": "slide_open", "at_us": 700 * S}),
        ]);
        let told = told(&[], &world, &[], 0);
        let lines: Vec<&str> = told.trim().lines().skip(1).collect();
        assert_eq!(
            lines,
            [
                "- 15 min ago, you were unmuted, and until then you heard and saw nothing",
                "- 10 min ago, your slide was shut, and from then on you heard and saw nothing",
                "- 5 min ago, your slide was opened, after 5 min in which you heard and saw nothing",
            ]
        );
    }

    /// Through `pai-world` itself, as on a lamp: somebody it knows comes, is away for 25 minutes and
    /// comes back under a new id of the eyes. `known` names them by their first id both times.
    #[test]
    fn who_comes_back_under_a_new_id_is_told_with_how_long_they_were_away() {
        let mut lamp = pai_world::World::new();
        let begun = 10_000 * S;
        let mut second = |at_s: u64, face: Option<&str>| {
            let at = begun + at_s * S;
            let presence = json!({"someone": true, "nobody_s": 0});
            lamp.presence(&serde_json::from_value(presence).unwrap(), at);
            let faces: Vec<Value> = face
                .iter()
                .map(|id| {
                    json!({"id": id, "xmin": 0.3, "ymin": 0.1, "xmax": 0.5, "ymax": 0.4,
                        "confidence": 0.9, "yaw": null, "facing": true})
                })
                .collect();
            lamp.look(serde_json::from_value(json!({"faces": faces})).unwrap(), at);
            let known = face.map(|face| pai_world::known::KnownFace {
                face: face.into(),
                person: "p-0123456789abcdef".into(),
            });
            lamp.known_faces(known.into_iter().collect());
            serde_json::to_value(lamp.view(at, false)).unwrap()
        };
        for s in 0..5 {
            second(s, None);
        }
        for s in 5..60 {
            second(s, Some("f1"));
        }
        for s in 60..1_560 {
            second(s, None);
        }
        let mut world = Value::Null;
        for s in 1_560..1_580 {
            world = second(s, Some("f9"));
        }
        let told = Told {
            now: Some(&Sayer::seen(Some("f9"), Some(&world))),
            world: Some(&world),
            answering: &[],
            spoke: false,
            forgot_us: 0,
            private_room: true,
            now_us: begun + 1_579 * S,
            deeds_apart: false,
            names: None,
        };
        let note = note(&[], &told);
        let stays: Vec<&str> = note.trim().lines().skip(1).collect();
        assert_eq!(
            stays,
            [
                "- from 26 to 25 min ago, the one speaking to you now was here",
                "- from 25 min to 19 s ago, nobody was here that you saw",
                "- since 19 s ago, the one speaking to you now is here again",
            ]
        );
    }
}
