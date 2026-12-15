pub mod backend;
pub mod identity;
pub mod models;
pub mod report;
pub mod rle;
pub mod safety;
pub mod scoring;

#[cfg(test)]
mod tests {
    use crate::backend::build_demo_dataset;
    use crate::identity::{mask_serial, normalize_drive_id, serial_last4};
    use crate::models::{
        DriveInterface, ReportFormat, SmartAttribute, SmartSeverity, SurfaceBlockState,
        SurfaceTestMode,
    };
    use crate::report::{render_report, ReportInput};
    use crate::rle::{decode_block_states, encode_block_states};
    use crate::safety::{validate_surface_test_request, SurfaceSafetyError};
    use crate::scoring::evaluate_drive_health;

    #[test]
    fn normalizes_paths_across_platforms() {
        let win = normalize_drive_id("node-a", r"\\.\PhysicalDrive0", "ABC1234");
        let mac = normalize_drive_id("node-a", "/dev/disk0", "ABC1234");
        let lin = normalize_drive_id("node-a", "/dev/nvme0n1", "ABC1234");
        assert_eq!(win, "node-a:win-physicaldrive0:abc1234");
        assert_eq!(mac, "node-a:disk0:abc1234");
        assert_eq!(lin, "node-a:nvme0n1:abc1234");
    }

    #[test]
    fn transparent_scoring_deducts_pending_sectors() {
        let attrs = vec![SmartAttribute {
            id: "d:197".into(),
            drive_id: "d".into(),
            attr_id: 197,
            name: "Current Pending Sector Count".into(),
            current_val: Some(96),
            worst_val: Some(96),
            threshold_val: Some(0),
            raw_value: "4".into(),
            normalized_unit: "sectors".into(),
            severity: SmartSeverity::Warn,
            deduction_pts: 14,
            description: "Pending sectors".into(),
            updated_at: "2026-12-15T00:00:00Z".into(),
        }];

        let eval = evaluate_drive_health(DriveInterface::SATA, true, &attrs, Some(40.0), Some(1000));
        assert_eq!(eval.health_pct, 86);
        assert_eq!(eval.deductions.len(), 1);
        assert_eq!(eval.deductions[0].points, 14);
        assert!(eval.status_text.contains("86%"));
    }

    #[test]
    fn surface_safety_enforces_all_three_gates() {
        let ds = build_demo_dataset();
        let boot_drive = &ds.drives[0].0;
        let data_drive = &ds.drives[1].0;

        // Read mode is always safe
        assert!(validate_surface_test_request(boot_drive, SurfaceTestMode::Read, None, true).is_ok());

        // Remote destructive mode is blocked
        assert_eq!(
            validate_surface_test_request(data_drive, SurfaceTestMode::Write, Some("219A"), true),
            Err(SurfaceSafetyError::RemoteDestructiveForbidden("write".into()))
        );

        // Boot drive destructive mode is blocked
        assert!(matches!(
            validate_surface_test_request(boot_drive, SurfaceTestMode::Reinit, Some("A02E"), false),
            Err(SurfaceSafetyError::BootOrMountedVolumeProtected { .. })
        ));

        // Mismatched serial confirmation is blocked
        assert!(matches!(
            validate_surface_test_request(data_drive, SurfaceTestMode::Write, Some("0000"), false),
            Err(SurfaceSafetyError::SerialConfirmationMismatch { .. })
        ));

        // Valid confirmation succeeds on non-boot local drive
        let expected = serial_last4(&data_drive.serial);
        assert!(validate_surface_test_request(
            data_drive,
            SurfaceTestMode::Refresh,
            Some(&expected),
            false
        )
        .is_ok());
    }

    #[test]
    fn rle_roundtrip_preserves_10k_blocks() {
        let mut states = vec![SurfaceBlockState::Good; 10_000];
        states[42] = SurfaceBlockState::Slow;
        states[500] = SurfaceBlockState::Weak;
        states[9999] = SurfaceBlockState::Bad;
        let encoded = encode_block_states(&states);
        assert!(encoded.len() < 100);
        let decoded = decode_block_states(&encoded);
        assert_eq!(decoded, states);
    }

    #[test]
    fn report_masks_serials_when_requested() {
        let ds = build_demo_dataset();
        let drives: Vec<_> = ds.drives.iter().map(|(s, _, _)| s.clone()).collect();
        let txt = render_report(&ReportInput {
            drives: &drives,
            attributes_by_drive: &[],
            logs: &ds.logs,
            format: ReportFormat::Txt,
            mask_serials: true,
        });
        assert!(!txt.contains(&drives[0].serial));
        assert!(txt.contains(&mask_serial(&drives[0].serial)));
    }
}
