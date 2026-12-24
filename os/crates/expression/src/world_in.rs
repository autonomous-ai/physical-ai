//! What the planner takes from the lamp's one picture (`world/state`): each
//! fact as the input it already is to the engine, so the engine weighs it as
//! it did when the sense said it.
use crate::Input;
use pai_msgs::{ClockStamp, RoomState, WorldView};

/// The inputs in `view`, stamped as it was, and the view itself last.
pub fn inputs(stamp: ClockStamp, view: WorldView) -> Vec<Input> {
    vec![
        Input::Room {
            stamp: stamp.clone(),
            value: RoomState {
                state: view.state.room,
                another_voice: None,
            },
        },
        Input::World {
            stamp,
            value: Box::new(view),
        },
    ]
}
