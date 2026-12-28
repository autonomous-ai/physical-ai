//! It says it and doesn't do it: "Okay, I'll remind you at nine", and no reminder was set (the lamp, 26 Dec, #12992).
//! The model writes its words first, and nothing showed it that they had done nothing. So an answer that called no
//! function goes on by one ask, as after any function: its own words, and behind them what was really done. Counted on
//! `deepseek-flash` with a full day, the last exchange beside it as the talk it was: a reminder promised before, a
//! standing wish, one taken back, a timer no longer wanted, its light right after small talk, work for the agent. Done
//! in 21 of 60 without it, in 60 of 60 with it. In 60 lines that asked for nothing it called once, for what it had just
//! said that it does. No function has a sentence of its own here.
//!
//! An answer that called something is shown that too, and one look follows another until it calls nothing: "Make your
//! light warm, and turn your voice down too" was half done, and the other half, promised in the same breath, never came.
//! Told what it had called, the look did that half in 20 of 20, and nothing twice (27 Dec).
//!
//! Before the first look somebody is asked whether the answer is counted on ([`counts_on`]), by the model that thinks
//! first. Without that the look itself carried out 11 of 40 offers nobody had answered, and did something lasting after 12
//! of 100 lines that asked for nothing; with it 0 of 40 and 5, and it still let 40 of 40 promises through and 12 of 12
//! "Let me look". Of 20 let-offs that the look does it loses 4 (Qwen, Bench M2 (b), 27 Dec). It takes 0.7 s, 1.6 s nine
//! times in ten, and nobody waits for it: the words are out.

use crate::model::{Ask, Call};
use serde_json::{Value, json};

/// Whether they count on what the answer said, filled with their words and its own.
const COUNTS_ON: &str = include_str!("counts_on.md");

/// Whether what the lamp would say next, while it looks something up, is more than that it looks. "Ooh, Berlin. Let me look. One second."
/// takes 4.5 s, and what was found, there after 4.0, was heard after 7.1 for it (46 look-ups, the lamp, 29 Dec, #13080). The voice lets it in
/// behind a whole sentence alone, so what stands behind the first is all that can go unheard.
const ONLY_LOOKS: &str = include_str!("only_looks.md");

/// Whether an answer that tells what was looked up ends with it saying that it looks once more, filled the same way. Whoever asked for a
/// look counts on one whatever comes: by [`COUNTS_ON`] that was a yes to 81 of 123 answers that promised nothing.
/// By this, to none of 165, 42 of them made up to be hard, and all 48 promises are kept (29 Dec, #13080,
/// `tools/brain-counts/told-from-pages`).
const SAYS_IT_LOOKS: &str = include_str!("says_it_looks.md");
/// What is done by then, and what the look back is for. Without the question before it the same model looked on after 71 of those 165.
/// `{often}`: how often it has looked, as it may say so of the next find too.
const ONE_LOOK: &str = "You have looked {often}, and these words are what you told them of it. With them you called nothing, so no other \
look has begun. If you said that you look once more now, do it now, by its function, without a word. If you only told, asked or \
offered something, answer: nothing.";

/// What the lamp has done with a line so far, where it called nothing and where it did: facts alone.
const NOTHING: &str =
    "What you have done with this so far: nothing. Your words have set, changed and ended nothing:";
/// That it is done, and would be done twice, stands there since "There, my light's down", said after its call, was taken
/// for words alone: dimmed a second time in 3 of 48 lights that the schedule brought up, with it in 0 of 60 (27 Dec).
const THESE: &str = "What you have done with this so far is what you called above: it is done as its answer says, and \
called again it would be done twice. Nothing else is done. Beyond it your words have set, changed and ended nothing:";
const STILL: &str =
    " what was set before still runs, and what they asked of you before still stands.";
/// What a look back is for, behind those. Its last but one sentence: without it "What should I remind you about?" went
/// out and the reminder was set as "Reminder", in 5 of 24 requests that lacked something; with it in none. "What you
/// have just asked them for, you wait for" left an offer out: "Shall I remind you at ten?" was set with no yes, 41 of
/// 60, and 1 of 60 as it stands (Bench M2 (b), 27 Dec).
const LOOK: &str = " What they want done, or no longer want, and what you have just said you do, you do now, by its \
function, without a word. What you have just asked them or offered them, they haven't answered yet: wait for it. If \
there is nothing to do, answer: nothing.";

/// What was done with a line whose answer `called` something, or nothing. Behind an exchange whose look back was ended
/// it stands alone: with [`LOOK`] too, the next answer said no word, 12 times of 12 (27 Dec).
pub(crate) fn fact(called: bool) -> String {
    let what = if called { THESE } else { NOTHING };
    format!("{what}{STILL}")
}

/// What a look back is shown: what it said and didn't call anything beside, `own`, where it did so last, and what was
/// done.
pub(crate) fn shown(own: Option<&str>, called: bool) -> Vec<Value> {
    // One that said nothing at all is shown that too.
    let own = own.map(|said| match said.trim() {
        "" => "[quiet]",
        said => said,
    });
    (own.map(|said| json!({"role": "assistant", "content": said}))
        .into_iter())
    .chain([json!({"role": "user", "content": fact(called) + LOOK})])
    .collect()
}

/// How a look back ended, for the journal: what it called of the `tools` it was offered, by the name it goes by, `runs_as`, or
/// why it has no answer. Nobody else hears of it: five times in 345 answers a promise was followed by nothing, and no record
/// said why (28 Dec, #13038). A name that is none of the tools' is the model's own writing, and could be any words.
pub(crate) fn told(
    ended: &Result<Vec<Call>, &'static str>,
    tools: &[Value],
    runs_as: impl Fn(&Call) -> String,
) -> String {
    let calls = match ended {
        Err(why) => return (*why).to_owned(),
        Ok(calls) if calls.is_empty() => return "nothing left to do".to_owned(),
        Ok(calls) => calls,
    };
    let offered = |call: &Call| {
        tools.iter().any(|tool| {
            tool["function"]["name"] == call.name.as_str() || tool["name"] == call.name.as_str()
        })
    };
    let name = |call: &Call| match runs_as(call) {
        _ if !offered(call) => "no function".to_owned(),
        name if may_follow(&name) => name,
        name => format!("{name} (left out)"),
    };
    let names: Vec<String> = calls.iter().map(name).collect();
    format!("called {}", names.join(", "))
}

/// The question whether they who said `they` count on it, having heard `lamp`, that the lamp did or does something.
pub(crate) fn counts_on(they: &str, lamp: &str) -> Ask {
    filled(COUNTS_ON, they, lamp)
}

/// The question whether the lamp, asked `they`, says in `lamp`, which tells what it found, that it looks once more.
pub(crate) fn says_it_looks(they: &str, lamp: &str) -> Ask {
    filled(SAYS_IT_LOOKS, they, lamp)
}

/// The question whether they who said `they` would miss something of `next`, what the lamp would say while it looks up `query` for them, if
/// they have `heard` the sentence before it and the find came at once. Not told what is looked up, it took "It's Lima." for something that
/// "Lima weather now" brings.
pub(crate) fn would_miss(they: &str, query: &str, heard: &str, next: &str) -> Ask {
    let (mut text, mut rest) = (String::new(), ONLY_LOOKS);
    for (place, words) in [
        ("{they}", they),
        ("{query}", query),
        ("{heard}", heard),
        ("{lamp}", next),
    ] {
        let (before, after) = rest.split_once(place).unwrap_or((rest, ""));
        text = text + before + &quoted(words);
        rest = after;
    }
    text.push_str(rest.trim_end());
    Ask {
        messages: vec![json!({"role": "user", "content": text})],
        ..Ask::default()
    }
}

/// The first sentence of `words` and what is behind it, as the voice cuts them (`pai_speak::cut`): it ends at the space after its mark.
pub(crate) fn first_sentence(words: &str) -> (&str, &str) {
    let mut chars = words.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        if matches!(c, '.' | '!' | '?' | '。' | '！' | '？')
            && let Some((at, _)) = chars.next_if(|(_, next)| next.is_whitespace())
        {
            return (&words[..at], words[at..].trim());
        }
    }
    (words, "")
}

/// What it is shown behind a yes to that: the words it `said`, that it has looked `times` by then, and that no other look has begun.
pub(crate) fn looked(times: usize, said: &str) -> [Value; 2] {
    let often = match times {
        0 | 1 => "once".to_owned(),
        2 => "twice".to_owned(),
        more => format!("{more} times"),
    };
    [
        json!({"role": "assistant", "content": said.trim()}),
        json!({"role": "user", "content": ONE_LOOK.replacen("{often}", &often, 1)}),
    ]
}

fn quoted(words: &str) -> String {
    let words = words.trim().replace('"', "'").replace(['\n', '\r'], " ");
    format!("\"{words}\"")
}

fn filled(question: &str, they: &str, lamp: &str) -> Ask {
    // Each place is filled once: words that look like one stay words.
    let (before, after) = question.split_once("{lamp}").unwrap_or((question, ""));
    let text = before.replacen("{they}", &quoted(they), 1) + &quoted(lamp) + after.trim_end();
    Ask {
        messages: vec![json!({"role": "user", "content": text})],
        ..Ask::default()
    }
}

/// Whether an ask is that question.
pub fn is_counts_on(ask: &Ask) -> bool {
    ends_as(ask, COUNTS_ON)
}

/// Whether an ask is the question whether they would miss something of what is said while it looks.
pub fn is_would_miss(ask: &Ask) -> bool {
    ends_as(ask, ONLY_LOOKS)
}

/// Whether an ask is the question whether it says that it looks once more.
pub fn is_says_it_looks(ask: &Ask) -> bool {
    ends_as(ask, SAYS_IT_LOOKS)
}

fn ends_as(ask: &Ask, question: &str) -> bool {
    let end = question.rsplit("{lamp}").next().unwrap_or_default();
    let last = ask
        .messages
        .last()
        .and_then(|last| last["content"].as_str());
    last.is_some_and(|last| last.ends_with(end.trim_end()))
}

/// Whether an ask is a look back.
pub fn is_shown(ask: &Ask) -> bool {
    let ends = ONE_LOOK.rsplit("{often}").next().unwrap_or(ONE_LOOK);
    let last = ask
        .messages
        .last()
        .and_then(|last| last["content"].as_str());
    last.is_some_and(|last| last.ends_with(LOOK) || last.ends_with(ends))
}

/// Whether a look back may call a function: any but a stop, which is found as the line comes, and an act. An act is the
/// one thing it also does by its own idea, a nod for yes, and that belongs beside its words: a second behind them it
/// came after 10 of 100 plain lines, `listening` six times. One that was asked for goes with the first answer, 29 of
/// 30, both of two in a row 8 of 10, and no promise in 276 lines was kept by one here (Qwen, Bench M2 (b), 27 Dec). So
/// a dance that was only promised doesn't follow either. "Let me look." was said on the lamp and nothing was looked at,
/// 3 times of 10; asked once more the model called `see` in 24 of 24, in 12 of 24 that had guessed, and in none of 24
/// that needed no picture (Qwen, 27 Dec), and it was thrown away here. So was "Let me check. It's three twenty-four in
/// the morning in New York", with no clock asked: it was half past eight in the evening there (the lamp, 27 Dec).
pub(crate) fn may_follow(name: &str) -> bool {
    // Its last words again would be said twice.
    ![crate::acts::STOP, crate::acts::ACT, crate::say_again::NAME].contains(&name)
}

/// Whether a function sets, changes or ends something: what the next lines are told of ([`crate::Mind::deeds`]). The
/// others tell something, or move for a moment.
pub(crate) fn lasts(name: &str) -> bool {
    use crate::acts::{ACT, LOOK, STOP};
    !tells(name) && ![ACT, LOOK, STOP, "run_skill"].contains(&name)
}

/// Whether a function only brings something to be told: what it brought is still to be said.
fn tells(name: &str) -> bool {
    use crate::{app_phrases, remembered, see, status, time, work};
    [
        "list_reminders",
        app_phrases::APP_HELP,
        remembered::RECALL,
        crate::say_again::NAME,
        see::NAME,
        status::NAME,
        time::THERE,
        time::CALENDAR,
        work::READ,
    ]
    .contains(&name)
}

/// Whether what came of such a call leaves nothing to tell: it was taken and changed something, and nothing is to be
/// asked or worded.
pub(crate) fn is_done(call: &Call, result: &Value) -> bool {
    // A handoff can be waiting for its start, including behind an open question.
    crate::tasks::is_preparing(&call.name, result)
        || !tells(&call.name)
            && !crate::acts::only_asks(call)
            && result["ok"] == true
            && result["state"] != "asked"
            && !crate::acts::has_more_to_tell(result)
            && result[crate::acts::CLOSEST].is_null()
            && crate::acts::changed(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(name: &str, args: Value) -> Call {
        Call {
            id: String::new(),
            name: name.into(),
            args,
        }
    }

    #[test]
    fn the_journal_says_how_a_look_ended_and_no_word_of_anybody() {
        let tools: Vec<Value> = ["light", "set_reminder", "act", "annas_birthday"]
            .map(|name| json!({"type": "function", "function": {"name": name}}))
            .into();
        let runs_as = |call: &Call| match call.name.as_str() {
            "annas_birthday" => "run_skill".to_owned(),
            name => name.to_owned(),
        };
        let says = |names: &[&str]| {
            let calls = names
                .iter()
                .map(|name| call(name, json!({"text": "a secret"})));
            told(&Ok(calls.collect()), &tools, runs_as)
        };
        assert_eq!(told(&Err("not in time"), &tools, runs_as), "not in time");
        assert_eq!(says(&[]), "nothing left to do");
        assert_eq!(
            says(&["light", "set_reminder"]),
            "called light, set_reminder"
        );
        // What is thrown away right after is no deed.
        assert_eq!(says(&["act"]), "called act (left out)");
        // Neither a made skill's name nor one that the model has made up.
        assert_eq!(
            says(&["annas_birthday", "tell_ana_it_is_over"]),
            "called run_skill, no function"
        );
    }

    #[test]
    fn whatever_its_words_promised_may_follow_them_but_a_stop_and_a_gesture() {
        for name in [
            "light",
            "set_reminder",
            "not_any_more",
            "set_pose",
            "web_search",
        ] {
            assert!(may_follow(name) && lasts(name), "{name}");
        }
        for name in ["look", "run_skill"] {
            assert!(may_follow(name) && !lasts(name), "{name}");
        }
        // What it only tells is still to be said.
        for name in ["see", "recall", "list_reminders", "status", "the_time"] {
            let brought = json!({"ok": true});
            assert!(may_follow(name) && !lasts(name), "{name}");
            assert!(!is_done(&call(name, json!({})), &brought));
        }
        assert!(is_done(&call("light", json!({})), &json!({"ok": true})));
        // The same function asks and changes: only what it changed is done.
        for (args, changes) in [
            (json!({"skills": ["tea"]}), false),
            (json!({"skills": ["tea"], "to": "off"}), true),
        ] {
            let call = call(crate::acts::TURN_SKILLS, args);
            assert_eq!(is_done(&call, &json!({"ok": true})), changes, "{call:?}");
        }
        // One that only asked is kept like one that turned something: by it the next line knows its end in the world's list
        // for no act ([`crate::lately`]).
        assert!(lasts(crate::acts::TURN_SKILLS));
        assert!(!may_follow("stop") && !may_follow("act"));
    }

    #[test]
    fn it_is_asked_with_their_words_and_its_own_as_they_were_said() {
        let ask = counts_on("Say \"{lamp}\"\nto me.", " Shall I? ");
        let text = ask.messages[0]["content"].as_str().unwrap();
        assert!(text.contains("They said: \"Say '{lamp}' to me.\"\n"));
        assert!(text.contains("The lamp answered: \"Shall I?\"\n"));
        assert!(text.ends_with("yes or no.") && !text.contains("{they}"));
        assert!(is_counts_on(&ask) && !is_shown(&ask));
    }

    /// What they have heard is told, and only what is behind it is asked about.
    #[test]
    fn whether_they_would_miss_what_it_says_next_is_asked_of_that_alone() {
        let said = "Ooh, {lamp}! Your tea is ready. I'll look.";
        let (heard, next) = first_sentence(said);
        let ask = would_miss("is it {heard} raining?", "rain {lamp}", heard, next);
        let text = ask.messages[0]["content"].as_str().unwrap();
        for part in [
            "They asked: \"is it {heard} raining?\"\n",
            "It looks up: \"rain {lamp}\"\n",
            "from the lamp already: \"Ooh, {lamp}!\"\n",
            "say next: \"Your tea is ready. I'll look.\"\n",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(text.ends_with("Answer with one word: yes or no."));
        assert!(is_would_miss(&ask) && !is_says_it_looks(&ask) && !is_counts_on(&ask));
    }

    /// The voice's own cut: what they have heard ends where one of its pieces does, and at no sentence's end before.
    #[test]
    fn the_first_sentence_is_the_voices() {
        for words in [
            "Ooh, Berlin. Let me look. One second.",
            "It is 3.5 degrees in Hue. I'll look.",
            "Checking the train to Hue",
            "Really?! Hm.",
            "你好。 今天很暖和。",
            "One. ",
        ] {
            let (heard, next) = first_sentence(words);
            let mut cut = pai_speak::cut::Cut::default();
            let mut pieces = cut.words(words);
            pieces.extend(cut.rest());
            let mut so_far = String::new();
            let end = pieces.iter().find_map(|piece| {
                so_far.push_str(piece);
                let whole = so_far.trim_end().ends_with(['.', '!', '?', '。']);
                whole.then(|| so_far.trim_end().to_owned())
            });
            assert_eq!(heard, end.as_deref().unwrap_or(words), "{words}");
            assert_eq!(next, words[heard.len()..].trim());
        }
    }

    #[test]
    fn whether_it_says_that_it_looks_once_more_is_asked_of_its_words() {
        let ask = says_it_looks(
            "is it {lamp} raining?",
            " Two \"pages\".\nLet me try again. ",
        );
        let text = ask.messages[0]["content"].as_str().unwrap();
        assert!(text.contains("They asked: \"is it {lamp} raining?\"\nThe lamp says: \"Two 'pages'. Let me try again.\"\n"), "{text}");
        assert!(text.ends_with("Answer with one word: yes or no."));
        assert!(is_says_it_looks(&ask) && !is_counts_on(&ask) && !is_shown(&ask));
        for (times, often) in [(1, "once"), (2, "twice"), (3, "3 times")] {
            let fact = &looked(times, "x")[1]["content"];
            let begins = format!("You have looked {often}, and these words are");
            assert!(fact.as_str().unwrap().starts_with(&begins), "{fact}");
        }
        let [own, fact] = looked(1, " Let me try again. ");
        assert_eq!(own["content"], "Let me try again.");
        let shown = Ask {
            messages: vec![own, fact],
            ..Ask::default()
        };
        assert!(is_shown(&shown) && !is_says_it_looks(&shown));
    }

    #[test]
    fn it_is_shown_its_words_and_what_was_done() {
        let own = json!({"role": "assistant", "content": "Okay, at nine."});
        let look = |called| json!({"role": "user", "content": fact(called) + LOOK});
        assert_eq!(shown(Some(" Okay, at nine. "), false), [own, look(false)]);
        assert_eq!(shown(Some(""), false)[0]["content"], "[quiet]");
        // Words that went with a call are in the talk already, with it.
        assert_eq!(shown(None, true), [look(true)]);
        assert!(!fact(true).contains("so far: nothing"));
    }

    #[test]
    fn what_nobody_knows_the_end_of_is_not_done() {
        assert!(is_done(
            &call("light", json!({})),
            &json!({"ok": true, "state": "done"})
        ));
        let taken = json!({"ok": true, "state": "started"});
        assert!(!is_done(
            &call("light", json!({})),
            &crate::outcomes::not_known(taken)
        ));
    }
}
