//! A person's "what can you do?" has one reader. The skill notes know the
//! product. Only the running parts know which of those things work here.
use crate::{Line, Mind, now::Now, status};
use pai_msgs::ActLibrary;
use serde_json::{Value, json};

impl Mind {
    /// Use this turn's act vocabulary and the existing, independent status
    /// reads. In particular, the line that authorizes accounts is never a model argument.
    pub(super) async fn abilities(&self, line: &Line, library: &ActLibrary) -> Value {
        let line_id = line.line.clone();
        let (links, work, device) = (
            self.senses.clone(),
            self.senses.clone(),
            self.senses.clone(),
        );
        let (accounts, computer, settings, world, (skills, here)) = tokio::join!(
            tokio::task::spawn_blocking(move || links.accounts(&line_id)),
            tokio::task::spawn_blocking(move || status::with_agent(
                work.status(status::COMPUTER),
                work.agent()
            )),
            tokio::task::spawn_blocking(move || device.status(status::SETTINGS)),
            self.world(),
            self.skills_listed()
        );
        let reply = |read: Result<Value, tokio::task::JoinError>| {
            status::told(read.unwrap_or_else(|_| status::none(status::why::FAILED)))
        };
        let mut settings = reply(settings);
        if let Some(fields) = settings.as_object_mut()
            && fields.get("ok") == Some(&Value::Bool(true))
        {
            let seeing = ["camera", "may_notice_what_people_do", "may_read_faces"];
            fields.retain(|name, _| seeing.contains(&name.as_str()));
            for field in seeing {
                fields.entry(field).or_insert_with(|| json!("unknown"));
            }
        }
        json!({
            "ok":true,
            "moves":moves(world.as_ref(), library),
            "skill_switches":skills.switches(crate::clock::now_us(), here.as_ref()),
            "accounts":reply(accounts),
            "computer":reply(computer),
            "seeing":settings,
        })
    }
}

/// An act on disk says nothing about a body that can't move.
fn moves(world: Option<&Value>, library: &ActLibrary) -> Value {
    let Some(world) = world else {
        return status::told(status::none(status::why::AWAY));
    };
    let now = Now::of(world);
    if now
        .unwell
        .iter()
        .any(|part| part.part == "body" && part.level != pai_msgs::Level::Warn)
    {
        return status::none("body offline");
    }
    let Some(body) = now.posture else {
        return status::none("posture unknown");
    };
    if body.waits_for_hand {
        return status::none("waiting for a hand");
    }
    if library.acts.is_empty() {
        return status::none("act library unknown");
    }
    json!({"posture":body.stand,"in_library":library.moves().collect::<Vec<_>>()})
}
