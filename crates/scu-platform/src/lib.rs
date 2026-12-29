use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use scu_core::backend::StorageBackend;
use scu_core::models::{
    DriveHardwareInfo, DriveSummary, PerformanceSample, RemoteNode, SmartAttribute,
};

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "linux")]
pub mod linux;

pub mod hotplug;
pub mod mobile;
pub mod smartctl;
pub mod surface;

#[derive(Clone)]
pub struct HostStorageBackend {
    cache: Arc<Mutex<Option<(Instant, Vec<(DriveSummary, DriveHardwareInfo, Vec<SmartAttribute>)>)>>>,
}

impl HostStorageBackend {
    pub fn new() -> Self {
        Self {
            cache: Arc::new(Mutex::new(None)),
        }
    }

    pub fn invalidate_cache(&self) {
        if let Ok(mut guard) = self.cache.lock() {
            *guard = None;
        }
    }

    fn discover_uncached(&self) -> Vec<(DriveSummary, DriveHardwareInfo, Vec<SmartAttribute>)> {
        #[cfg(target_os = "macos")]
        {
            return macos::discover_macos_drives();
        }
        #[cfg(target_os = "windows")]
        {
            return windows::discover_windows_drives();
        }
        #[cfg(target_os = "linux")]
        {
            return linux::discover_linux_drives();
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        {
            return mobile::discover_mobile_storage();
        }
    }
}

impl Default for HostStorageBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl StorageBackend for HostStorageBackend {
    fn discover_local_node(&self) -> RemoteNode {
        #[cfg(target_os = "macos")]
        {
            return macos::local_node();
        }
        #[cfg(target_os = "windows")]
        {
            return windows::local_node();
        }
        #[cfg(target_os = "linux")]
        {
            return linux::local_node();
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        {
            return mobile::local_node();
        }
    }

    fn discover_drives(&self) -> Vec<(DriveSummary, DriveHardwareInfo, Vec<SmartAttribute>)> {
        if let Ok(guard) = self.cache.lock() {
            if let Some((ts, cached)) = guard.as_ref() {
                if ts.elapsed() < Duration::from_secs(15) {
                    return cached.clone();
                }
            }
        }
        let fresh = self.discover_uncached();
        if let Ok(mut guard) = self.cache.lock() {
            *guard = Some((Instant::now(), fresh.clone()));
        }
        fresh
    }

    fn read_performance_sample(&self, drive_id: &str) -> Option<PerformanceSample> {
        #[cfg(target_os = "macos")]
        {
            let _ = drive_id;
            return macos::sample_disk_io();
        }
        #[cfg(target_os = "linux")]
        {
            return linux::sample_disk_io(drive_id);
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            let _ = drive_id;
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_backend_returns_local_node_and_handles_discovery() {
        let backend = HostStorageBackend::new();
        let node = backend.discover_local_node();
        assert!(node.is_local);
        let drives = backend.discover_drives();
        // On macOS/Linux/Windows CI or desktop, discovery runs cleanly without panics.
        for (summary, hw, _) in &drives {
            assert!(!summary.id.is_empty());
            assert_eq!(summary.id, hw.drive_id);
        }
    }
}
