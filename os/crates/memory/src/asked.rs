//! What a person asked of the lamp from then on (`pai_msgs::memory_asked`), in the store's scope
//! beside theirs ([`Person::rules`]): never recalled, never told to anyone else, and gone with a
//! forget of the person. What the voice kept there before Brain v3 is on the same list.
use crate::Person;
use crate::days_protocol::SPAN_DAYS;
use crate::pages::day_name;
use crate::server::Memory;
use crate::store::LocalTime;
use pai_msgs::known;
use pai_msgs::memory_asked::{Asked, Keep, TakeBack};
use pai_msgs::memory_page::{Answer, MOST_BYTES, Page, newest};
use serde_json::{Value, json};

/// The scope `person`'s list is in; the room's when nobody is named.
fn scope(person: Option<&str>) -> Option<Person> {
    match person {
        Some(id) => Person::new(id)?.rules(),
        None => Person::everyone().rules(),
    }
}

/// `body`, a [`Keep`], as the store's own write; none for any other shape.
pub(crate) fn keep(body: &Value) -> Option<Value> {
    let ask: Keep = serde_json::from_value(body.clone()).ok()?;
    ask.check().ok()?;
    let scope = scope(ask.person.as_deref())?;
    Some(json!({"op": "remember", "person": scope.as_str(),
        "at_unix_ms": ask.at_unix_ms, "text": ask.text}))
}

/// `body`, a [`TakeBack`], as the store's own forget of that one; none for any other shape.
pub(crate) fn take_back(body: &Value) -> Option<Value> {
    let ask: TakeBack = serde_json::from_value(body.clone()).ok()?;
    ask.check().ok()?;
    let scope = scope(ask.person.as_deref())?;
    Some(json!({"op": "forget", "person": scope.as_str(), "id": ask.id}))
}

/// `person`'s list in `store`, the room's when nobody is named, oldest first; none when the store
/// couldn't read it. As much of it as the store gives of one scope: its newest 16 KiB.
pub fn list(
    store: &mut (impl Memory + ?Sized),
    person: Option<&str>,
    now_unix_ms: u64,
) -> Option<Vec<Asked>> {
    let kept = kept(store, person, now_unix_ms)?;
    Some(kept.into_iter().map(|(_, one)| one).collect())
}

/// [`list`], each with when it was asked.
fn kept(
    store: &mut (impl Memory + ?Sized),
    person: Option<&str>,
    now_unix_ms: u64,
) -> Option<Vec<(u64, Asked)>> {
    let ask = json!({"op": "kept", "person": scope(person)?.as_str(), "max_bytes": 16_384});
    entries(store, &ask, now_unix_ms)?
        .iter()
        .map(|one| {
            let asked = Asked::of_kept(one["id"].as_u64()?, one["text"].as_str()?);
            Some((one["at_unix_ms"].as_u64()?, asked))
        })
        .collect()
}

fn entries(
    store: &mut (impl Memory + ?Sized),
    ask: &Value,
    now_unix_ms: u64,
) -> Option<Vec<Value>> {
    let answer = store.answer(ask.to_string().as_bytes(), now_unix_ms);
    let mut answer: Value = serde_json::from_str(&answer.line).ok()?;
    match answer["entries"].take() {
        Value::Array(entries) => Some(entries),
        _ => None,
    }
}

/// One thing asked, and what was said to the lamp since that memory finds for its words, oldest
/// first, a line each.
struct Wish {
    line: String,
    since: Vec<(u64, String)>,
}

/// What was said to the lamp since `asked`, as far as memory's own search finds it for the wish's
/// words and meaning: the line that gives a wish back is among them, and it may be any line, so
/// which one it is stays the model's to say. The owner's lines and the room's are looked through,
/// whoever's the wish is: it may be asked with their face in view and given back by voice alone. Each
/// is told as theirs, `owners` for the owner's wish, or as somebody's, as memory knows it.
fn since(
    store: &mut (impl Memory + ?Sized),
    (at, asked): &(u64, Asked),
    owner: Option<&str>,
    owners: bool,
    local: &LocalTime,
    now_unix_ms: u64,
) -> Vec<(u64, String)> {
    let mut ask = json!({"op": "recall", "query": asked.text, "with_room": true, "fused": true,
        "recall_v2": true, "stem": true});
    if let Some(owner) = owner {
        ask["person"] = json!(owner);
    }
    // One asked longer ago than the store takes days for is looked for among all it has.
    let (first, last) = (local.day(*at), local.day(now_unix_ms));
    if (0..i64::from(SPAN_DAYS)).contains(&(last - first)) {
        ask["day_from"] = json!(day_name(first));
        ask["day_to"] = json!(day_name(last));
    }
    let line = |one: &Value| {
        let heard = one["heard"].as_str().filter(|heard| !heard.is_empty())?;
        let said_at = one["at_unix_ms"].as_u64().filter(|said| said > at)?;
        let by = match one["speaker"].as_str() {
            Some("this") if owners => "",
            Some("this") => ", the person you live with",
            Some(_) => ", somebody else",
            None => ", somebody, you couldn't tell who",
        };
        let line = format!("  - {}{by}: {heard:?}\n", moment(local, said_at));
        Some((said_at, line))
    };
    let found = entries(store, &ask, now_unix_ms).unwrap_or_default();
    found.iter().filter_map(line).collect()
}

/// `Wednesday 2026-12-23 21:10`, where the lamp stands.
fn moment(local: &LocalTime, unix_ms: u64) -> String {
    let (day, minute) = (local.day(unix_ms), local.minute_of_day(unix_ms));
    // 1970-01-01 was a Thursday.
    let weekday = [
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
    ][day.rem_euclid(7) as usize];
    let (hour, minute) = (minute / 60, minute % 60);
    format!("{weekday} {} {hour:02}:{minute:02}", day_name(day))
}

/// The page of it for the stream's opening (contract 0.263): what the lamp's owner asked, whose name
/// is `owner`, and what the room did, each line with whose it is and when, and under it what was
/// said to the lamp since ([`since`]): a wish is over when they give it back, in whatever words, and
/// nobody has to call anything for it. Their name is left out, as on every page
/// ([`crate::pages::without`]). None when the store couldn't read one of the lists: without it,
/// somebody's wish would seem taken back.
pub fn page(
    store: &mut (impl Memory + ?Sized),
    owner: Option<&str>,
    local: &LocalTime,
    now_unix_ms: u64,
) -> Option<Answer> {
    let owner_id = owner.map(known::person_id);
    let theirs = match &owner_id {
        Some(id) => kept(store, Some(id), now_unix_ms)?,
        None => Vec::new(),
    };
    let rooms = kept(store, None, now_unix_ms)?;
    let theirs = theirs
        .into_iter()
        .map(|one| ("the person you live with", true, one));
    let rooms = rooms.into_iter().map(|one| ("somebody here", false, one));
    let named = |text: String| match owner {
        Some(name) => crate::pages::without(&text, name),
        None => text,
    };
    let mut wishes: Vec<Wish> = Vec::new();
    for (by, owners, one) in theirs.chain(rooms) {
        let owner = owner_id.as_deref();
        let when = moment(local, one.0);
        wishes.push(Wish {
            line: named(format!("- {by}: {} (asked on {when})\n", one.1.text)),
            since: (since(store, &one, owner, owners, local, now_unix_ms).into_iter())
                .map(|(at, line)| (at, named(line)))
                .collect(),
        });
    }
    Some(Answer {
        page: Page::Asked.name().to_owned(),
        day: None,
        text: newest(&told(wishes)),
    })
}

/// The wishes as the page has them. One too long for an answer lets the oldest of what was said
/// since go first, whichever wish it is under, and never a wish for a line.
fn told(mut wishes: Vec<Wish>) -> String {
    loop {
        let text: String = wishes.iter().map(Wish::told).collect();
        let oldest = (wishes.iter_mut())
            .filter(|wish| !wish.since.is_empty())
            .min_by_key(|wish| wish.since[0].0);
        match oldest {
            Some(wish) if text.len() > MOST_BYTES => drop(wish.since.remove(0)),
            _ => return text,
        }
    }
}

impl Wish {
    fn told(&self) -> String {
        let mut text = self.line.clone();
        if !self.since.is_empty() {
            text.push_str("  What they said to you since:\n");
            text.extend(self.since.iter().map(|(_, line)| line.as_str()));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::days::Days;
    use crate::store::Options;

    const HOUR: u64 = 3_600_000;
    /// Thursday 2026-12-24 09:30.
    const NOW: u64 = 1_798_104_600_000;
    const ZONE: LocalTime = LocalTime::Offset(0);

    fn store(name: &str) -> (Days, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("asked-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let options = Options {
            dir: dir.clone(),
            keep_days: 30,
            local: ZONE,
        };
        (Days::open(options, NOW).unwrap(), dir)
    }

    fn op(store: &mut Days, ask: &Value) {
        let answer = store.answer(ask.to_string().as_bytes(), NOW).line;
        assert!(answer.contains("\"ok\":true"), "{ask} gave {answer}");
    }

    fn asks(store: &mut Days, person: Option<&str>, hours_ago: u64, text: &str) {
        let at = NOW - hours_ago * HOUR;
        let ask = Keep::of(person, at, text).unwrap();
        op(store, &keep(&serde_json::to_value(ask).unwrap()).unwrap());
    }

    fn says(store: &mut Days, person: Option<&str>, hours_ago: u64, heard: &str) {
        let at = NOW - hours_ago * HOUR;
        let person = person.unwrap_or("everyone");
        op(
            store,
            &json!({"op": "append", "person": person, "at_unix_ms": at, "heard": heard, "said": "Okay."}),
        );
    }

    fn text(store: &mut Days) -> String {
        let answer = page(store, Some("Ana"), &ZONE, NOW).unwrap();
        assert!(answer.check().is_ok());
        answer.text
    }

    /// The line that gives a wish back is told under it with when it was said and by whom, whatever
    /// its words and whether memory saw who it was. What was said before the wish isn't, nor what
    /// another person said to the lamp with their own face in view.
    #[test]
    fn a_wish_is_told_with_what_was_said_since() {
        let (mut store, dir) = store("since");
        let (ana, tom) = (known::person_id("Ana"), known::person_id("Tom"));
        says(&mut store, Some(&ana), 60, "You can talk to me whenever.");
        asks(
            &mut store,
            Some(&ana),
            48,
            "Talk to Ana only when they ask you something.",
        );
        says(&mut store, Some(&ana), 30, "Can you talk to the kitchen?");
        says(&mut store, Some(&tom), 20, "Tom says you can talk to him.");
        says(&mut store, None, 10, "You can talk to me again.");
        asks(&mut store, None, 9, "Speak quietly.");
        says(&mut store, Some(&ana), 2, "Speak up again.");
        assert_eq!(
            text(&mut store),
            "- the person you live with: Talk to the person only when they ask you something. \
             (asked on Tuesday 2026-12-22 09:30)\n  What they said to you since:\n  \
             - Wednesday 2026-12-23 03:30: \"Can you talk to the kitchen?\"\n  \
             - Wednesday 2026-12-23 23:30, somebody, you couldn't tell who: \"You can talk to me \
             again.\"\n- somebody here: Speak quietly. (asked on Thursday 2026-12-24 00:30)\n  \
             What they said to you since:\n  - Thursday 2026-12-24 07:30, the person you live \
             with: \"Speak up again.\"\n"
        );
        drop(store);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// One asked longer ago than the store takes days for is still told with what was said since.
    #[test]
    fn a_wish_of_three_weeks_ago_is_given_back_too() {
        let (mut store, dir) = store("weeks");
        let ana = known::person_id("Ana");
        asks(&mut store, Some(&ana), 21 * 24, "Never tell them jokes.");
        says(&mut store, Some(&ana), 18 * 24, "Jokes are fine again.");
        assert!(text(&mut store).contains(": \"Jokes are fine again.\"\n"));
        drop(store);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The page has room for every wish before it has any for a line said since.
    #[test]
    fn a_page_too_long_lets_the_oldest_line_go_and_no_wish() {
        let wish = |n: u64| Wish {
            line: format!("- somebody here: wish {n}\n"),
            since: (0..8)
                .map(|m| (n + 10 * m, format!("  - {} {n}\n", "x".repeat(500))))
                .collect(),
        };
        let told = told((0..5).map(wish).collect());
        assert!(told.len() <= MOST_BYTES, "{}", told.len());
        for n in 0..5 {
            assert!(told.contains(&format!("wish {n}\n")), "wish {n}");
        }
        assert!(told.contains("x 4\n"), "the newest line stays");
    }
}
