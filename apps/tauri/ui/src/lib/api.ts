import type {
  AlertRule,
  AlertRuleInput,
  DriveHardwareInfo,
  DriveOverview,
  DriveSummary,
  ExportRequest,
  ExportResult,
  LogEvent,
  LogSeverity,
  PairingQrPayload,
  PerfSnapshot,
  RemoteNode,
  SelfTestKind,
  SelfTestStatus,
  SmartAttribute,
  SurfaceBlockState,
  SurfaceTestAction,
  SurfaceTestMode,
  SurfaceTestRun,
  TempSeries,
} from "../types/storage";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

const isTauri = () => typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);

let webAgentProbe: Promise<boolean> | null = null;

async function isWebAgent(): Promise<boolean> {
  if (isTauri() || typeof window === "undefined") return false;
  if (!webAgentProbe) {
    webAgentProbe = (async () => {
      try {
        const res = await fetch("/api/v1/health", { cache: "no-store" });
        if (!res.ok) return false;
        const data = (await res.json()) as { service?: string };
        return data?.service === "storage-check-up-agent";
      } catch {
        return false;
      }
    })();
  }
  return webAgentProbe;
}

async function webFetch<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(path, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      ...(init?.headers ?? {}),
    },
  });
  if (!res.ok) {
    const text = await res.text().catch(() => "");
    throw new Error(text || `Agent HTTP ${res.status}`);
  }
  return (await res.json()) as T;
}

// --- Formatting helpers ---
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB", "PB"];
  const idx = Math.min(Math.floor(Math.log(bytes) / Math.log(1000)), units.length - 1);
  const val = bytes / Math.pow(1000, idx);
  return `${val >= 100 ? val.toFixed(0) : val.toFixed(1)} ${units[idx]}`;
}

export function formatThroughput(bps: number): string {
  if (!Number.isFinite(bps) || bps <= 0) return "0.0 MB/s";
  const mb = bps / 1_000_000;
  return mb >= 1000 ? `${(mb / 1000).toFixed(2)} GB/s` : `${mb.toFixed(1)} MB/s`;
}

export function maskSerial(serial: string): string {
  const clean = serial.trim();
  if (!clean) return "Unavailable";
  if (clean.length <= 4) return "****";
  return `****${clean.slice(-4)}`;
}

export function formatRelativeTime(iso: string | null): string {
  if (!iso) return "Never";
  const diffMs = Date.now() - new Date(iso).getTime();
  if (!Number.isFinite(diffMs) || diffMs < 0) return "Just now";
  const mins = Math.floor(diffMs / 60000);
  if (mins < 1) return "Just now";
  if (mins < 60) return `${mins}m ago`;
  const hrs = Math.floor(mins / 60);
  if (hrs < 24) return `${hrs}h ago`;
  return `${Math.floor(hrs / 24)}d ago`;
}

// --- Browser preview / fallback seed state (mirrors scu-core & scu-store contracts) ---
const now = Date.now();
const hoursAgo = (h: number) => new Date(now - h * 3600_000).toISOString();
const minsAgo = (m: number) => new Date(now - m * 60_000).toISOString();

const SEED_NODES: RemoteNode[] = [
  {
    id: "node-local",
    name: "MacBook-Pro-Workstation",
    os_platform: "macos",
    agent_version: "0.1.0",
    endpoint_url: null,
    public_key_fingerprint: "ed25519:7f3a:91c2:44b8:0e12",
    last_heartbeat_at: new Date(now).toISOString(),
    status: "online",
    is_local: true,
  },
  {
    id: "node-homelab-nas",
    name: "homelab-nas-01",
    os_platform: "linux",
    agent_version: "0.1.0",
    endpoint_url: "https://192.168.1.42:9443",
    public_key_fingerprint: "ed25519:9a20:55d1:88c4:3b01",
    last_heartbeat_at: minsAgo(1),
    status: "online",
    is_local: false,
  },
  {
    id: "node-studio-win",
    name: "studio-workstation",
    os_platform: "windows",
    agent_version: "0.1.0",
    endpoint_url: "https://192.168.1.88:9443",
    public_key_fingerprint: "ed25519:1c4e:22a9:71f0:5d66",
    last_heartbeat_at: hoursAgo(4),
    status: "offline",
    is_local: false,
  },
];

const SEED_DRIVES: DriveSummary[] = [
  {
    id: "node-local:disk0:04c0a061223ba02e",
    node_id: "node-local",
    node_name: "MacBook-Pro-Workstation",
    is_remote: false,
    device_path: "/dev/disk0",
    model: "APPLE SSD AP0512Z",
    serial: "04C0A061223BA02E",
    firmware: "241.40.4",
    interface: "NVMe",
    capacity_bytes: 500_277_792_768,
    health_pct: 98,
    performance_pct: 100,
    status_text: "All clear. No bad sectors or thermal warnings recorded.",
    estimated_days_left: 1000,
    power_on_hours: 1420,
    total_bytes_written: 18_420_000_000_000,
    temp_current_c: 38.0,
    temp_min_c: 31.0,
    temp_max_c: 46.0,
    supports_smart: true,
    is_system_boot: true,
    usb_bridge_limited: false,
    last_seen_at: new Date(now).toISOString(),
  },
  {
    id: "node-local:disk4:s64hns0t804219a",
    node_id: "node-local",
    node_name: "MacBook-Pro-Workstation",
    is_remote: false,
    device_path: "/dev/disk4",
    model: "Samsung SSD 870 EVO 2TB",
    serial: "S64HNS0T804219A",
    firmware: "SVT02B6Q",
    interface: "SATA",
    capacity_bytes: 2_000_398_934_016,
    health_pct: 86,
    performance_pct: 93,
    status_text: "Health dropped to 86% (-14 pts from 4 pending sectors). Consider backing up soon.",
    estimated_days_left: 540,
    power_on_hours: 8920,
    total_bytes_written: 42_900_000_000_000,
    temp_current_c: 48.0,
    temp_min_c: 34.0,
    temp_max_c: 53.0,
    supports_smart: true,
    is_system_boot: false,
    usb_bridge_limited: false,
    last_seen_at: new Date(now).toISOString(),
  },
  {
    id: "node-local:disk5:usb9910428812f",
    node_id: "node-local",
    node_name: "MacBook-Pro-Workstation",
    is_remote: false,
    device_path: "/dev/disk5",
    model: "Portable USB 3.2 Gen2 NVMe Backup Enclosure Archive Drive Edition 4TB",
    serial: "USB9910428812F",
    firmware: "1.04",
    interface: "USB",
    capacity_bytes: 4_000_787_030_016,
    health_pct: null,
    performance_pct: 100,
    status_text: "Your USB enclosure hides S.M.A.R.T. counters from the OS. Basic capacity and mount health remain visible.",
    estimated_days_left: null,
    power_on_hours: null,
    total_bytes_written: null,
    temp_current_c: null,
    temp_min_c: null,
    temp_max_c: null,
    supports_smart: false,
    is_system_boot: false,
    usb_bridge_limited: true,
    last_seen_at: new Date(now).toISOString(),
  },
  {
    id: "node-homelab-nas:sda:wd-wcc7k4rt9102",
    node_id: "node-homelab-nas",
    node_name: "homelab-nas-01",
    is_remote: true,
    device_path: "/dev/sda",
    model: "WDC WD80EFZX-68UW8N0",
    serial: "WD-WCC7K4RT9102",
    firmware: "83.H0A83",
    interface: "SATA",
    capacity_bytes: 8_001_563_222_016,
    health_pct: 40,
    performance_pct: 70,
    status_text: "Urgent: Media errors are rising rapidly. Back up this drive before running any write tests.",
    estimated_days_left: 30,
    power_on_hours: 31420,
    total_bytes_written: null,
    temp_current_c: 57.0,
    temp_min_c: 33.0,
    temp_max_c: 59.0,
    supports_smart: true,
    is_system_boot: false,
    usb_bridge_limited: false,
    last_seen_at: minsAgo(1),
  },
];

const SEED_ATTRS: Record<string, SmartAttribute[]> = {
  "node-local:disk0:04c0a061223ba02e": [
    {
      id: "d1:205",
      drive_id: "node-local:disk0:04c0a061223ba02e",
      attr_id: 205,
      name: "Percentage Used",
      current_val: 98,
      worst_val: 98,
      threshold_val: 10,
      raw_value: "2",
      normalized_unit: "%",
      severity: "ok",
      deduction_pts: 2,
      description: "SSD endurance life is 2% consumed across rated program/erase cycles.",
      updated_at: new Date(now).toISOString(),
    },
    {
      id: "d1:194",
      drive_id: "node-local:disk0:04c0a061223ba02e",
      attr_id: 194,
      name: "Drive Temperature",
      current_val: 38,
      worst_val: 52,
      threshold_val: 0,
      raw_value: "38",
      normalized_unit: "°C",
      severity: "ok",
      deduction_pts: 0,
      description: "Controller and NAND thermal sensor reading.",
      updated_at: new Date(now).toISOString(),
    },
    {
      id: "d1:9",
      drive_id: "node-local:disk0:04c0a061223ba02e",
      attr_id: 9,
      name: "Power-On Hours",
      current_val: 100,
      worst_val: 100,
      threshold_val: 0,
      raw_value: "1420",
      normalized_unit: "hrs",
      severity: "ok",
      deduction_pts: 0,
      description: "Cumulative active operating hours.",
      updated_at: new Date(now).toISOString(),
    },
    {
      id: "d1:177",
      drive_id: "node-local:disk0:04c0a061223ba02e",
      attr_id: 177,
      name: "Available Spare",
      current_val: 100,
      worst_val: 100,
      threshold_val: 10,
      raw_value: "100",
      normalized_unit: "%",
      severity: "ok",
      deduction_pts: 0,
      description: "Reserve flash blocks ready to replace worn blocks.",
      updated_at: new Date(now).toISOString(),
    },
    {
      id: "d1:214",
      drive_id: "node-local:disk0:04c0a061223ba02e",
      attr_id: 214,
      name: "Media & Data Integrity Errors",
      current_val: 100,
      worst_val: 100,
      threshold_val: 0,
      raw_value: "0",
      normalized_unit: "errors",
      severity: "ok",
      deduction_pts: 0,
      description: "Uncorrectable NAND or controller integrity faults.",
      updated_at: new Date(now).toISOString(),
    },
  ],
  "node-local:disk4:s64hns0t804219a": [
    {
      id: "d2:197",
      drive_id: "node-local:disk4:s64hns0t804219a",
      attr_id: 197,
      name: "Current Pending Sector Count",
      current_val: 96,
      worst_val: 96,
      threshold_val: 0,
      raw_value: "4",
      normalized_unit: "sectors",
      severity: "warn",
      deduction_pts: 14,
      description: "4 sectors could not be read cleanly and await remapping on next write.",
      updated_at: new Date(now).toISOString(),
    },
    {
      id: "d2:194",
      drive_id: "node-local:disk4:s64hns0t804219a",
      attr_id: 194,
      name: "Drive Temperature",
      current_val: 52,
      worst_val: 47,
      threshold_val: 0,
      raw_value: "48",
      normalized_unit: "°C",
      severity: "warn",
      deduction_pts: 0,
      description: "Elevated enclosure temperature (warning threshold: 50 °C).",
      updated_at: new Date(now).toISOString(),
    },
    {
      id: "d2:5",
      drive_id: "node-local:disk4:s64hns0t804219a",
      attr_id: 5,
      name: "Reallocated Sectors Count",
      current_val: 100,
      worst_val: 100,
      threshold_val: 10,
      raw_value: "0",
      normalized_unit: "sectors",
      severity: "ok",
      deduction_pts: 0,
      description: "Retired bad sectors replaced by spare area.",
      updated_at: new Date(now).toISOString(),
    },
    {
      id: "d2:199",
      drive_id: "node-local:disk4:s64hns0t804219a",
      attr_id: 199,
      name: "UDMA CRC Error Count",
      current_val: 100,
      worst_val: 100,
      threshold_val: 0,
      raw_value: "0",
      normalized_unit: "errors",
      severity: "ok",
      deduction_pts: 0,
      description: "Cable or dock interface transfer checksum errors.",
      updated_at: new Date(now).toISOString(),
    },
    {
      id: "d2:9",
      drive_id: "node-local:disk4:s64hns0t804219a",
      attr_id: 9,
      name: "Power-On Hours",
      current_val: 92,
      worst_val: 92,
      threshold_val: 0,
      raw_value: "8920",
      normalized_unit: "hrs",
      severity: "ok",
      deduction_pts: 0,
      description: "Cumulative active operating hours.",
      updated_at: new Date(now).toISOString(),
    },
  ],
  "node-local:disk5:usb9910428812f": [],
  "node-homelab-nas:sda:wd-wcc7k4rt9102": [
    {
      id: "d4:5",
      drive_id: "node-homelab-nas:sda:wd-wcc7k4rt9102",
      attr_id: 5,
      name: "Reallocated Sectors Count",
      current_val: 62,
      worst_val: 62,
      threshold_val: 36,
      raw_value: "12",
      normalized_unit: "sectors",
      severity: "critical",
      deduction_pts: 36,
      description: "12 bad sectors moved to spare tracks; rising reallocation count indicates media wear.",
      updated_at: minsAgo(1),
    },
    {
      id: "d4:198",
      drive_id: "node-homelab-nas:sda:wd-wcc7k4rt9102",
      attr_id: 198,
      name: "Offline Uncorrectable Sector Count",
      current_val: 78,
      worst_val: 78,
      threshold_val: 0,
      raw_value: "4",
      normalized_unit: "sectors",
      severity: "critical",
      deduction_pts: 24,
      description: "4 sectors failed error correction during offline scan.",
      updated_at: minsAgo(1),
    },
    {
      id: "d4:194",
      drive_id: "node-homelab-nas:sda:wd-wcc7k4rt9102",
      attr_id: 194,
      name: "Drive Temperature",
      current_val: 41,
      worst_val: 35,
      threshold_val: 0,
      raw_value: "57",
      normalized_unit: "°C",
      severity: "critical",
      deduction_pts: 0,
      description: "57 °C exceeds recommended 55 °C limit for 3.5-inch NAS HDDs.",
      updated_at: minsAgo(1),
    },
  ],
};

const SEED_HW: Record<string, DriveHardwareInfo> = {
  "node-local:disk0:04c0a061223ba02e": {
    drive_id: "node-local:disk0:04c0a061223ba02e",
    model: "APPLE SSD AP0512Z",
    serial: "04C0A061223BA02E",
    firmware: "241.40.4",
    interface: "NVMe",
    transport_mode: "Apple Fabric PCIe Gen4 x4",
    capacity_bytes: 500_277_792_768,
    sector_size_bytes: 4096,
    trim_supported: true,
    smart_supported: true,
    buffer_size_bytes: null,
    form_factor: "Integrated NAND Module",
    bus_detail: "Apple ANS3 Controller (NVMe 1.4)",
    usb_bridge_chip: null,
    partitions: [
      {
        name: "iSCPreboot",
        device_node: "/dev/disk0s1",
        filesystem: "APFS",
        mount_point: null,
        size_bytes: 576_716_800,
        used_bytes: 412_000_000,
      },
      {
        name: "Macintosh HD",
        device_node: "/dev/disk0s2",
        filesystem: "APFS",
        mount_point: "/",
        size_bytes: 494_332_366_848,
        used_bytes: 268_400_000_000,
      },
      {
        name: "Recovery",
        device_node: "/dev/disk0s3",
        filesystem: "APFS",
        mount_point: null,
        size_bytes: 5_368_664_064,
        used_bytes: 2_100_000_000,
      },
    ],
  },
  "node-local:disk4:s64hns0t804219a": {
    drive_id: "node-local:disk4:s64hns0t804219a",
    model: "Samsung SSD 870 EVO 2TB",
    serial: "S64HNS0T804219A",
    firmware: "SVT02B6Q",
    interface: "SATA",
    transport_mode: "SATA 6.0 Gb/s (UASP SAT Bridge)",
    capacity_bytes: 2_000_398_934_016,
    sector_size_bytes: 512,
    trim_supported: true,
    smart_supported: true,
    buffer_size_bytes: 2_147_483_648,
    form_factor: "2.5-inch 7mm",
    bus_detail: "Thunderbolt Dock SAT Pass-Through",
    usb_bridge_chip: "ASMedia ASM2362 (SAT)",
    partitions: [
      {
        name: "ProjectScratch",
        device_node: "/dev/disk4s2",
        filesystem: "APFS",
        mount_point: "/Volumes/ProjectScratch",
        size_bytes: 1_999_800_000_000,
        used_bytes: 1_120_000_000_000,
      },
    ],
  },
  "node-local:disk5:usb9910428812f": {
    drive_id: "node-local:disk5:usb9910428812f",
    model: "Portable USB 3.2 Gen2 NVMe Backup Enclosure Archive Drive Edition 4TB",
    serial: "USB9910428812F",
    firmware: "1.04",
    interface: "USB",
    transport_mode: "USB 3.2 Gen 2 (10 Gbps)",
    capacity_bytes: 4_000_787_030_016,
    sector_size_bytes: 4096,
    trim_supported: false,
    smart_supported: false,
    buffer_size_bytes: null,
    form_factor: "External USB Enclosure",
    bus_detail: "USB Mass Storage (BOT)",
    usb_bridge_chip: "Generic Bridge (S.M.A.R.T. pass-through blocked)",
    partitions: [
      {
        name: "TimeMachineVault",
        device_node: "/dev/disk5s2",
        filesystem: "APFS",
        mount_point: "/Volumes/TimeMachineVault",
        size_bytes: 4_000_200_000_000,
        used_bytes: 2_450_000_000_000,
      },
    ],
  },
  "node-homelab-nas:sda:wd-wcc7k4rt9102": {
    drive_id: "node-homelab-nas:sda:wd-wcc7k4rt9102",
    model: "WDC WD80EFZX-68UW8N0",
    serial: "WD-WCC7K4RT9102",
    firmware: "83.H0A83",
    interface: "SATA",
    transport_mode: "SATA 6.0 Gb/s (5400 RPM NAS)",
    capacity_bytes: 8_001_563_222_016,
    sector_size_bytes: 4096,
    trim_supported: false,
    smart_supported: true,
    buffer_size_bytes: 134_217_728,
    form_factor: "3.5-inch LFF",
    bus_detail: "LSI SAS3008 HBA (IT Mode)",
    usb_bridge_chip: null,
    partitions: [
      {
        name: "zfs_pool_archive",
        device_node: "/dev/sda1",
        filesystem: "ZFS",
        mount_point: "/mnt/tank",
        size_bytes: 8_001_000_000_000,
        used_bytes: 5_720_000_000_000,
      },
    ],
  },
};

let memRules: AlertRule[] = [
  {
    id: "rule-global-temp",
    drive_id: null,
    metric: "temp",
    warn_threshold: 50,
    critical_threshold: 60,
    channels: ["os_notify", "sound"],
    webhook_url: null,
    enabled: true,
  },
  {
    id: "rule-global-health",
    drive_id: null,
    metric: "health",
    warn_threshold: 85,
    critical_threshold: 60,
    channels: ["os_notify", "discord"],
    webhook_url: "https://discord.com/api/webhooks/example",
    enabled: true,
  },
];

let memLogs: LogEvent[] = [
  {
    id: "log-1",
    drive_id: "node-homelab-nas:sda:wd-wcc7k4rt9102",
    drive_model: "WDC WD80EFZX-68UW8N0",
    node_id: "node-homelab-nas",
    occurred_at: minsAgo(18),
    severity: "critical",
    code: "TEMP_HIGH",
    message: "Temperature reached 57.0 °C on WDC WD80EFZX-68UW8N0 (warning limit 50 °C).",
    acknowledged: false,
  },
  {
    id: "log-2",
    drive_id: "node-local:disk4:s64hns0t804219a",
    drive_model: "Samsung SSD 870 EVO 2TB",
    node_id: "node-local",
    occurred_at: hoursAgo(3),
    severity: "warn",
    code: "SMART_PENDING_SECTOR",
    message: "4 pending sectors detected (-14 pts Health). Back up important files soon.",
    acknowledged: false,
  },
  {
    id: "log-3",
    drive_id: "node-local:disk0:04c0a061223ba02e",
    drive_model: "APPLE SSD AP0512Z",
    node_id: "node-local",
    occurred_at: hoursAgo(12),
    severity: "info",
    code: "MONITOR_STARTED",
    message: "Event-driven disk monitor initialized cleanly for APPLE SSD AP0512Z.",
    acknowledged: true,
  },
];

const memSurfaceRuns = new Map<string, SurfaceTestRun>();
const memSelfTests = new Map<string, SelfTestStatus>();
let memNodes = [...SEED_NODES];

export async function listNodes(): Promise<RemoteNode[]> {
  if (isTauri()) return tauriInvoke("list_remote_nodes");
  if (await isWebAgent()) return webFetch<RemoteNode[]>("/api/web/nodes");
  return [...memNodes];
}

export async function listDrives(nodeId?: string | null): Promise<DriveSummary[]> {
  if (isTauri()) return tauriInvoke("list_drives", { nodeId: nodeId ?? null });
  if (await isWebAgent()) {
    const q = nodeId ? `?node_id=${encodeURIComponent(nodeId)}` : "";
    return webFetch<DriveSummary[]>(`/api/web/drives${q}`);
  }
  return nodeId ? SEED_DRIVES.filter((d) => d.node_id === nodeId) : [...SEED_DRIVES];
}

export async function getDriveOverview(driveId: string): Promise<DriveOverview> {
  if (isTauri()) return tauriInvoke("get_drive_overview", { driveId });
  if (await isWebAgent()) {
    return webFetch<DriveOverview>(`/api/web/drives/${encodeURIComponent(driveId)}/overview`);
  }
  const drive = SEED_DRIVES.find((d) => d.id === driveId) ?? SEED_DRIVES[0];
  const attrs = SEED_ATTRS[drive.id] ?? [];
  const deductions = attrs
    .filter((a) => a.deduction_pts > 0)
    .map((a) => ({
      attr_id: a.attr_id,
      attr_name: a.name,
      points: a.deduction_pts,
      reason: `${a.raw_value} ${a.normalized_unit} (${a.description})`,
      severity: a.severity,
    }));
  const active_alert_count = memLogs.filter(
    (l) => l.drive_id === drive.id && !l.acknowledged && l.severity !== "info"
  ).length;
  const recommendations = drive.usb_bridge_limited
    ? [
        "Connect directly via SATA/NVMe or use a UASP/SAT-compatible enclosure to read S.M.A.R.T. health counters.",
      ]
    : deductions.length === 0
      ? ["Keep regular backups active and schedule a monthly Safe Read Check."]
      : ["Back up critical files soon and run a non-destructive Read Check."];
  return { drive, deductions, recommendations, active_alert_count };
}

export async function getSmartAttributes(driveId: string): Promise<SmartAttribute[]> {
  if (isTauri()) return tauriInvoke("get_smart_attributes", { driveId });
  if (await isWebAgent()) {
    return webFetch<SmartAttribute[]>(`/api/web/drives/${encodeURIComponent(driveId)}/smart`);
  }
  return [...(SEED_ATTRS[driveId] ?? [])];
}

export async function getDriveInfo(driveId: string): Promise<DriveHardwareInfo> {
  if (isTauri()) return tauriInvoke("get_drive_info", { driveId });
  if (await isWebAgent()) {
    return webFetch<DriveHardwareInfo>(`/api/web/drives/${encodeURIComponent(driveId)}/info`);
  }
  return SEED_HW[driveId] ?? SEED_HW[SEED_DRIVES[0].id];
}

export async function getTemperatureHistory(driveId: string, range: string): Promise<TempSeries> {
  if (isTauri()) return tauriInvoke("get_temperature_history", { driveId, range });
  if (await isWebAgent()) {
    return webFetch<TempSeries>(
      `/api/web/drives/${encodeURIComponent(driveId)}/temperature?range=${encodeURIComponent(range)}`
    );
  }
  const drive = SEED_DRIVES.find((d) => d.id === driveId);
  if (!drive || drive.temp_current_c === null) {
    return {
      drive_id: driveId,
      range,
      sensor_supported: false,
      current_c: null,
      min_c: null,
      avg_c: null,
      max_c: null,
      warn_threshold_c: 50,
      critical_threshold_c: 60,
      samples: [],
    };
  }
  const base = drive.temp_current_c;
  const count = range === "1h" ? 12 : range === "7d" ? 28 : range === "30d" ? 30 : 24;
  const samples = Array.from({ length: count }, (_, idx) => {
    const i = count - 1 - idx;
    const wave = Math.sin(idx * 0.65) * 3.2 + (idx === count - 4 ? 3.8 : 0);
    const temp_c = Math.round((base + wave - 1.2) * 10) / 10;
    return { recorded_at: hoursAgo(i), temp_c };
  });
  samples[samples.length - 1].temp_c = base;
  const temps = samples.map((s) => s.temp_c);
  const min_c = Math.min(...temps);
  const max_c = Math.max(...temps);
  const avg_c = Math.round((temps.reduce((a, b) => a + b, 0) / temps.length) * 10) / 10;
  return {
    drive_id: driveId,
    range,
    sensor_supported: true,
    current_c: base,
    min_c,
    avg_c,
    max_c,
    warn_threshold_c: 50,
    critical_threshold_c: 60,
    samples,
  };
}

export async function getPerformanceStream(driveId: string): Promise<PerfSnapshot> {
  if (isTauri()) return tauriInvoke("get_performance_stream", { driveId });
  if (await isWebAgent()) {
    return webFetch<PerfSnapshot>(`/api/web/drives/${encodeURIComponent(driveId)}/performance`);
  }
  const drive = SEED_DRIVES.find((d) => d.id === driveId) ?? SEED_DRIVES[0];
  const baseRead = drive.interface === "NVMe" ? 1850 : drive.interface === "SATA" ? 460 : 280;
  const baseWrite = drive.interface === "NVMe" ? 1220 : drive.interface === "SATA" ? 390 : 190;
  const samples = Array.from({ length: 20 }, (_, i) => {
    const jitter = ((i * 7 + Math.floor(Date.now() / 1000)) % 9) * 14;
    const active = drive.health_pct !== null && drive.health_pct < 50 ? 88 : 22 + (i % 5) * 8;
    return {
      recorded_at: new Date(Date.now() - (19 - i) * 2000).toISOString(),
      read_bps: (baseRead + jitter) * 1_000_000,
      write_bps: (baseWrite + Math.floor(jitter / 2)) * 1_000_000,
      read_iops: (baseRead * 85) + jitter * 12,
      write_iops: (baseWrite * 70) + jitter * 9,
      active_pct: active,
    };
  });
  const latest = samples[samples.length - 1];
  return {
    drive_id: driveId,
    current_read_bps: latest.read_bps,
    current_write_bps: latest.write_bps,
    current_read_iops: latest.read_iops,
    current_write_iops: latest.write_iops,
    active_pct: latest.active_pct,
    queue_depth: latest.active_pct > 75 ? 16 : 2,
    bottleneck_warning:
      latest.active_pct >= 85
        ? "Queue depth saturated above 85% active time; consider closing background disk tasks."
        : null,
    samples,
  };
}

export async function startSurfaceTest(
  driveId: string,
  mode: SurfaceTestMode,
  confirmSerialLast4?: string | null
): Promise<SurfaceTestRun> {
  if (isTauri()) {
    return tauriInvoke("start_surface_test", {
      driveId,
      mode,
      confirmSerialLast4: confirmSerialLast4 ?? null,
    });
  }
  if (await isWebAgent()) {
    throw new Error(
      mode === "read"
        ? "Surface Read Scans run in the desktop app or via the S.M.A.R.T. Self-Test tab on headless NAS."
        : "Destructive surface write tests are disabled in Web/NAS browser mode for safety."
    );
  }
  const drive = SEED_DRIVES.find((d) => d.id === driveId);
  if (!drive) throw new Error("Drive not found.");
  if (mode !== "read") {
    if (drive.is_remote) throw new Error("Destructive surface modes are disabled over remote links.");
    if (drive.is_system_boot) {
      throw new Error(`Cannot run destructive ${mode} test on mounted boot drive ${drive.model}.`);
    }
    const expected = drive.serial.slice(-4).toUpperCase();
    if ((confirmSerialLast4 ?? "").trim().toUpperCase() !== expected) {
      throw new Error(`Type the last 4 characters of the serial (${expected}) to confirm.`);
    }
  }
  const total = 10000;
  const block_states: SurfaceBlockState[] = Array.from({ length: total }, () => "untested");
  const run: SurfaceTestRun = {
    id: `run-${Date.now()}`,
    drive_id: driveId,
    mode,
    status: "running",
    started_at: new Date().toISOString(),
    ended_at: null,
    total_blocks: total,
    completed_blocks: 0,
    bad_blocks: 0,
    weak_blocks: 0,
    slow_blocks: 0,
    speed_mbps: drive.interface === "NVMe" ? 2140 : 485,
    block_states,
  };
  memSurfaceRuns.set(run.id, run);
  return run;
}

export async function controlSurfaceTest(
  runId: string,
  action: SurfaceTestAction
): Promise<SurfaceTestRun> {
  if (isTauri()) return tauriInvoke("control_surface_test", { runId, action });
  const run = memSurfaceRuns.get(runId);
  if (!run) throw new Error("Surface test run not found.");
  if (action === "pause") run.status = "paused";
  if (action === "resume") run.status = "running";
  if (action === "abort") {
    run.status = "aborted";
    run.ended_at = new Date().toISOString();
  }
  return { ...run, block_states: [...run.block_states] };
}

export async function runSmartSelfTest(
  driveId: string,
  testKind: SelfTestKind
): Promise<SelfTestStatus> {
  if (isTauri()) return tauriInvoke("run_smart_selftest", { driveId, testKind });
  if (await isWebAgent()) {
    return webFetch<SelfTestStatus>(`/api/web/drives/${encodeURIComponent(driveId)}/selftest`, {
      method: "POST",
      body: JSON.stringify({ test_kind: testKind }),
    });
  }
  const drive = SEED_DRIVES.find((d) => d.id === driveId) ?? SEED_DRIVES[0];
  const nvme = drive.interface === "NVMe";
  const status: SelfTestStatus = {
    drive_id: driveId,
    test_kind: testKind,
    state: "running",
    progress_pct: 12,
    estimated_seconds: testKind === "short" ? 90 : testKind === "conveyance" ? 240 : 1800,
    started_at: new Date().toISOString(),
    completed_at: null,
    summary: nvme
      ? "Running NVMe Device Self-test safely in background."
      : "Running ATA S.M.A.R.T. diagnostic routine.",
    nvme_mapped: nvme,
  };
  memSelfTests.set(driveId, status);
  return status;
}

export async function listAlertRules(): Promise<AlertRule[]> {
  if (isTauri()) return tauriInvoke("list_alert_rules");
  if (await isWebAgent()) return webFetch<AlertRule[]>("/api/web/alerts");
  return [...memRules];
}

export async function saveAlertRule(input: AlertRuleInput): Promise<AlertRule> {
  if (isTauri()) return tauriInvoke("save_alert_rule", { input });
  if (await isWebAgent()) {
    return webFetch<AlertRule>("/api/web/alerts", {
      method: "POST",
      body: JSON.stringify(input),
    });
  }
  if (input.metric === "temp" && input.warn_threshold >= input.critical_threshold) {
    throw new Error("Warning threshold must be strictly lower than critical threshold.");
  }
  if (input.metric === "health" && input.warn_threshold <= input.critical_threshold) {
    throw new Error("Health warning threshold must be higher than critical threshold.");
  }
  const saved: AlertRule = {
    id: input.id ?? `rule-${Date.now()}`,
    drive_id: input.drive_id ?? null,
    metric: input.metric,
    warn_threshold: input.warn_threshold,
    critical_threshold: input.critical_threshold,
    channels: input.channels,
    webhook_url: input.webhook_url ?? null,
    enabled: input.enabled,
  };
  const idx = memRules.findIndex((r) => r.id === saved.id);
  if (idx >= 0) memRules[idx] = saved;
  else memRules.push(saved);
  return saved;
}

export async function listLogEvents(
  nodeId?: string | null,
  driveId?: string | null,
  severity?: LogSeverity | null
): Promise<LogEvent[]> {
  if (isTauri()) {
    return tauriInvoke("list_log_events", {
      nodeId: nodeId ?? null,
      driveId: driveId ?? null,
      severity: severity ?? null,
    });
  }
  if (await isWebAgent()) {
    const params = new URLSearchParams();
    if (nodeId) params.set("node_id", nodeId);
    if (driveId) params.set("drive_id", driveId);
    if (severity) params.set("severity", severity);
    const qs = params.toString();
    return webFetch<LogEvent[]>(`/api/web/logs${qs ? `?${qs}` : ""}`);
  }
  return memLogs.filter((l) => {
    if (nodeId && l.node_id !== nodeId) return false;
    if (driveId && l.drive_id !== driveId) return false;
    if (severity && l.severity !== severity) return false;
    return true;
  });
}

export async function ackLogs(ids: string[]): Promise<number> {
  if (isTauri()) return tauriInvoke("ack_logs", { ids });
  if (await isWebAgent()) {
    const res = await webFetch<{ updated: number }>("/api/web/logs/ack", {
      method: "POST",
      body: JSON.stringify({ ids }),
    });
    return res.updated;
  }
  let count = 0;
  memLogs = memLogs.map((l) => {
    if (ids.includes(l.id) && !l.acknowledged) {
      count += 1;
      return { ...l, acknowledged: true };
    }
    return l;
  });
  return count;
}

export async function generatePairingQr(): Promise<PairingQrPayload> {
  if (isTauri()) return tauriInvoke("generate_pairing_qr");
  if (await isWebAgent()) {
    return webFetch<PairingQrPayload>("/api/web/pairing/qr", { method: "POST" });
  }
  const code = "SCU-7K92M4P1";
  return {
    pairing_code: code,
    endpoint_url: "https://192.168.1.18:9443",
    qr_uri: `scu://pair?code=${code}&endpoint=https://192.168.1.18:9443&fp=ed25519:7f3a:91c2`,
    expires_at: new Date(Date.now() + 600_000).toISOString(),
    public_key_fingerprint: "ed25519:7f3a:91c2:44b8:0e12",
  };
}

export async function pairRemoteNode(qrPayload: string): Promise<RemoteNode> {
  if (isTauri()) return tauriInvoke("pair_remote_node", { qrPayload });
  const clean = qrPayload.trim();
  if (!clean || clean.length < 4) {
    throw new Error("Enter a valid pairing code or scu:// URI.");
  }
  const added: RemoteNode = {
    id: `node-paired-${Date.now()}`,
    name: "Backup-Mini-Server",
    os_platform: "linux",
    agent_version: "0.1.0",
    endpoint_url: "https://192.168.1.55:9443",
    public_key_fingerprint: "ed25519:4e8b:10aa:992c:8d10",
    last_heartbeat_at: new Date().toISOString(),
    status: "online",
    is_local: false,
  };
  memNodes = [...memNodes, added];
  return added;
}

export async function exportReport(req: ExportRequest): Promise<ExportResult> {
  if (isTauri()) return tauriInvoke("export_report", { req });
  if (await isWebAgent()) {
    return webFetch<ExportResult>("/api/web/export", {
      method: "POST",
      body: JSON.stringify(req),
    });
  }
  const targetDrives = req.drive_id
    ? SEED_DRIVES.filter((d) => d.id === req.drive_id)
    : SEED_DRIVES;
  const sanitizeSerial = (s: string) => (req.mask_serials ? maskSerial(s) : s);

  let preview = "";
  if (req.format === "json") {
    preview = JSON.stringify(
      {
        generator: "Storage Check Up",
        generated_at: new Date().toISOString(),
        serials_masked: req.mask_serials,
        drives: targetDrives.map((d) => ({ ...d, serial: sanitizeSerial(d.serial) })),
      },
      null,
      2
    );
  } else if (req.format === "csv") {
    const header = "drive_id,node,model,serial,interface,health_pct,temp_c,status";
    const rows = targetDrives.map(
      (d) =>
        `"${d.id}","${d.node_name}","${d.model}","${sanitizeSerial(d.serial)}",${d.interface},${d.health_pct ?? ""},${d.temp_current_c ?? ""},"${d.status_text}"`
    );
    preview = [header, ...rows].join("\n");
  } else if (req.format === "txt") {
    preview = targetDrives
      .map(
        (d) =>
          `Drive: ${d.model} (${d.device_path})\nSerial: ${sanitizeSerial(d.serial)}\nHealth: ${d.health_pct ?? "Unknown"}%\nTemp: ${d.temp_current_c ?? "N/A"} °C\nDiagnosis: ${d.status_text}\n`
      )
      .join("\n---\n\n");
  } else {
    const rows = targetDrives
      .map(
        (d) =>
          `<tr><td>${d.model}</td><td><code>${sanitizeSerial(d.serial)}</code></td><td>${d.health_pct ?? "Unknown"}%</td><td>${d.temp_current_c ?? "—"} °C</td><td>${d.status_text}</td></tr>`
      )
      .join("\n");
    preview = `<!doctype html><html><head><meta charset="utf-8"><title>Storage Check Up Report</title></head><body><h1>Storage Check Up Diagnostic Report</h1><table>${rows}</table></body></html>`;
  }

  return {
    dest_path: req.dest_path,
    format: req.format,
    bytes_written: preview.length,
    serials_masked: req.mask_serials,
    preview,
  };
}
