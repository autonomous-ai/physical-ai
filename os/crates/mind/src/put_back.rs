//! Resolve a setting in the same history the person may hear about.
//! Never derive a target value from the text of a change.
use crate::{Mind, Sayer, held::Deed};
use pai_msgs::{Back, Effect, PutBack};
use serde_json::{Value, json};

pub(super) fn tool() -> Value {
    json!({
        "name": pai_msgs::PUT_BACK,
        "description": "Restore a previous setting. Use the setting the person is talking about, even when another changed later. The program knows the old value. Wait for confirmation before saying it is back.",
        "parameters": {
            "type": "object",
            "properties": {"setting":{
                "type":"string",
                "enum":["volume","light","pace","voice","last"],
                "description": "volume changes loudness, light changes the ring, pace changes how fast you speak, voice changes whose voice you speak in. Only use last if they leave the setting unnamed."
            }},
            "required":["setting"],
            "additionalProperties":false
        }
    })
}

/// The same name the tool accepts. A temporary sign has no label.
pub(super) fn labelled(d: &Deed, words: String) -> String {
    match setting(d) {
        Some(which) => {
            let name = match which {
                Back::Pace => "pace",
                _ => which.name(),
            };
            format!("[setting: {name}] {words}")
        }
        None => words,
    }
}

fn setting(d: &Deed) -> Option<Back> {
    match d.call.name.as_str() {
        pai_msgs::SET_SETTING => match d.call.args["name"].as_str()? {
            pai_msgs::VOLUME => Some(Back::Volume),
            pai_msgs::VOICE => Some(Back::Voice),
            pai_msgs::SPEECH_SPEED => Some(Back::Pace),
            _ => None,
        },
        pai_light::jobs::LIGHT if !pai_light::jobs::asked(&d.call.args)?.ends() => {
            Some(Back::Light)
        }
        pai_msgs::PUT_BACK => serde_json::from_value(d.result["setting"].clone()).ok(),
        _ => None,
    }
}

const MISSING: &str = "There is no recent setting I can put back.";
const SAME: &str = "Nothing changed on that request. Leave the earlier settings alone.";
const WHICH: &str = "More than one setting changed together. Ask which one to put back.";
const MOVED: &str = "The setting changed during this answer. Ask again.";
const BAD: &str = "Name one setting to put back.";

fn select(args: &Value, deeds: &[Deed], before_us: u64) -> Result<PutBack, &'static str> {
    let requested = match args
        .as_object()
        .filter(|a| a.len() == 1)
        .and_then(|a| a.get("setting"))
    {
        Some(s) if s == "last" => None,
        Some(s) if s.is_string() => {
            Some(serde_json::from_value::<Back>(s.clone()).map_err(|_| BAD)?)
        }
        _ => return Err(BAD),
    };
    let mut available = deeds.iter().rev().filter_map(|d| Some((setting(d)?, d)));
    let (which, d) = available
        .find(|(s, _)| requested.is_none_or(|want| *s == want))
        .ok_or(MISSING)?;
    if d.at_us > before_us {
        return Err(MOVED);
    }
    if requested.is_none() && available.any(|(other, prior)| prior.line == d.line && other != which)
    {
        return Err(WHICH);
    }
    let effect = Effect::of_reply(&d.result).or_else(|| Effect::of_reply(&d.result["result"]));
    if matches!(effect, Some(Effect::Already | Effect::Nothing)) {
        return Err(SAME);
    }
    if d.result["ok"] != true || d.result["state"].as_str().is_some_and(|s| s != "done") {
        return Err("That request was not confirmed. Nothing has been put back.");
    }
    Ok(PutBack {
        setting: which,
        original: d.ask.clone(),
    })
}

impl Mind {
    pub(super) fn put_back(
        &self,
        args: &Value,
        now: &Sayer,
        world: Option<&Value>,
        before_us: u64,
    ) -> Result<PutBack, &'static str> {
        let told = self.told_to(now, world);
        select(args, &self.visible_deeds(&told), before_us)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Call;

    fn deed(line: &str, ask: &str, setting: Back) -> Deed {
        let (name, args) = match setting {
            Back::Light => ("light", json!({"to":4})),
            _ => (
                pai_msgs::SET_SETTING,
                json!({"name":setting.name(),"value": "louder"}),
            ),
        };
        Deed {
            line: line.into(),
            ask: ask.into(),
            said_us: 10,
            at_us: 20,
            by: Sayer::default(),
            words: String::new(),
            call: Call {
                id: ask.into(),
                name: name.into(),
                args,
            },
            result: json!({"ok":true}),
            correction: None,
        }
    }

    #[test]
    fn latest_of_a_setting_and_latest_of_all() {
        let mut deeds = Vec::new();
        for (i, kind) in [
            Back::Volume,
            Back::Pace,
            Back::Light,
            Back::Voice,
            Back::Light,
        ]
        .into_iter()
        .enumerate()
        {
            let id = format!("a-{i}");
            deeds.push(deed(&id, &id, kind));
        }
        let mut timed = deed("t", "timer", Back::Light);
        timed.call.args["seconds"] = 5.into();
        assert_eq!(labelled(&timed, "off soon".into()), "off soon");
        assert_eq!(
            labelled(&deeds[1], "faster".into()),
            "[setting: pace] faster"
        );
        deeds.push(timed);
        for (name, id) in [
            ("last", "a-4"),
            ("volume", "a-0"),
            ("pace", "a-1"),
            ("voice", "a-3"),
            ("light", "a-4"),
        ] {
            assert_eq!(
                select(&json!({"setting":name}), &deeds, 21)
                    .unwrap()
                    .original,
                id
            );
        }
        for args in [
            json!({}),
            json!({"deed":1}),
            json!({"setting":"last","original":"a-3"}),
            json!({"setting":"other"}),
        ] {
            assert_eq!(select(&args, &deeds, 21), Err(BAD));
        }
    }

    #[test]
    fn no_fallback_to_an_unrelated_setting() {
        let last = json!({"setting":"last"});
        assert_eq!(select(&last, &[], 21), Err(MISSING));
        let mut pair = [
            deed("l", "one", Back::Light),
            deed("l", "two", Back::Volume),
        ];
        assert_eq!(select(&last, &pair, 21), Err(WHICH));
        assert_eq!(
            select(&json!({"setting":"light"}), &pair, 21)
                .unwrap()
                .original,
            "one"
        );
        pair[1].line = "other".into();
        assert_eq!(select(&last, &pair, 19), Err(MOVED));
        pair[1].result = json!({"ok":true,"effect":"already"});
        assert_eq!(select(&last, &pair, 21), Err(SAME));
        pair[1].result = json!({"ok":false});
        assert!(select(&last, &pair, 21).is_err());
        pair[1].call.name = pai_msgs::PUT_BACK.into();
        pair[1].result = json!({"ok":true,"setting":"voice"});
        assert_eq!(select(&last, &pair, 21).unwrap().setting, Back::Voice);
    }
}
