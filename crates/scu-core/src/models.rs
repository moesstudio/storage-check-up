use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OsPlatform {
    Macos,
    Windows,
    Linux,
    Ios,
    Android,
}

impl OsPlatform {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Macos => "macos",
            Self::Windows => "windows",
            Self::Linux => "linux",
            Self::Ios => "ios",
            Self::Android => "android",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeStatus {
    Online,
    Stale,
    Offline,
}

impl NodeStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Stale => "stale",
            Self::Offline => "offline",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteNode {
    pub id: String,
    pub name: String,
    pub os_platform: OsPlatform,
    pub agent_version: String,
    pub endpoint_url: Option<String>,
    pub public_key_fingerprint: Option<String>,
    pub last_heartbeat_at: Option<String>,
    pub status: NodeStatus,
    pub is_local: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DriveInterface {
    SATA,
    NVMe,
    USB,
    SAS,
    Virtual,
    MobileFlash,
}

impl DriveInterface {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::SATA => "SATA",
            Self::NVMe => "NVMe",
            Self::USB => "USB",
            Self::SAS => "SAS",
            Self::Virtual => "Virtual",
            Self::MobileFlash => "MobileFlash",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthDeduction {
    pub attr_id: u32,
    pub attr_name: String,
    pub points: u8,
    pub reason: String,
    pub severity: SmartSeverity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveSummary {
    pub id: String,
    pub node_id: String,
    pub node_name: String,
    pub is_remote: bool,
    pub device_path: String,
    pub model: String,
    pub serial: String,
    pub firmware: String,
    pub interface: DriveInterface,
    pub capacity_bytes: u64,
    pub health_pct: Option<u8>,
    pub performance_pct: Option<u8>,
    pub status_text: String,
    pub estimated_days_left: Option<u32>,
    pub power_on_hours: Option<u64>,
    pub total_bytes_written: Option<u64>,
    pub temp_current_c: Option<f64>,
    pub temp_min_c: Option<f64>,
    pub temp_max_c: Option<f64>,
    pub supports_smart: bool,
    pub is_system_boot: bool,
    pub usb_bridge_limited: bool,
    pub last_seen_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveOverview {
    pub drive: DriveSummary,
    pub deductions: Vec<HealthDeduction>,
    pub recommendations: Vec<String>,
    pub active_alert_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SmartSeverity {
    Ok,
    Warn,
    Critical,
}

impl SmartSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Critical => "critical",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartAttribute {
    pub id: String,
    pub drive_id: String,
    pub attr_id: u32,
    pub name: String,
    pub current_val: Option<i64>,
    pub worst_val: Option<i64>,
    pub threshold_val: Option<i64>,
    pub raw_value: String,
    pub normalized_unit: String,
    pub severity: SmartSeverity,
    pub deduction_pts: u8,
    pub description: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionInfo {
    pub name: String,
    pub device_node: String,
    pub filesystem: String,
    pub mount_point: Option<String>,
    pub size_bytes: u64,
    pub used_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveHardwareInfo {
    pub drive_id: String,
    pub model: String,
    pub serial: String,
    pub firmware: String,
    pub interface: DriveInterface,
    pub transport_mode: String,
    pub capacity_bytes: u64,
    pub sector_size_bytes: u32,
    pub trim_supported: bool,
    pub smart_supported: bool,
    pub buffer_size_bytes: Option<u64>,
    pub form_factor: String,
    pub bus_detail: String,
    pub usb_bridge_chip: Option<String>,
    pub partitions: Vec<PartitionInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemperatureSample {
    pub recorded_at: String,
    pub temp_c: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TempSeries {
    pub drive_id: String,
    pub range: String,
    pub sensor_supported: bool,
    pub current_c: Option<f64>,
    pub min_c: Option<f64>,
    pub avg_c: Option<f64>,
    pub max_c: Option<f64>,
    pub warn_threshold_c: f64,
    pub critical_threshold_c: f64,
    pub samples: Vec<TemperatureSample>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceSample {
    pub recorded_at: String,
    pub read_bps: u64,
    pub write_bps: u64,
    pub read_iops: u64,
    pub write_iops: u64,
    pub active_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerfSnapshot {
    pub drive_id: String,
    pub current_read_bps: u64,
    pub current_write_bps: u64,
    pub current_read_iops: u64,
    pub current_write_iops: u64,
    pub active_pct: f64,
    pub queue_depth: u32,
    pub bottleneck_warning: Option<String>,
    pub samples: Vec<PerformanceSample>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceTestMode {
    Read,
    Write,
    Reinit,
    Refresh,
}

impl SurfaceTestMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Reinit => "reinit",
            Self::Refresh => "refresh",
        }
    }

    pub fn is_destructive(&self) -> bool {
        !matches!(self, Self::Read)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceTestStatus {
    Running,
    Paused,
    Completed,
    Aborted,
}

impl SurfaceTestStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Aborted => "aborted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceBlockState {
    Untested = 0,
    Good = 1,
    Slow = 2,
    Weak = 3,
    Bad = 4,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceTestRun {
    pub id: String,
    pub drive_id: String,
    pub mode: SurfaceTestMode,
    pub status: SurfaceTestStatus,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub total_blocks: u32,
    pub completed_blocks: u32,
    pub bad_blocks: u32,
    pub weak_blocks: u32,
    pub slow_blocks: u32,
    pub speed_mbps: f64,
    pub block_states: Vec<SurfaceBlockState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceTestAction {
    Pause,
    Resume,
    Abort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertMetric {
    Temp,
    Health,
    SmartAttr,
    BadSector,
}

impl AlertMetric {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Temp => "temp",
            Self::Health => "health",
            Self::SmartAttr => "smart_attr",
            Self::BadSector => "bad_sector",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertChannel {
    OsNotify,
    Sound,
    Email,
    Discord,
    Slack,
    Telegram,
    Ntfy,
    Webhook,
    Script,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertRule {
    pub id: String,
    pub drive_id: Option<String>,
    pub metric: AlertMetric,
    pub warn_threshold: f64,
    pub critical_threshold: f64,
    pub channels: Vec<AlertChannel>,
    pub webhook_url: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertRuleInput {
    pub id: Option<String>,
    pub drive_id: Option<String>,
    pub metric: AlertMetric,
    pub warn_threshold: f64,
    pub critical_threshold: f64,
    pub channels: Vec<AlertChannel>,
    pub webhook_url: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogSeverity {
    Info,
    Warn,
    Critical,
}

impl LogSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Critical => "critical",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEvent {
    pub id: String,
    pub drive_id: Option<String>,
    pub drive_model: Option<String>,
    pub node_id: String,
    pub occurred_at: String,
    pub severity: LogSeverity,
    pub code: String,
    pub message: String,
    pub acknowledged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SelfTestKind {
    Short,
    Extended,
    Conveyance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SelfTestState {
    Idle,
    Running,
    Passed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfTestStatus {
    pub drive_id: String,
    pub test_kind: SelfTestKind,
    pub state: SelfTestState,
    pub progress_pct: u8,
    pub estimated_seconds: u32,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub summary: String,
    pub nvme_mapped: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingQrPayload {
    pub pairing_code: String,
    pub endpoint_url: String,
    pub qr_uri: String,
    pub expires_at: String,
    pub public_key_fingerprint: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormat {
    Html,
    Json,
    Csv,
    Txt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportRequest {
    pub drive_id: Option<String>,
    pub format: ReportFormat,
    pub mask_serials: bool,
    pub dest_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportResult {
    pub dest_path: String,
    pub format: ReportFormat,
    pub bytes_written: usize,
    pub serials_masked: bool,
    pub preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveTelemetryBundle {
    pub overview: DriveOverview,
    pub attributes: Vec<SmartAttribute>,
    pub hardware: DriveHardwareInfo,
    pub temperature: TempSeries,
    pub logs: Vec<LogEvent>,
}
