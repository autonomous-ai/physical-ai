//! "Shall I remember you?", to somebody whose face was added from a photo (contract 0.300).
//!
//! - `world/state` says beside a person that their face came from a photo, and that they weren't asked yet.
//!   Then the question is due, as a reminder is ([`crate::owed`]): the talk tells them of the photo and the
//!   name, which only the eyes have, and asks, when it is its turn. Once they have heard it the eyes are told.
//!   Cut before the question, it stays due: the eyes let a face go whose person was asked and left without an
//!   answer.
//! - Their answer is judged as for all that waits for a yes ([`crate::asked_first`]), and only what the person
//!   with that very face says. With their yes the face is kept, with their no it goes.
//! - Later in the talk or the day, `keep_photo_face` is theirs to ask for. It asks first.
use crate::asked_first::{self, Asked, For, Whose};
use crate::model::Call;
use crate::{Answer, Mind, Yes, acts, clock};
use pai_msgs::PhotoAsk;
use serde_json::{Value, json};

/// What they are asked, as it goes on from "You asked somebody" ([`Asked::whether`]).
const WHETHER: &str = "whether you may remember their face, which somebody gave you from a photo";

/// The number of the face in view that came from a photo, and whether its person was asked about it.
fn in_view(world: &Value) -> Option<(u64, PhotoAsk)> {
    let people = world["people"].as_array()?;
    people.iter().find_map(|one| {
        let asked = serde_json::from_value(one["photo"].clone()).ok()?;
        Some((one["face"]["n"].as_u64()?, asked))
    })
}

/// The number of the face whose person is still to be asked.
pub(crate) fn to_ask(world: &Value) -> Option<u64> {
    let one = in_view(world).filter(|(_, asked)| *asked == PhotoAsk::ToAsk);
    one.map(|(face, _)| face)
}

fn keep(keep: bool) -> Call {
    Call {
        id: "photo".to_owned(),
        name: acts::KEEP_PHOTO_FACE.to_owned(),
        args: json!({"keep": keep}),
    }
}

/// The question the decision `id` puts to whoever has the face numbered `face`.
pub(crate) fn asked(face: u64, id: &str) -> Asked {
    let now_us = clock::now_us();
    Asked {
        of: For::Call {
            call: keep(true),
            on_no: Some(keep(false)),
        },
        whether: WHETHER.to_owned(),
        will: None,
        whose: Whose::Face(face),
        while_last: false,
        line: id.to_owned(),
        at_us: now_us,
        first_us: now_us,
        said: true,
        // The voice says what was heard of it.
        question: String::new(),
    }
}

/// What the talk is told while somebody in view was asked and hasn't said.
pub(crate) fn note(world: Option<&Value>) -> String {
    match world.and_then(in_view) {
        Some((_, PhotoAsk::Asked)) => format!(
            "\n\n(For you to know: somebody gave you a photo of the person in front of you. You asked them \
             whether you may remember them, and they haven't said. When they come back to it by \
             themselves, there is {}.)",
            acts::KEEP_PHOTO_FACE
        ),
        _ => String::new(),
    }
}

impl Mind {
    /// Whether the person from the photo said yes to being remembered: none, or what the model is told in
    /// place of it.
    pub(crate) async fn photo_yes(
        &self,
        call: &Call,
        turn: u64,
        answer: &mut Answer,
    ) -> Option<Value> {
        // The question they answered knows whose face it is of. The world is asked only for a call
        // of the talk's own.
        let of_a_photo =
            |asked: &Asked| (asked.call()).is_some_and(|call| call.name == acts::KEEP_PHOTO_FACE);
        let mut photos = answer.their_yes.iter().map(|(asked, ..)| asked);
        let answered = (answer.whose_yes(call))
            .or_else(|| {
                photos
                    .find(|asked| of_a_photo(asked))
                    .map(|asked| &asked.whose)
            })
            .cloned();
        let whose = match answered {
            Some(whose) => whose,
            None => match self.world().await.as_ref().and_then(in_view) {
                Some((face, _)) => Whose::Face(face),
                None => return Some(acts::not_taken("not_here")),
            },
        };
        let asked = (acts::KEEP_PHOTO_FACE, WHETHER, whose);
        match self.their_yes(call, asked, turn, answer) {
            Yes::Said => None,
            Yes::Already => Some(asked_first::done_already()),
            Yes::Cut => Some(acts::not_taken(crate::rules::why::CUT)),
            Yes::AskFirst | Yes::SaidNo | Yes::TooSoon => Some(asked_first::ask_first(WHETHER)),
        }
    }
}
