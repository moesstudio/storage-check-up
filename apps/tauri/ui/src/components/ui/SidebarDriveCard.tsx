import { HardDrive, Server, Usb } from "lucide-react";
import type { DriveSummary } from "../../types/storage";
import { formatBytes } from "../../lib/api";
import { TemperatureBadge } from "./TemperatureBadge";

interface SidebarDriveCardProps {
  drive: DriveSummary;
  selected?: boolean;
  offline?: boolean;
  variant?: "compact" | "detailed" | "remote-host";
  onClick?: () => void;
}

export function SidebarDriveCard({
  drive,
  selected = false,
  offline = false,
  variant = "detailed",
  onClick,
}: SidebarDriveCardProps) {
  const health = drive.health_pct;
  const severity =
    offline
      ? "offline"
      : health === null
        ? "default"
        : health < 50
          ? "critical"
          : health < 80 || (drive.temp_current_c !== null && drive.temp_current_c >= 50)
            ? "warning"
            : "default";

  const borderClass = selected
    ? "bg-[var(--color-surface-elevated)] border-[var(--color-accent)] border-l-4"
    : severity === "critical"
      ? "bg-[var(--color-surface)] border-[var(--color-danger)] hover:bg-[var(--color-surface-elevated)]"
      : severity === "warning"
        ? "bg-[var(--color-surface)] border-[var(--color-warning)] hover:bg-[var(--color-surface-elevated)]"
        : "bg-[var(--color-surface)] border-[var(--color-border)] hover:bg-[var(--color-surface-elevated)]";

  const healthColor =
    health === null
      ? "text-[var(--color-text-muted)]"
      : health >= 80
        ? "text-[var(--color-success)]"
        : health >= 50
          ? "text-[var(--color-warning)]"
          : "text-[var(--color-danger)]";

  const Icon = drive.interface === "USB" ? Usb : drive.is_remote ? Server : HardDrive;

  const accessibleLabel = `${drive.model}, ${drive.interface}, ${
    health !== null ? `${health}% health` : "health unavailable"
  }, ${drive.temp_current_c !== null ? `${drive.temp_current_c} degrees Celsius` : "temperature unavailable"}`;

  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={selected}
      aria-label={accessibleLabel}
      className={`w-full text-left rounded-[var(--radius-md)] border p-3 transition-colors duration-[var(--motion-fast)] cursor-pointer shadow-[var(--shadow-card)] ${borderClass} ${
        offline ? "opacity-65" : ""
      }`}
    >
      <div className="flex items-start justify-between gap-2">
        <div className="flex items-start gap-2 min-w-0">
          <Icon className="w-4 h-4 mt-0.5 shrink-0 text-[var(--color-accent)]" aria-hidden="true" />
          <div className="min-w-0">
            <div className="text-[13px] font-semibold text-[var(--color-text)] truncate" title={drive.model}>
              {drive.model}
            </div>
            {variant !== "compact" && (
              <div className="text-[12px] text-[var(--color-text-muted)] truncate font-mono-data">
                {drive.device_path} • {formatBytes(drive.capacity_bytes)}
              </div>
            )}
          </div>
        </div>
        <span className={`font-mono-data text-[13px] font-bold shrink-0 ${healthColor}`}>
          {health !== null ? `${health}%` : "N/A"}
        </span>
      </div>

      <div className="mt-2 flex items-center justify-between gap-2">
        <div className="flex items-center gap-1.5 min-w-0">
          <span className="text-[11px] px-2 py-0.5 rounded-[var(--radius-pill)] bg-[var(--color-bg)] border border-[var(--color-border)] text-[var(--color-text-muted)] font-mono-data">
            {drive.interface}
          </span>
          {(variant === "remote-host" || drive.is_remote) && (
            <span className="text-[11px] truncate text-[var(--color-info)]">
              {drive.node_name}
            </span>
          )}
        </div>
        <TemperatureBadge tempC={drive.temp_current_c} size="sm" />
      </div>
    </button>
  );
}
