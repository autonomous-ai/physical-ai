//! The camera beside a session: where its frames are, as the voice worker's
//! flags give it, and the receipt of a frame offered to a request.
use crate::{camera_config::CameraConfig, camera_worker::FRAME_SOCKET, process::parse_boot};
use pai_turn_owner::{BootId, CameraGrant};
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

/// Host dequeue age, not an assertion about sensor exposure or model perception.
pub const MAX_FRAME_AGE_US: u64 = 250_000;

#[derive(Clone, Debug)]
pub struct Source {
    pub socket: PathBuf,
    pub camera: BootId,
    pub source: String,
    pub width: u32,
    pub height: u32,
    pub max_frame_bytes: usize,
}
impl Source {
    pub fn configured(directory: &Path, camera: BootId, config: &CameraConfig) -> io::Result<Self> {
        config.capture()?;
        if config.width > 640 || config.height > 480 || config.max_frame_bytes > 1024 * 1024 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "chat camera requires explicit MJPEG at most 640x480 and a buffer at most 1 MiB; 320x240 is recommended",
            ));
        }
        Ok(Self {
            socket: directory.join(FRAME_SOCKET),
            camera,
            source: config.source.clone(),
            width: config.width,
            height: config.height,
            max_frame_bytes: config.max_frame_bytes,
        })
    }
    pub fn arguments(&self) -> Vec<String> {
        vec![
            "--camera-context".into(),
            crate::process::boot_text(self.camera),
            self.source.clone(),
            self.width.to_string(),
            self.height.to_string(),
            self.max_frame_bytes.to_string(),
        ]
    }
    pub fn parse(directory: &Path, arguments: &[String]) -> io::Result<Option<Self>> {
        if arguments.is_empty() {
            return Ok(None);
        }
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid camera context arguments",
            )
        };
        let [flag, camera, source, width, height, size] = arguments else {
            return Err(invalid());
        };
        if flag != "--camera-context" {
            return Err(invalid());
        }
        let (width, height, max_frame_bytes) = (
            width.parse().map_err(|_| invalid())?,
            height.parse().map_err(|_| invalid())?,
            size.parse().map_err(|_| invalid())?,
        );
        pai_camera::SourceId::new(source).map_err(io::Error::other)?;
        if !(1..=640).contains(&width)
            || !(1..=480).contains(&height)
            || !(4..=1024 * 1024).contains(&max_frame_bytes)
        {
            return Err(invalid());
        }
        Ok(Some(Self {
            socket: directory.join(FRAME_SOCKET),
            camera: parse_boot(camera)?,
            source: source.clone(),
            width,
            height,
            max_frame_bytes,
        }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Accepted into a bounded image slot, not delivered/understood proof.
    Queued,
    CameraUnavailable,
    PrivacyClosed,
    InputClosed,
    ConnectionChanged,
    Expired,
    Oversize,
    InvalidFrame,
    ClockUncertain,
    ProviderRefused,
    RevokedUnsent,
    RevokedInFlight,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub request: u64,
    pub session: u64,
    pub camera_worker: BootId,
    pub camera_grant: Option<CameraGrant>,
    /// Provider-local monotonic token for an observed CameraGrant. It is not
    /// the controller's private camera-generation representation.
    pub export_generation: u64,
    pub frame_sequence: Option<u64>,
    pub capture_epoch: Option<u64>,
    pub dequeue_started_at_us: Option<u64>,
    pub dequeue_completed_at_us: Option<u64>,
    pub copied_at_us: Option<u64>,
    pub bytes: Option<usize>,
    pub at_us: u64,
    pub outcome: Outcome,
    pub coalesced_receipts: u64,
}
