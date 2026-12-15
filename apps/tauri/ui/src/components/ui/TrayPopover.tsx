import { BellOff, BellRing, ExternalLink, HardDrive, WifiOff } from "lucide-react";
import type { DriveSummary } from "../../types/storage";
import { Button } from "./Button";
import { TemperatureBadge } from "./TemperatureBadge";

interface TrayPopoverProps {
  drives: DriveSummary[];
  alertsPaused: boolean;
  daemonConnected: boolean;
  onTogglePause: () => void;
  onSelectDrive: (driveId: string) => void;
  onOpenDashboard: () => void;
}

export function TrayPopover({
  drives,
  alertsPaused,
  daemonConnected,
  onTogglePause,
  onSelectDrive,
  onOpenDashboard,
}: TrayPopoverProps) {
  const healthyCount = drives.filter((d) => (d.health_pct ?? 100) >= 80).length;
  const maxTemp = drives.reduce(
    (max, d) => (d.temp_current_c !== null && d.temp_current_c > max ? d.temp_current_c : max),
    0
  );

  return (
    <div className="w-full max-w-[340px] bg-[var(--color-surface)] border border-[var(--color-border)] rounded-[var(--radius-lg)] shadow-[var(--shadow-pop)] overflow-hidden">
      <div className="px-4 py-3 bg-[var(--color-surface-elevated)] border-b border-[var(--color-border)] flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 min-w-0">
          <img
            src="/favicon.png"
            alt="Storage Check Up mark"
            className="w-5 h-5 rounded-[4px] shrink-0"
          />
          <div className="min-w-0">
            <div className="text-[13px] font-semibold truncate">Storage Check Up</div>
            <div className="text-[11px] text-[var(--color-text-muted)] font-mono-data truncate">
              {daemonConnected
                ? `${healthyCount} of ${drives.length} drives healthy • Peak ${maxTemp.toFixed(0)}°C`
                : "Background daemon disconnected"}
            </div>
          </div>
        </div>
      </div>

      {!daemonConnected ? (
        <div className="p-5 text-center space-y-2">
          <WifiOff className="w-7 h-7 mx-auto text-[var(--color-warning)]" aria-hidden="true" />
          <p className="text-[13px] font-medium m-0">Background service is paused or stopped</p>
          <p className="text-[12px] text-[var(--color-text-muted)] m-0">
            Open the dashboard to restart live wake-only drive telemetry.
          </p>
        </div>
      ) : (
        <div className="max-h-[300px] overflow-y-auto divide-y divide-[var(--color-border)]">
          {drives.map((d) => {
            const healthColor =
              d.health_pct === null
                ? "text-[var(--color-text-muted)]"
                : d.health_pct >= 80
                  ? "text-[var(--color-success)]"
                  : d.health_pct >= 50
                    ? "text-[var(--color-warning)]"
                    : "text-[var(--color-danger)]";
            return (
              <button
                key={d.id}
                type="button"
                onClick={() => onSelectDrive(d.id)}
                className="w-full px-4 py-2.5 flex items-center justify-between gap-2 text-left hover:bg-[var(--color-surface-elevated)] transition-colors cursor-pointer"
              >
                <div className="flex items-center gap-2.5 min-w-0">
                  <HardDrive className="w-4 h-4 text-[var(--color-text-muted)] shrink-0" />
                  <div className="min-w-0">
                    <div className="text-[13px] font-medium truncate">{d.model}</div>
                    <div className="text-[11px] text-[var(--color-text-muted)] font-mono-data">
                      {d.node_name} • {d.interface}
                    </div>
                  </div>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <span className={`font-mono-data text-[13px] font-bold ${healthColor}`}>
                    {d.health_pct !== null ? `${d.health_pct}%` : "N/A"}
                  </span>
                  <TemperatureBadge tempC={d.temp_current_c} size="sm" />
                </div>
              </button>
            );
          })}
        </div>
      )}

      <div className="px-3 py-2.5 bg-[var(--color-surface-elevated)] border-t border-[var(--color-border)] flex items-center justify-between gap-2">
        <Button
          size="sm"
          variant="ghost"
          icon={alertsPaused ? <BellRing className="w-3.5 h-3.5" /> : <BellOff className="w-3.5 h-3.5" />}
          onClick={onTogglePause}
        >
          {alertsPaused ? "Resume Alerts" : "Pause Alerts"}
        </Button>
        <Button
          size="sm"
          variant="primary"
          icon={<ExternalLink className="w-3.5 h-3.5" />}
          onClick={onOpenDashboard}
        >
          Open Dashboard
        </Button>
      </div>
    </div>
  );
}
