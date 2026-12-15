export type OsPlatform = "macos" | "windows" | "linux" | "ios" | "android";
export type NodeStatus = "online" | "stale" | "offline";
export type DriveInterface = "SATA" | "NVMe" | "USB" | "SAS" | "Virtual" | "MobileFlash";
export type SmartSeverity = "ok" | "warn" | "critical";
export type SurfaceTestMode = "read" | "write" | "reinit" | "refresh";
export type SurfaceTestStatus = "running" | "paused" | "completed" | "aborted";
export type SurfaceTestAction = "pause" | "resume" | "abort";
export type SurfaceBlockState = "untested" | "good" | "slow" | "weak" | "bad";
export type AlertMetric = "temp" | "health" | "smart_attr" | "bad_sector";
export type AlertChannel =
  | "os_notify"
  | "sound"
  | "email"
  | "discord"
  | "slack"
  | "telegram"
  | "ntfy"
  | "webhook"
  | "script";
export type LogSeverity = "info" | "warn" | "critical";
export type SelfTestKind = "short" | "extended" | "conveyance";
export type SelfTestState = "idle" | "running" | "passed" | "failed";
export type ReportFormat = "html" | "json" | "csv" | "txt";

export type ScreenId =
  | "S01"
  | "S02"
  | "S03"
  | "S04"
  | "S05"
  | "S06"
  | "S07"
  | "S08"
  | "S09"
  | "S10"
  | "S11"
  | "S12";

export type ViewStateOverride =
  | "auto"
  | "empty"
  | "loading"
  | "error"
  | "permission"
  | "offline";

export interface RemoteNode {
  id: string;
  name: string;
  os_platform: OsPlatform;
  agent_version: string;
  endpoint_url: string | null;
  public_key_fingerprint: string | null;
  last_heartbeat_at: string | null;
  status: NodeStatus;
  is_local: boolean;
}

export interface HealthDeduction {
  attr_id: number;
  attr_name: string;
  points: number;
  reason: string;
  severity: SmartSeverity;
}

export interface DriveSummary {
  id: string;
  node_id: string;
  node_name: string;
  is_remote: boolean;
  device_path: string;
  model: string;
  serial: string;
  firmware: string;
  interface: DriveInterface;
  capacity_bytes: number;
  health_pct: number | null;
  performance_pct: number | null;
  status_text: string;
  estimated_days_left: number | null;
  power_on_hours: number | null;
  total_bytes_written: number | null;
  temp_current_c: number | null;
  temp_min_c: number | null;
  temp_max_c: number | null;
  supports_smart: boolean;
  is_system_boot: boolean;
  usb_bridge_limited: boolean;
  last_seen_at: string;
}

export interface DriveOverview {
  drive: DriveSummary;
  deductions: HealthDeduction[];
  recommendations: string[];
  active_alert_count: number;
}

export interface SmartAttribute {
  id: string;
  drive_id: string;
  attr_id: number;
  name: string;
  current_val: number | null;
  worst_val: number | null;
  threshold_val: number | null;
  raw_value: string;
  normalized_unit: string;
  severity: SmartSeverity;
  deduction_pts: number;
  description: string;
  updated_at: string;
}

export interface PartitionInfo {
  name: string;
  device_node: string;
  filesystem: string;
  mount_point: string | null;
  size_bytes: number;
  used_bytes: number | null;
}

export interface DriveHardwareInfo {
  drive_id: string;
  model: string;
  serial: string;
  firmware: string;
  interface: DriveInterface;
  transport_mode: string;
  capacity_bytes: number;
  sector_size_bytes: number;
  trim_supported: boolean;
  smart_supported: boolean;
  buffer_size_bytes: number | null;
  form_factor: string;
  bus_detail: string;
  usb_bridge_chip: string | null;
  partitions: PartitionInfo[];
}

export interface TemperatureSample {
  recorded_at: string;
  temp_c: number;
}

export interface TempSeries {
  drive_id: string;
  range: string;
  sensor_supported: boolean;
  current_c: number | null;
  min_c: number | null;
  avg_c: number | null;
  max_c: number | null;
  warn_threshold_c: number;
  critical_threshold_c: number;
  samples: TemperatureSample[];
}

export interface PerformanceSample {
  recorded_at: string;
  read_bps: number;
  write_bps: number;
  read_iops: number;
  write_iops: number;
  active_pct: number;
}

export interface PerfSnapshot {
  drive_id: string;
  current_read_bps: number;
  current_write_bps: number;
  current_read_iops: number;
  current_write_iops: number;
  active_pct: number;
  queue_depth: number;
  bottleneck_warning: string | null;
  samples: PerformanceSample[];
}

export interface SurfaceTestRun {
  id: string;
  drive_id: string;
  mode: SurfaceTestMode;
  status: SurfaceTestStatus;
  started_at: string;
  ended_at: string | null;
  total_blocks: number;
  completed_blocks: number;
  bad_blocks: number;
  weak_blocks: number;
  slow_blocks: number;
  speed_mbps: number;
  block_states: SurfaceBlockState[];
}

export interface AlertRule {
  id: string;
  drive_id: string | null;
  metric: AlertMetric;
  warn_threshold: number;
  critical_threshold: number;
  channels: AlertChannel[];
  webhook_url: string | null;
  enabled: boolean;
}

export interface AlertRuleInput {
  id?: string | null;
  drive_id?: string | null;
  metric: AlertMetric;
  warn_threshold: number;
  critical_threshold: number;
  channels: AlertChannel[];
  webhook_url?: string | null;
  enabled: boolean;
}

export interface LogEvent {
  id: string;
  drive_id: string | null;
  drive_model: string | null;
  node_id: string;
  occurred_at: string;
  severity: LogSeverity;
  code: string;
  message: string;
  acknowledged: boolean;
}

export interface SelfTestStatus {
  drive_id: string;
  test_kind: SelfTestKind;
  state: SelfTestState;
  progress_pct: number;
  estimated_seconds: number;
  started_at: string | null;
  completed_at: string | null;
  summary: string;
  nvme_mapped: boolean;
}

export interface PairingQrPayload {
  pairing_code: string;
  endpoint_url: string;
  qr_uri: string;
  expires_at: string;
  public_key_fingerprint: string;
}

export interface ExportRequest {
  drive_id: string | null;
  format: ReportFormat;
  mask_serials: boolean;
  dest_path: string;
}

export interface ExportResult {
  dest_path: string;
  format: ReportFormat;
  bytes_written: number;
  serials_masked: boolean;
  preview: string;
}
