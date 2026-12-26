//! What a body waiting for help knows, carried in its existing diagnostic.
//! Words in the diagnostic are for older readers, never model input.
use crate::Diagnostic;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyPart {
    BaseYaw,
    Shoulder,
    Elbow,
    HeadRoll,
    HeadPitch,
    /// The fold as a whole, when no single motor was at fault.
    Arm,
    /// Setup is missing, not a joint fault.
    Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyNeed {
    GentlyCenter,
    HeadHeldUpNeedsSupport,
    GentlyFoldArm,
    ArmWrappedBringForwardThenGentlyFold,
    RecoveryStoppedGentlyFoldArm,
    ArmOffPathGentlyFoldThenPowerCycle,
    ArmFaultPowerCycle,
    ArmHotCoolBeforePowerCycle,
    SetUpHome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HelpState {
    Asking,
    /// Still out of place. The legacy announcement window has ended.
    Quiet,
    /// The body observed the cause of recovery, not who helped.
    PoseBackInRange,
    ArmFolded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyHelp {
    /// First observation in this episode on the boot's monotonic clock.
    pub since_us: u64,
    pub joint: BodyPart,
    pub need: BodyNeed,
    pub state: HelpState,
}

/// What the body needs somebody to do now, as `body/hand` says it (contract 0.355).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Needed {
    pub joint: BodyPart,
    pub need: BodyNeed,
}

impl Needed {
    /// In words, told to the lamp of itself.
    pub fn fact(&self) -> String {
        use BodyNeed::*;
        use BodyPart::*;
        let part = match self.joint {
            BaseYaw => "base",
            Shoulder => "shoulder",
            Elbow => "elbow",
            HeadRoll | HeadPitch => "head",
            Arm => "arm",
            Body => "body",
        };
        match self.need {
            GentlyCenter => format!("Your {part} is turned too far and needs a gentle turn back to the middle."),
            HeadHeldUpNeedsSupport => "Your head is tipped up and needs gentle support without pushing it down.".into(),
            GentlyFoldArm => format!("Your {part} has not folded all the way. Your arm needs to be folded gently down."),
            ArmWrappedBringForwardThenGentlyFold => format!("Your {part} is bent too far back. Your arm needs to be brought gently forward before folding it down."),
            RecoveryStoppedGentlyFoldArm => format!("Your {part} stopped partway. Your arm needs to be folded gently down."),
            ArmOffPathGentlyFoldThenPowerCycle => format!("Your {part} is out of position. Your arm needs to be folded gently down before turning the whole lamp off and back on."),
            ArmFaultPowerCycle => format!("The lamp cannot stand because of its {part}. The whole lamp needs to be turned off and back on."),
            ArmHotCoolBeforePowerCycle => format!("Your {part} is hot. It must cool down before anyone turns the lamp off and back on."),
            SetUpHome => "Your resting position is missing. The lamp needs to be set up again to learn its resting position.".into(),
        }
    }
}

impl BodyHelp {
    pub const KEY: &str = "body_help";

    /// One current fact for both the world's account and the request for
    /// help. Recovery ends it. No words from the diagnostic enter the model.
    pub fn fact(&self) -> Option<String> {
        if matches!(
            self.state,
            HelpState::PoseBackInRange | HelpState::ArmFolded
        ) {
            return None;
        }
        let (joint, need) = (self.joint, self.need);
        Some(Needed { joint, need }.fact())
    }

    pub fn read(report: &Diagnostic) -> Option<Self> {
        if report.name != "body" {
            return None;
        }
        let value = report.values.iter().find(|v| v.key == Self::KEY)?;
        serde_json::from_str(&value.value).ok()
    }
}
