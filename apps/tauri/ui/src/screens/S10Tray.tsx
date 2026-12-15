import { useState } from "react";
import { Button } from "../components/ui/Button";
import { ScreenSkeleton } from "../components/ui/Skeleton";
import { TrayPopover } from "../components/ui/TrayPopover";
import type { DriveSummary, ViewStateOverride } from "../types/storage";

interface S10TrayProps {
  drives: DriveSummary[];
  stateOverride: ViewStateOverride;
  onSelectDrive: (id: string) => void;
  onOpenDashboard: () => void;
}

export function S10Tray({
  drives,
  stateOverride,
  onSelectDrive,
  onOpenDashboard,
}: S10TrayProps) {
  const [alertsPaused, setAlertsPaused] = useState(false);
  const [popoverMode, setPopoverMode] = useState<"compact-filled" | "alert-highlight" | "daemon-disconnected">("compact-filled");

  if (stateOverride === "loading") {
    return <ScreenSkeleton rows={3} />;
  }

  const effectiveDrives =
    stateOverride === "empty"
      ? []
      : popoverMode === "alert-highlight"
        ? drives.filter((d) => (d.health_pct ?? 100) < 90 || (d.temp_current_c ?? 0) >= 48)
        : drives;

  return (
    <div className="space-y-5">
      <div className="card-surface p-4 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-[16px] font-semibold m-0">Menu Bar &amp; System Tray Popover</h2>
          <p className="text-[12px] text-[var(--color-text-muted)] m-0 mt-0.5">
            Glanceable desktop tray status running on the event-driven Rust daemon (&lt;0.1% idle CPU).
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Tray popover preview state">
          <Button
            size="sm"
            variant={popoverMode === "compact-filled" ? "primary" : "secondary"}
            onClick={() => setPopoverMode("compact-filled")}
          >
            All Drives
          </Button>
          <Button
            size="sm"
            variant={popoverMode === "alert-highlight" ? "primary" : "secondary"}
            onClick={() => setPopoverMode("alert-highlight")}
          >
            Alert Highlight
          </Button>
          <Button
            size="sm"
            variant={popoverMode === "daemon-disconnected" ? "primary" : "secondary"}
            onClick={() => setPopoverMode("daemon-disconnected")}
          >
            Daemon Disconnected
          </Button>
        </div>
      </div>

      <div className="flex justify-center py-4">
        <TrayPopover
          drives={effectiveDrives}
          alertsPaused={alertsPaused}
          daemonConnected={
            stateOverride !== "offline" && popoverMode !== "daemon-disconnected"
          }
          onTogglePause={() => setAlertsPaused((p) => !p)}
          onSelectDrive={onSelectDrive}
          onOpenDashboard={onOpenDashboard}
        />
      </div>
    </div>
  );
}
