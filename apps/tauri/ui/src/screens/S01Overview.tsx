import {
  Activity,
  Clock,
  FileDown,
  HardDrive,
  Lock,
  RefreshCw,
  ScanLine,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { useEffect, useState } from "react";
import { AlertBanner } from "../components/ui/AlertBanner";
import { Button } from "../components/ui/Button";
import { HealthPerformanceGauge } from "../components/ui/HealthPerformanceGauge";
import { ScreenSkeleton } from "../components/ui/Skeleton";
import { TemperatureBadge } from "../components/ui/TemperatureBadge";
import { formatBytes, formatRelativeTime, getDriveOverview, maskSerial } from "../lib/api";
import type { DriveOverview, DriveSummary, ScreenId, ViewStateOverride } from "../types/storage";

interface S01OverviewProps {
  drive: DriveSummary | null;
  stateOverride: ViewStateOverride;
  onNavigate: (s: ScreenId) => void;
  onRetry: () => void;
}

export function S01Overview({ drive, stateOverride, onNavigate, onRetry }: S01OverviewProps) {
  const [overview, setOverview] = useState<DriveOverview | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    if (!drive) {
      setOverview(null);
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    getDriveOverview(drive.id)
      .then((res) => {
        if (active) setOverview(res);
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : "Failed to load overview.");
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [drive?.id]);

  if (stateOverride === "loading" || loading) {
    return <ScreenSkeleton rows={4} />;
  }

  if (stateOverride === "permission") {
    return (
      <div className="card-surface p-6 space-y-4">
        <AlertBanner
          variant="warning"
          title="Disk-read permission required"
          message={`Storage Check Up needs disk-read permission to query S.M.A.R.T. health on ${
            drive?.model ?? "this drive"
          }.`}
          action={
            <Button size="sm" variant="primary" icon={<Lock className="w-4 h-4" />} onClick={onRetry}>
              Retry Access
            </Button>
          }
        />
      </div>
    );
  }

  if (stateOverride === "error" || error) {
    return (
      <div className="card-surface p-6 space-y-4">
        <AlertBanner
          variant="critical"
          title="Unable to read drive overview"
          message={error ?? "The storage telemetry service returned an unexpected error."}
          action={
            <Button size="sm" variant="secondary" icon={<RefreshCw className="w-4 h-4" />} onClick={onRetry}>
              Retry
            </Button>
          }
        />
      </div>
    );
  }

  if (stateOverride === "empty" || !drive || !overview) {
    return (
      <div className="card-surface p-8 text-center space-y-3">
        <HardDrive className="w-10 h-10 mx-auto text-[var(--color-text-muted)]" aria-hidden="true" />
        <h2 className="text-[16px] font-semibold m-0">No drives detected</h2>
        <p className="text-[13px] text-[var(--color-text-muted)] max-w-md mx-auto m-0">
          No S.M.A.R.T.-capable drives detected yet. Connect a drive or check device permissions.
        </p>
        <div className="pt-2">
          <Button size="md" variant="secondary" icon={<RefreshCw className="w-4 h-4" />} onClick={onRetry}>
            Scan Attached Drives
          </Button>
        </div>
      </div>
    );
  }

  const d = overview.drive;
  const isCritical = d.health_pct !== null && d.health_pct < 50;
  const isWarning = d.health_pct !== null && d.health_pct >= 50 && d.health_pct < 80;
  const hasDeductions = overview.deductions.length > 0;

  const bannerVariant = d.usb_bridge_limited
    ? "usb-bridge-limitation"
    : isCritical
      ? "critical"
      : isWarning || hasDeductions
        ? "warning"
        : "info";

  return (
    <div className="space-y-5">
      {stateOverride === "offline" && (
        <AlertBanner
          variant="warning"
          title="Host offline — showing last-known snapshot"
          message={`Last heartbeat received ${formatRelativeTime(d.last_seen_at)}. Live tests are paused until the host reconnects.`}
        />
      )}

      <AlertBanner
        variant={bannerVariant}
        title={
          d.usb_bridge_limited
            ? "USB enclosure hides S.M.A.R.T. health counters"
            : isCritical
              ? "Critical drive health warning"
              : hasDeductions
                ? "Drive health deduction noticed"
                : "Drive health status"
        }
        message={d.status_text}
        action={
          hasDeductions ? (
            <Button size="sm" variant="secondary" onClick={() => onNavigate("S03")}>
              Inspect S.M.A.R.T.
            </Button>
          ) : undefined
        }
      />

      {/* Hero Gauges + Summary */}
      <section className="grid grid-cols-1 lg:grid-cols-3 gap-4" aria-label="Health and performance summary">
        <div className="card-surface p-5 flex flex-col items-center justify-center">
          <HealthPerformanceGauge
            label="Health"
            value={d.health_pct}
            deductions={overview.deductions}
            showBreakdownToggle
          />
        </div>

        <div className="card-surface p-5 flex flex-col items-center justify-center">
          <HealthPerformanceGauge label="Performance" value={d.performance_pct} />
          <p className="text-[12px] text-[var(--color-text-muted)] text-center mt-3 mb-0">
            Estimated from transfer stability, thermal headroom, and queue errors.
          </p>
        </div>

        <div className="card-surface p-5 flex flex-col justify-between gap-4">
          <div className="space-y-2">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[12px] font-semibold uppercase tracking-wider text-[var(--color-text-muted)]">
                Thermal &amp; Identity
              </span>
              <TemperatureBadge tempC={d.temp_current_c} size="md" />
            </div>
            <h2 className="text-[16px] font-semibold text-[var(--color-text)] break-words m-0">
              {d.model}
            </h2>
            <p className="text-[12px] text-[var(--color-text-muted)] font-mono-data m-0">
              {d.device_path} • {d.interface} • Serial {maskSerial(d.serial)}
            </p>
          </div>

          <div className="space-y-1.5 pt-3 border-t border-[var(--color-border)]">
            <div className="text-[12px] font-semibold text-[var(--color-text)] flex items-center gap-1.5">
              <Sparkles className="w-3.5 h-3.5 text-[var(--color-accent)]" aria-hidden="true" />
              <span>Recommended Next Step</span>
            </div>
            <p className="text-[13px] text-[var(--color-text-muted)] m-0">
              {overview.recommendations[0]}
            </p>
          </div>
        </div>
      </section>

      {/* Key Lifetime Metrics */}
      <section className="grid grid-cols-2 lg:grid-cols-4 gap-3" aria-label="Key drive metrics">
        <div className="card-surface p-4">
          <div className="text-[12px] text-[var(--color-text-muted)] flex items-center gap-1.5">
            <Clock className="w-3.5 h-3.5" aria-hidden="true" />
            <span>Estimated Lifetime</span>
          </div>
          <div className="mt-1 text-[20px] font-bold font-mono-data">
            {d.estimated_days_left !== null
              ? d.estimated_days_left >= 1000
                ? "> 1,000 days"
                : `${d.estimated_days_left} days`
              : "Unavailable"}
          </div>
        </div>

        <div className="card-surface p-4">
          <div className="text-[12px] text-[var(--color-text-muted)] flex items-center gap-1.5">
            <HardDrive className="w-3.5 h-3.5" aria-hidden="true" />
            <span>Capacity</span>
          </div>
          <div className="mt-1 text-[20px] font-bold font-mono-data">
            {formatBytes(d.capacity_bytes)}
          </div>
        </div>

        <div className="card-surface p-4">
          <div className="text-[12px] text-[var(--color-text-muted)] flex items-center gap-1.5">
            <Activity className="w-3.5 h-3.5" aria-hidden="true" />
            <span>Total Bytes Written</span>
          </div>
          <div className="mt-1 text-[20px] font-bold font-mono-data">
            {d.total_bytes_written !== null ? formatBytes(d.total_bytes_written) : "Unavailable"}
          </div>
        </div>

        <div className="card-surface p-4">
          <div className="text-[12px] text-[var(--color-text-muted)] flex items-center gap-1.5">
            <ShieldCheck className="w-3.5 h-3.5" aria-hidden="true" />
            <span>Power-On Hours</span>
          </div>
          <div className="mt-1 text-[20px] font-bold font-mono-data">
            {d.power_on_hours !== null ? `${d.power_on_hours.toLocaleString()} hrs` : "Unavailable"}
          </div>
        </div>
      </section>

      {/* Quick Actions */}
      <section className="card-surface p-4 flex flex-wrap items-center justify-between gap-3" aria-label="Drive diagnostic actions">
        <div>
          <h3 className="text-[14px] font-semibold m-0">Quick Diagnostics</h3>
          <p className="text-[12px] text-[var(--color-text-muted)] m-0">
            Verify sectors without changing data or export a masked diagnostic snapshot.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="primary"
            size="md"
            icon={<ScanLine className="w-4 h-4" />}
            onClick={() => onNavigate("S07")}
          >
            Run Safe Read Check
          </Button>
          <Button
            variant="secondary"
            size="md"
            icon={<ShieldCheck className="w-4 h-4" />}
            onClick={() => onNavigate("S08")}
          >
            S.M.A.R.T. Self-Test
          </Button>
          <Button
            variant="ghost"
            size="md"
            icon={<FileDown className="w-4 h-4" />}
            onClick={() => onNavigate("S12")}
          >
            Export Report
          </Button>
        </div>
      </section>
    </div>
  );
}
