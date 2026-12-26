//! A skill started by a trigger may report through the lamp’s answer.
//! Preserve the package checks on both Store and kit input.
pub const SPEAKS_ON_ITS_OWN: &str =
    "its code would speak on its own when a time, an event or a repeat starts it";

pub const CHANGING_SAY_REPAIR: &str = "Not kept: its say step's words hold a number or a date, and \
     a time, an event or a repeat starts it, so it would say the same number on another day. This \
     answer changes, so compute it when the skill runs: a task step whose script prints it. Make \
     its [[do]] a task step (task = { task, run }) in place of the say; have its script work out \
     the line and print it; take speak and speaker out of its grants; and end the agent's answer \
     with that line, which the lamp tells. A line that never changes (\"Time to stretch!\") stays \
     a fixed say.";

const HAND_TOPICS: [&str; 3] = [
    pai_msgs::TouchEvent::TOPIC,
    pai_msgs::HeadPet::TOPIC,
    pai_msgs::ControlGesture::TOPIC,
];

fn started_by_a_hand_alone(trigger: &toml::Value) -> bool {
    let on_a_hand = |trigger: &toml::Value| {
        trigger
            .get("topic")
            .and_then(toml::Value::as_str)
            .is_some_and(|topic| HAND_TOPICS.contains(&topic))
    };
    match trigger {
        toml::Value::Array(triggers) => !triggers.is_empty() && triggers.iter().all(on_a_hand),
        trigger => on_a_hand(trigger),
    }
}

pub(crate) fn trigger_starts(table: &toml::Table) -> bool {
    table
        .get("trigger")
        .is_some_and(|trigger| !started_by_a_hand_alone(trigger))
}

const SPEAKING_GRANTS: [&str; 2] = ["speak", "speaker"];

const A_CHANGING_SAY: &str = "a say with a number or a date";

fn speaks_on_its_own(toml: &str) -> Option<&'static str> {
    // A skill.toml that doesn't parse is let through here only because the
    // pack refuses it later (`pai-skills pack`), before any try or keep.
    let Ok(table) = toml::from_str::<toml::Table>(toml) else {
        return None;
    };
    if !trigger_starts(&table) {
        return None;
    }
    let steps: Vec<&toml::Value> = table
        .get("do")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .collect();
    let runs = steps
        .iter()
        .any(|step| step.get("run").is_some_and(toml::Value::is_str));
    let tasks = steps.iter().any(|step| step.get("task").is_some());
    let speaking = table
        .get("grants")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str)
        .any(|grant| SPEAKING_GRANTS.contains(&grant));
    if runs {
        Some("a run step")
    } else if tasks && speaking {
        Some("a speaking grant")
    } else if steps
        .iter()
        .any(|step| step.get("say").is_some_and(says_what_changes))
    {
        Some(A_CHANGING_SAY)
    } else {
        None
    }
}
pub const TOLD_ONLY_SHAPE: &str = "a skill a time, an event or a repeat starts (any [trigger] but a touch or a press) \
         tells the person only through the lamp's told answer, said when they are there. Make its [[do]] a task step \
         (task = { task, run }), never a run step; take speak and speaker out of its grants \
         (volume alone sets the volume); have its scripts print what they found and never call \
         lamp.say, lamp.sound, the speaker or control.sock; and end the agent's answer with the \
         short spoken summary, never a dash.";

pub fn check(text: &str) -> Result<(), String> {
    match speaks_on_its_own(text) {
        None => Ok(()),
        Some(how) => {
            let repair = if how == A_CHANGING_SAY {
                CHANGING_SAY_REPAIR
            } else {
                TOLD_ONLY_SHAPE
            };
            Err(format!("{SPEAKS_ON_ITS_OWN}: {repair}"))
        }
    }
}
const CHANGING_WORDS: [&str; 65] = [
    "zero",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
    "thousand",
    "third",
    "fourth",
    "fifth",
    "sixth",
    "seventh",
    "eighth",
    "ninth",
    "tenth",
    "eleventh",
    "twelfth",
    "thirteenth",
    "fourteenth",
    "fifteenth",
    "sixteenth",
    "seventeenth",
    "eighteenth",
    "nineteenth",
    "twentieth",
    "thirtieth",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "january",
    "february",
    "april",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

const CAPITAL_MONTHS: [&str; 2] = ["May", "March"];

const PLAIN_NUMBER_WORDS: [&str; 3] = ["one", "second", "first"];

const COUNT_WORDS: [&str; 16] = [
    "day", "days", "week", "weeks", "month", "months", "year", "years", "hour", "hours", "minute",
    "minutes", "left", "until", "since", "ago",
];

fn says_what_changes(say: &toml::Value) -> bool {
    fn lines_of(value: &toml::Value) -> Vec<&str> {
        match value {
            toml::Value::String(line) => vec![line.as_str()],
            toml::Value::Array(each) => each.iter().filter_map(toml::Value::as_str).collect(),
            _ => Vec::new(),
        }
    }
    let lines: Vec<&str> = match say {
        toml::Value::Table(say) => ["text", "note"]
            .iter()
            .filter_map(|key| say.get(*key))
            .flat_map(lines_of)
            .collect(),
        say => lines_of(say),
    };
    lines.iter().any(|line| {
        if line.chars().any(|c| c.is_ascii_digit()) {
            return true;
        }
        let words: Vec<&str> = line
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        let changing = |word: &str| CHANGING_WORDS.contains(&word.to_lowercase().as_str());
        // A count or a date beside the word at `at`: a count word, or
        // another changing word.
        let beside_a_count = |at: usize| {
            [at.checked_sub(1), Some(at + 1)]
                .into_iter()
                .flatten()
                .filter_map(|near| words.get(near))
                .any(|near| changing(near) || COUNT_WORDS.contains(&near.to_lowercase().as_str()))
        };
        words.iter().enumerate().any(|(at, word)| {
            changing(word)
                || (PLAIN_NUMBER_WORDS.contains(&word.to_lowercase().as_str())
                    && beside_a_count(at))
                || (CAPITAL_MONTHS.contains(word)
                    && (at
                        .checked_sub(1)
                        .and_then(|before| words.get(before))
                        .is_some_and(|before| {
                            ["of", "in"].contains(&before.to_lowercase().as_str())
                        })
                        || beside_a_count(at)))
        })
    })
}
