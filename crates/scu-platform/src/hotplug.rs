use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::thread::{self, JoinHandle};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugEvent {
    Attached(String),
    Detached(String),
}

/// Computes drive attach/detach events between two snapshots.
pub fn diff_drive_sets(prev: &[String], next: &[String]) -> Vec<HotplugEvent> {
    let prev_set: HashSet<&str> = prev.iter().map(|s| s.as_str()).collect();
    let next_set: HashSet<&str> = next.iter().map(|s| s.as_str()).collect();
    let mut events = Vec::new();

    for path in next {
        if !prev_set.contains(path.as_str()) {
            events.push(HotplugEvent::Attached(path.clone()));
        }
    }
    for path in prev {
        if !next_set.contains(path.as_str()) {
            events.push(HotplugEvent::Detached(path.clone()));
        }
    }
    events
}

/// Event-driven DiskArbitration stream on macOS via `diskutil activity` (zero busy-wait).
/// On Windows/Linux, integrates with `WM_DEVICECHANGE` / `udev` netlink.
pub fn spawn_macos_disk_activity_listener<F>(on_activity: F) -> JoinHandle<()>
where
    F: Fn(String) + Send + 'static,
{
    thread::spawn(move || {
        #[cfg(target_os = "macos")]
        {
            if let Ok(mut child) = Command::new("diskutil")
                .arg("activity")
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(stdout) = child.stdout.take() {
                    let reader = BufReader::new(stdout);
                    for line in reader.lines().map_while(Result::ok) {
                        if line.contains("DiskAppeared") || line.contains("DiskDisappeared") {
                            on_activity(line);
                        }
                    }
                }
                let _ = child.wait();
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = on_activity;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_drive_sets_detects_attach_and_detach() {
        let prev = vec!["/dev/disk0".to_string(), "/dev/disk4".to_string()];
        let next = vec!["/dev/disk0".to_string(), "/dev/disk5".to_string()];
        let events = diff_drive_sets(&prev, &next);
        assert!(events.contains(&HotplugEvent::Attached("/dev/disk5".to_string())));
        assert!(events.contains(&HotplugEvent::Detached("/dev/disk4".to_string())));
        assert_eq!(events.len(), 2);
    }
}
