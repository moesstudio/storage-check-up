PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;

create table if not exists remote_nodes (
  id text primary key,
  name text not null,
  os_platform text not null check (os_platform in ('macos', 'windows', 'linux', 'ios', 'android')),
  agent_version text not null,
  endpoint_url text,
  public_key_fingerprint text,
  auth_token_hash text,
  last_heartbeat_at text,
  status text not null default 'online' check (status in ('online', 'stale', 'offline')),
  is_local integer not null default 0 check (is_local in (0, 1)),
  created_at text not null default (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at text not null default (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

create index if not exists idx_remote_nodes_status on remote_nodes (status);

create table if not exists drives (
  id text primary key,
  node_id text not null references remote_nodes(id) on delete cascade,
  device_path text not null,
  model text not null,
  serial text not null default '',
  firmware text not null default '',
  interface text not null check (interface in ('SATA', 'NVMe', 'USB', 'SAS', 'Virtual', 'MobileFlash')),
  capacity_bytes integer not null check (capacity_bytes >= 0),
  health_pct integer check (health_pct between 0 and 100),
  performance_pct integer check (performance_pct between 0 and 100),
  health_breakdown_json text not null default '[]',
  hardware_info_json text not null default '{}',
  status_text text not null default '',
  estimated_days_left integer,
  power_on_hours integer,
  total_bytes_written integer,
  temp_current_c real,
  temp_min_c real,
  temp_max_c real,
  supports_smart integer not null default 0 check (supports_smart in (0, 1)),
  is_system_boot integer not null default 0 check (is_system_boot in (0, 1)),
  usb_bridge_limited integer not null default 0 check (usb_bridge_limited in (0, 1)),
  last_seen_at text not null,
  created_at text not null default (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at text not null default (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

create unique index if not exists idx_drives_node_identity on drives (node_id, serial, device_path);
create index if not exists idx_drives_node_id on drives (node_id);
create index if not exists idx_drives_health_pct on drives (health_pct);

create table if not exists smart_attributes (
  id text primary key,
  drive_id text not null references drives(id) on delete cascade,
  attr_id integer not null,
  name text not null,
  current_val integer,
  worst_val integer,
  threshold_val integer,
  raw_value text not null,
  normalized_unit text not null default '',
  severity text not null default 'ok' check (severity in ('ok', 'warn', 'critical')),
  deduction_pts integer not null default 0,
  description text not null default '',
  updated_at text not null default (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

create unique index if not exists idx_smart_drive_attr on smart_attributes (drive_id, attr_id);
create index if not exists idx_smart_severity on smart_attributes (drive_id, severity);

create table if not exists temperature_samples (
  id integer primary key autoincrement,
  drive_id text not null references drives(id) on delete cascade,
  recorded_at text not null,
  temp_c real not null
);

create index if not exists idx_temp_samples_drive_time on temperature_samples (drive_id, recorded_at);

create table if not exists performance_samples (
  id integer primary key autoincrement,
  drive_id text not null references drives(id) on delete cascade,
  recorded_at text not null,
  read_bps integer not null check (read_bps >= 0),
  write_bps integer not null check (write_bps >= 0),
  read_iops integer not null check (read_iops >= 0),
  write_iops integer not null check (write_iops >= 0),
  active_pct real not null check (active_pct >= 0 and active_pct <= 100)
);

create index if not exists idx_perf_samples_drive_time on performance_samples (drive_id, recorded_at);

create table if not exists surface_test_runs (
  id text primary key,
  drive_id text not null references drives(id) on delete cascade,
  mode text not null check (mode in ('read', 'write', 'reinit', 'refresh')),
  status text not null default 'running' check (status in ('running', 'paused', 'completed', 'aborted')),
  started_at text not null,
  ended_at text,
  total_blocks integer not null check (total_blocks > 0),
  completed_blocks integer not null default 0 check (completed_blocks >= 0),
  bad_blocks integer not null default 0 check (bad_blocks >= 0),
  weak_blocks integer not null default 0 check (weak_blocks >= 0),
  slow_blocks integer not null default 0 check (slow_blocks >= 0),
  speed_mbps real not null default 0,
  block_states_rle blob not null default x'',
  created_at text not null default (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at text not null default (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

create index if not exists idx_surface_runs_drive_started on surface_test_runs (drive_id, started_at);

create table if not exists alert_rules (
  id text primary key,
  drive_id text references drives(id) on delete cascade,
  metric text not null check (metric in ('temp', 'health', 'smart_attr', 'bad_sector')),
  warn_threshold real not null,
  critical_threshold real not null,
  channels_json text not null default '["os_notify"]',
  webhook_url text,
  enabled integer not null default 1 check (enabled in (0, 1)),
  created_at text not null default (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at text not null default (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

create index if not exists idx_alert_rules_drive_metric on alert_rules (drive_id, metric);

create table if not exists log_events (
  id text primary key,
  drive_id text references drives(id) on delete cascade,
  node_id text not null references remote_nodes(id) on delete cascade,
  occurred_at text not null,
  severity text not null check (severity in ('info', 'warn', 'critical')),
  code text not null,
  message text not null,
  acknowledged integer not null default 0 check (acknowledged in (0, 1))
);

create index if not exists idx_log_events_node_time on log_events (node_id, occurred_at);
create index if not exists idx_log_events_drive_time on log_events (drive_id, occurred_at);
