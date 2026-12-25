//! The light's seven functions `actions/call` has served since before the lamp's light became one
//! tool (`light {to}`): released programs call them by name, so on a lamp whose `pai-actions` no
//! longer does them each is asked of `act/ask` as `light`, as an app's own ask, and answered in the
//! shape `pai-actions` gave. Their names, arguments and words are as they were there.
use crate::services::{LINE_WITHIN, Sockets, actions_has};
use pai_ipc::act_ask::{self, NotDone};
use pai_msgs::{ActFrom, Light};
use serde_json::{Value, json};
use std::path::Path;

/// The bridge's name as it asks for the light.
const SOURCE: &str = "bridge";
/// The one tool the seven are asked as.
const TOOL: &str = "light";
const COLOUR: &str = "light_colour";

/// Each function by name, and what it is listed as.
const FUNCTIONS: [(&str, &str); 7] = [
    (
        "light_on",
        "Switch your own light on, when someone asks for light and names no colour.",
    ),
    ("light_off", "Switch your own light off."),
    (
        "light_colour",
        "Your light can change colour: set your own light to one of its colours by name: white, warm (a warm white), orange, yellow, red, pink, purple (violet), blue, cyan or green. White and warm are colours here, not brightness: \"make your light white\" is white, and a bare \"make it warm\" or \"warm light\" is warm. For a step from where it is, \"warmer\", \"cooler\", or a little, a bit, a touch or slightly warm(er) or cool(er), use light_warmer or light_cooler.",
    ),
    (
        "light_brighter",
        "Make your own light a step brighter, keeping its colour, when someone asks for more light or to turn the light up. Not for white or whiter: white is a colour (light_colour, or light_cooler for a step). Not for \"turn yourself up\": that is your voice (volume_up).",
    ),
    (
        "light_dimmer",
        "Make your own light a step dimmer, keeping its colour, when someone says it is too bright or harsh, or asks for it softer, a touch softer, gentler or lower, or to turn the light down. \"Softer\" with nothing said of your voice or sound is your light. Not for \"turn yourself down\": that is your voice (volume_down).",
    ),
    (
        "light_warmer",
        "Make your own light a step warmer in tone (white, then warm, then orange), keeping its brightness, when someone asks for it warmer, cosier or more golden, or a little, a bit, a touch or slightly warm or warmer (\"make the light a little warm\" is a step). Only a bare \"make it warm\" or \"warm light\", or another colour by name, is light_colour.",
    ),
    (
        "light_cooler",
        "Make your own light a step cooler in tone (orange, then warm, then white), keeping its brightness, when someone asks for it cooler, whiter, a cooler white, crisper or more like daylight, or a little, a bit, a touch or slightly cool or cooler (\"make the light a little cool\" is a step). Only a bare \"make it white\" or \"white light\", or another colour by name, is light_colour.",
    ),
];

const NOT_A_COLOUR: &str = "That is not a colour my light can show.";

/// What `args` ask of `light` under the name `name`, or what `pai-actions` answered when they ask
/// nothing it could do: the six others take nothing, `light_colour` one of the ten colours.
fn to(name: &str, args: &Value) -> Result<String, &'static str> {
    if name == COLOUR {
        return args
            .as_object()
            .filter(|args| args.len() == 1)
            .and_then(|args| args.get("colour"))
            .and_then(Value::as_str)
            .filter(|colour| Light::is_colour(colour))
            .map(str::to_owned)
            .ok_or(NOT_A_COLOUR);
    }
    let nothing = args.is_null() || args.as_object().is_some_and(serde_json::Map::is_empty);
    let word = name.strip_prefix("light_").filter(|_| nothing);
    word.map(str::to_owned).ok_or("I can't do that.")
}

/// Whether the lamp has a light to ask for: its ring's owner has said what it shows.
fn there(root: &Path) -> bool {
    pai_bus::Bus::new(root)
        .and_then(|bus| bus.latest(Light::TOPICS[1]))
        .is_ok_and(|said| said.is_some())
}

/// The answer to one of the seven; `None` for any other name, where `pai-actions` still does it
/// (an older lamp), and where there is no light.
pub(crate) async fn call(
    root: &Path,
    sockets: &Sockets,
    name: &str,
    args: &Value,
) -> Result<Option<Value>, String> {
    if FUNCTIONS.iter().all(|(known, _)| *known != name)
        || actions_has(&sockets.actions, name).await
        || !there(root)
    {
        return Ok(None);
    }
    let to = match to(name, args) {
        Ok(to) => to,
        Err(why) => return Ok(Some(json!({"ok": false, "error": why}))),
    };
    let root = root.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let args = json!({"to": to});
        match act_ask::call(
            &root,
            SOURCE,
            ActFrom::App,
            None,
            (TOOL, &args),
            LINE_WITHIN,
        ) {
            Ok(result) => Ok(Some(json!({"ok": true, "result": result}))),
            Err(NotDone::Said(why)) => Ok(Some(json!({"ok": false, "error": why}))),
            Err(NotDone::NotAsked(why)) => Ok(Some(json!({
                "ok": false, "code": why, "error": "the lamp can't change its light now"
            }))),
            Err(NotDone::Unknown) => Err("the lamp did not say whether its light changed".into()),
        }
    })
    .await
    .map_err(|_| "the ask for the light was lost".to_owned())?
}

/// The seven as `actions/tools` lists them, where there is a light; `actions/tools` adds those
/// `pai-actions` doesn't.
pub(crate) fn listed(root: &Path) -> Vec<Value> {
    if !there(root) {
        return Vec::new();
    }
    let one = |(name, description): &(&str, &str)| {
        let mut function = json!({"name": name, "description": description});
        if *name == COLOUR {
            function["parameters"] = json!({
                "type": "object",
                "properties": {"colour": {"type": "string", "enum": Light::COLOURS}},
                "required": ["colour"]
            });
        }
        function
    };
    FUNCTIONS.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_ipc::private_call::fake_server;

    /// A root with a light said, and the sockets of a lamp whose `pai-actions` lists `tools`.
    fn lamp(tools: &str, lit: bool) -> (std::path::PathBuf, Sockets) {
        let root = pai_ipc::eyes_who::test_root();
        std::fs::create_dir(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        if lit {
            let mut state = bus
                .publisher_declared(Light::TOPICS[1], &Light::declaration(), "test")
                .unwrap();
            state
                .publish_json(1, &Light::new(true, "warm", 3).unwrap())
                .unwrap();
        }
        let sockets = Sockets::under(&root.join("run"));
        std::fs::create_dir_all(&sockets.actions).unwrap();
        std::fs::write(sockets.actions.join("tools.json"), tools).unwrap();
        (root, sockets)
    }

    fn run<T>(future: impl Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(future)
    }

    /// Each of the seven is asked of `act/ask` as `light {to}`, an app's own ask, and the
    /// action layer's answer comes back under `result`. The stand-in lets `light` through.
    #[test]
    fn the_seven_are_asked_as_light() {
        let (root, sockets) = lamp(r#"{"tools":[]}"#, true);
        let said = json!({"result": "Done.", "say": "Done."});
        let answer = json!({"turn": "given", "result": said});
        let act = fake_server(
            &root,
            (pai_msgs::ActAskReply::SERVICE, pai_msgs::ActAskReply::STEM),
            "pai-act.service",
            7,
            move |_| Some(answer.clone()),
        );
        let words = [
            ("light_on", "on"),
            ("light_off", "off"),
            ("light_colour", "blue"),
            ("light_brighter", "brighter"),
            ("light_dimmer", "dimmer"),
            ("light_warmer", "warmer"),
            ("light_cooler", "cooler"),
        ];
        for (name, to) in words {
            let args = if name == COLOUR {
                json!({"colour": to})
            } else {
                json!({})
            };
            assert_eq!(
                run(call(&root, &sockets, name, &args)),
                Ok(Some(json!({"ok": true, "result": said}))),
                "{name}"
            );
        }
        let asked = act.join().unwrap();
        for (asked, (name, to)) in asked.iter().zip(words) {
            assert_eq!(asked["from"], "app", "{name}");
            assert_eq!(asked["asked_by"], asked["id"], "{name}");
            assert_eq!(asked["action"]["what"], "light", "{name}");
            assert_eq!(asked["action"]["args"], json!({"to": to}), "{name}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    /// What `pai-actions` could not do is refused in its words, and nothing is asked.
    #[test]
    fn what_the_light_has_no_word_for_is_refused() {
        let (root, sockets) = lamp(r#"{"tools":[]}"#, true);
        let refused = |name, args: Value| {
            run(call(&root, &sockets, name, &args)).unwrap().unwrap()["error"].clone()
        };
        for args in [
            json!({}),
            json!({"colour": "beige"}),
            json!({"colour": "blue", "rgb": [1, 2, 3]}),
        ] {
            assert_eq!(refused(COLOUR, args), NOT_A_COLOUR);
        }
        assert_eq!(refused("light_on", json!({"level": 5})), "I can't do that.");
        let _ = std::fs::remove_dir_all(root);
    }

    /// A lamp whose `pai-actions` still lists a function keeps it, a lamp with no light lists
    /// none, and no other name is the light's.
    #[test]
    fn an_older_lamp_and_a_lamp_with_no_light_are_left_to_pai_actions() {
        let (root, sockets) = lamp(r#"{"tools":[{"name":"light_on"}]}"#, true);
        for name in ["light_on", "light", "light_up", "volume_up"] {
            assert_eq!(run(call(&root, &sockets, name, &json!({}))), Ok(None));
        }
        assert_eq!(listed(&root).len(), 7);
        let _ = std::fs::remove_dir_all(root);
        let (root, sockets) = lamp(r#"{"tools":[]}"#, false);
        assert_eq!(run(call(&root, &sockets, "light_on", &json!({}))), Ok(None));
        assert!(listed(&root).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
