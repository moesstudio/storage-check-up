use thiserror::Error;

use crate::identity::serial_last4;
use crate::models::{DriveSummary, SurfaceTestMode};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SurfaceSafetyError {
    #[error("Destructive surface modes ({0}) are blocked on remote connections.")]
    RemoteDestructiveForbidden(String),

    #[error("Cannot run a destructive {mode} test on mounted system or boot drive {drive}.")]
    BootOrMountedVolumeProtected { mode: String, drive: String },

    #[error("Confirmation mismatch: type the last 4 characters of the drive serial ({expected}) to proceed.")]
    SerialConfirmationMismatch { expected: String },

    #[error("Cannot run destructive write tests while the drive has no readable serial number.")]
    MissingSerialForConfirmation,
}

/// Three independent backend safety gates for destructive surface tests:
/// 1. Disable destructive modes over remote API (`is_remote == true`).
/// 2. Refuse mounted / system boot drives for destructive modes.
/// 3. Require exact `confirm_serial_last4` match.
pub fn validate_surface_test_request(
    drive: &DriveSummary,
    mode: SurfaceTestMode,
    confirm_serial_last4: Option<&str>,
    is_remote: bool,
) -> Result<(), SurfaceSafetyError> {
    if !mode.is_destructive() {
        return Ok(());
    }

    if is_remote {
        return Err(SurfaceSafetyError::RemoteDestructiveForbidden(
            mode.as_str().to_string(),
        ));
    }

    if drive.is_system_boot {
        return Err(SurfaceSafetyError::BootOrMountedVolumeProtected {
            mode: mode.as_str().to_string(),
            drive: drive.model.clone(),
        });
    }

    let expected = serial_last4(&drive.serial);
    if expected.is_empty() {
        return Err(SurfaceSafetyError::MissingSerialForConfirmation);
    }

    let provided = confirm_serial_last4
        .map(|s| s.trim().to_ascii_uppercase())
        .unwrap_or_default();

    if provided != expected {
        return Err(SurfaceSafetyError::SerialConfirmationMismatch { expected });
    }

    Ok(())
}
