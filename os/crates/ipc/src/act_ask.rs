//! How a part that isn't the talker asks an act for a person, by its name (`volume_to`): of the
//! action layer (`act/ask`), which gives it its turn, asks the part that does it, and hands back
//! that part's own answer. Never asked twice: an act nobody confirmed may have been done.
use pai_msgs::{ActAskReply, ActFrom, ActRequest, ActionKind, StepAction};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io, path::Path, time::Duration};

const ACT: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-act.service", "pai")];

/// Why an act has no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotDone {
    /// Nothing was asked of the part that does it: why, as a code.
    NotAsked(String),
    /// The part said no, in its own words.
    Said(String),
    /// It was asked, and may have been done.
    Unknown,
}

/// `name` with `args`, asked of the action layer on the bus at `root` as `source`, all within
/// `within`: the part's own result. `asked_by` is the line a person asked it in; an app's own ask is
/// its person's.
pub fn call(
    root: &Path,
    source: &'static str,
    from: ActFrom,
    asked_by: Option<&str>,
    (name, args): (&str, &Value),
    within: Duration,
) -> Result<Value, NotDone> {
    let id = crate::actions_call::call_id(source);
    let own = (from == ActFrom::App).then(|| id.clone());
    let request = ActRequest {
        id,
        at_us: crate::monotonic_us().max(1),
        cause: asked_by.map(str::to_owned),
        asked_by: asked_by.map(str::to_owned).or(own),
        from,
        action: StepAction {
            kind: ActionKind::Call,
            what: name.to_owned(),
            answers: None,
            args: args
                .as_object()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .collect::<BTreeMap<_, _>>(),
        },
        when: None,
        drawn: None,
        work: None,
        piece: None,
        said_us: None,
        caller: None,
    };
    let bad = || NotDone::NotAsked("bad_request".into());
    if !(args.is_object() || args.is_null()) || request.check().is_err() {
        return Err(bad());
    }
    let reply = crate::private_call::ask(
        root,
        ActAskReply::SERVICE,
        ActAskReply::STEM,
        ACT,
        source,
        &json!(request),
        within,
    )
    .map_err(|error| match error.kind() {
        io::ErrorKind::NotConnected | io::ErrorKind::PermissionDenied => {
            NotDone::NotAsked("not_there".into())
        }
        _ => NotDone::Unknown,
    })?;
    let reply: ActAskReply = serde_json::from_value(reply).map_err(|_| NotDone::Unknown)?;
    let result = reply.result.unwrap_or_else(|| json!({}));
    match (reply.turn.as_str(), reply.why) {
        ("given", _) => Ok(result),
        ("refused", why) => Err(match (result["error"].as_str(), why) {
            (Some(said), _) => NotDone::Said(said.to_owned()),
            // The part was asked, and no answer that says anything came.
            (None, Some(why)) if ["no_answer", "refused"].contains(&why.as_str()) => {
                NotDone::Unknown
            }
            (None, Some(why)) => NotDone::NotAsked(why),
            (None, None) => NotDone::Unknown,
        }),
        _ => Err(NotDone::Unknown),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_asks_as_its_person_and_hears_the_parts_own_answer() {
        let root = crate::eyes_who::test_root();
        std::fs::create_dir(&root).unwrap();
        pai_bus::Bus::new(&root).unwrap();
        let mut answers = [
            json!({"turn": "given", "result": {"level": {"volume": 35}}}),
            json!({"turn": "refused", "why": "refused", "result": {"error": "No volume here."}}),
            json!({"turn": "refused", "why": "no_answer"}),
            json!({"turn": "refused", "why": "not_there"}),
        ]
        .into_iter();
        let serving = crate::private_call::fake_server(
            &root,
            (ActAskReply::SERVICE, ActAskReply::STEM),
            "pai-act.service",
            4,
            move |_| answers.next(),
        );
        let args = json!({"volume": 35});
        let ask = || {
            call(
                &root,
                "cloud",
                ActFrom::App,
                None,
                ("volume_to", &args),
                Duration::from_secs(5),
            )
        };
        assert_eq!(ask(), Ok(json!({"level": {"volume": 35}})));
        assert_eq!(ask(), Err(NotDone::Said("No volume here.".into())));
        assert_eq!(ask(), Err(NotDone::Unknown));
        assert_eq!(ask(), Err(NotDone::NotAsked("not_there".into())));
        let asked = serving.join().unwrap();
        let request: ActRequest = serde_json::from_value(asked[0].clone()).unwrap();
        assert_eq!(request.check(), Ok(()));
        assert_eq!(request.from, ActFrom::App);
        assert_eq!(request.asked_by.as_ref(), Some(&request.id));
        assert_eq!(json!(request.action.args), args);
        std::fs::remove_dir_all(root).unwrap();
    }
}
