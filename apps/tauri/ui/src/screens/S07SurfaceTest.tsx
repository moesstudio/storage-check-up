import { Pause, Play, ScanLine, ShieldAlert, Square } from "lucide-react";
import { useEffect, useState } from "react";
import { AlertBanner } from "../components/ui/AlertBanner";
import { Button } from "../components/ui/Button";
import { ModalDialog } from "../components/ui/ModalDialog";
import { SectorGridCanvas } from "../components/ui/SectorGridCanvas";
import { ScreenSkeleton } from "../components/ui/Skeleton";
import { controlSurfaceTest, startSurfaceTest } from "../lib/api";
import type {
  DriveSummary,
  SurfaceBlockState,
  SurfaceTestMode,
  SurfaceTestRun,
  ViewStateOverride,
} from "../types/storage";

interface S07SurfaceTestProps {
  drive: DriveSummary | null;
  stateOverride: ViewStateOverride;
}

const MODES: {
  id: SurfaceTestMode;
  title: string;
  desc: string;
  destructive: boolean;
}[] = [
  {
    id: "read",
    title: "Safe Read Check",
    desc: "Read Test verifies every block without changing your data.",
    destructive: false,
  },
  {
    id: "refresh",
    title: "Sector Refresh",
    desc: "Rewrites sector headers to revive weak magnetic blocks. Erases partition data.",
    destructive: true,
  },
  {
    id: "write",
    title: "Write Verification",
    desc: "Full write-and-read pattern across all sectors. Destroys all files on the drive.",
    destructive: true,
  },
  {
    id: "reinit",
    title: "Reinitialize Surface",
    desc: "Multi-pass zero overwrite and reallocation sweep. Permanent data erasure.",
    destructive: true,
  },
];

export function S07SurfaceTest({ drive, stateOverride }: S07SurfaceTestProps) {
  const [mode, setMode] = useState<SurfaceTestMode>("read");
  const [run, setRun] = useState<SurfaceTestRun | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [serialInput, setSerialInput] = useState("");
  const [error, setError] = useState<string | null>(null);

  // Reset run when switching drives
  useEffect(() => {
    setRun(null);
    setError(null);
    setConfirmOpen(false);
    setSerialInput("");
  }, [drive?.id]);

  // Simulate progressive block verification while running
  useEffect(() => {
    if (!run || run.status !== "running") return;
    const timer = window.setInterval(() => {
      setRun((prev) => {
        if (!prev || prev.status !== "running") return prev;
        const step = 250;
        const nextCompleted = Math.min(prev.total_blocks, prev.completed_blocks + step);
        const nextStates: SurfaceBlockState[] = [...prev.block_states];
        let slow = prev.slow_blocks;
        let weak = prev.weak_blocks;
        let bad = prev.bad_blocks;

        for (let i = prev.completed_blocks; i < nextCompleted; i++) {
          let s: SurfaceBlockState = "good";
          if (drive && drive.health_pct !== null && drive.health_pct < 50 && i % 430 === 17) {
            s = "bad";
            bad += 1;
          } else if (drive && drive.health_pct !== null && drive.health_pct < 90 && i % 710 === 9) {
            s = "weak";
            weak += 1;
          } else if (i % 1200 === 33) {
            s = "slow";
            slow += 1;
          }
          nextStates[i] = s;
        }

        const done = nextCompleted >= prev.total_blocks;
        return {
          ...prev,
          completed_blocks: nextCompleted,
          slow_blocks: slow,
          weak_blocks: weak,
          bad_blocks: bad,
          status: done ? "completed" : "running",
          ended_at: done ? new Date().toISOString() : null,
          block_states: nextStates,
        };
      });
    }, 120);

    return () => window.clearInterval(timer);
  }, [run?.id, run?.status, drive]);

  if (stateOverride === "loading") {
    return <ScreenSkeleton rows={4} />;
  }

  if (stateOverride === "empty" || !drive) {
    return (
      <div className="card-surface p-8 text-center space-y-3">
        <ScanLine className="w-10 h-10 mx-auto text-[var(--color-text-muted)]" aria-hidden="true" />
        <h2 className="text-[16px] font-semibold m-0">Select a local drive to run a Surface Test</h2>
        <p className="text-[13px] text-[var(--color-text-muted)] m-0">
          Surface verification maps every logical block on desktop-attached drives.
        </p>
      </div>
    );
  }

  const expectedLast4 = drive.serial.trim().slice(-4).toUpperCase();
  const selectedModeMeta = MODES.find((m) => m.id === mode) ?? MODES[0];

  const handleStartClick = async () => {
    setError(null);
    if (selectedModeMeta.destructive) {
      setSerialInput("");
      setConfirmOpen(true);
      return;
    }
    try {
      const started = await startSurfaceTest(drive.id, mode, null);
      setRun(started);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to start surface test.");
    }
  };

  const handleConfirmDestructive = async () => {
    setError(null);
    try {
      const started = await startSurfaceTest(drive.id, mode, serialInput);
      setRun(started);
      setConfirmOpen(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Confirmation check failed.");
    }
  };

  const handleControl = async (action: "pause" | "resume" | "abort") => {
    if (!run) return;
    try {
      const updated = await controlSurfaceTest(run.id, action);
      setRun((prev) => (prev ? { ...prev, status: updated.status, ended_at: updated.ended_at } : updated));
    } catch (err) {
      setError(err instanceof Error ? err.message : "Unable to update test state.");
    }
  };

  const previewStates: SurfaceBlockState[] =
    run?.block_states ?? Array.from({ length: 10000 }, () => "untested");
  const goodBlocks = run
    ? Math.max(0, run.completed_blocks - run.slow_blocks - run.weak_blocks - run.bad_blocks)
    : 0;

  return (
    <div className="space-y-5">
      <div className="md:hidden">
        <AlertBanner
          variant="info"
          title="Desktop-only raw block access"
          message="Raw sector surface verification requires direct desktop hardware access. Mobile companions show status summaries only."
        />
      </div>

      {(error || stateOverride === "error") && (
        <AlertBanner
          variant="critical"
          title="Surface test safety or device error"
          message={error ?? "Device disconnected mid-scan or insufficient block permissions."}
        />
      )}

      {run?.status === "completed" && (
        <AlertBanner
          variant={run.bad_blocks > 0 ? "critical" : "info"}
          title="Surface verification finished"
          message={`Verified ${run.total_blocks.toLocaleString()} blocks at ${run.speed_mbps.toFixed(0)} MB/s. Good: ${goodBlocks.toLocaleString()}, Slow: ${run.slow_blocks}, Weak: ${run.weak_blocks}, Bad: ${run.bad_blocks}.`}
        />
      )}

      {/* Mode Selection */}
      <section className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-3" aria-label="Surface test modes">
        {MODES.map((m) => {
          const active = mode === m.id;
          const blockedReason =
            m.destructive && drive.is_system_boot
              ? "Blocked on active boot volume"
              : m.destructive && drive.is_remote
                ? "Disabled over remote link"
                : null;
          return (
            <button
              key={m.id}
              type="button"
              disabled={run?.status === "running" || Boolean(blockedReason)}
              onClick={() => setMode(m.id)}
              className={`text-left p-4 rounded-[var(--radius-md)] border transition-colors cursor-pointer disabled:opacity-55 disabled:cursor-not-allowed ${
                active
                  ? "bg-[var(--color-surface-elevated)] border-[var(--color-accent)]"
                  : "bg-[var(--color-surface)] border-[var(--color-border)] hover:bg-[var(--color-surface-elevated)]"
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-[13px] font-semibold text-[var(--color-text)]">{m.title}</span>
                {m.destructive ? (
                  <span className="text-[10px] uppercase font-semibold px-2 py-0.5 rounded-[var(--radius-pill)] border border-[var(--color-danger)] text-[var(--color-danger)]">
                    Destructive
                  </span>
                ) : (
                  <span className="text-[10px] uppercase font-semibold px-2 py-0.5 rounded-[var(--radius-pill)] border border-[var(--color-success)] text-[var(--color-success)]">
                    Safe
                  </span>
                )}
              </div>
              <p className="text-[12px] text-[var(--color-text-muted)] mt-2 mb-0">{m.desc}</p>
              {blockedReason && (
                <p className="text-[11px] text-[var(--color-warning)] mt-2 mb-0 font-medium">
                  {blockedReason}
                </p>
              )}
            </button>
          );
        })}
      </section>

      {/* Controls Bar */}
      <div className="card-surface p-4 flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="text-[14px] font-semibold">
            {selectedModeMeta.title} — {drive.model}
          </div>
          <div className="text-[12px] text-[var(--color-text-muted)] font-mono-data">
            {run
              ? `Status: ${run.status.toUpperCase()} • ${run.speed_mbps.toFixed(0)} MB/s`
              : "Ready to scan 10,000 logical sector clusters"}
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {(!run || run.status === "completed" || run.status === "aborted") && (
            <Button
              variant={selectedModeMeta.destructive ? "danger" : "primary"}
              icon={<Play className="w-4 h-4" />}
              onClick={() => void handleStartClick()}
            >
              {selectedModeMeta.destructive ? "Start Destructive Test" : "Run Safe Read Check"}
            </Button>
          )}
          {run?.status === "running" && (
            <>
              <Button variant="secondary" icon={<Pause className="w-4 h-4" />} onClick={() => void handleControl("pause")}>
                Pause
              </Button>
              <Button variant="danger" icon={<Square className="w-4 h-4" />} onClick={() => void handleControl("abort")}>
                Abort
              </Button>
            </>
          )}
          {run?.status === "paused" && (
            <>
              <Button variant="primary" icon={<Play className="w-4 h-4" />} onClick={() => void handleControl("resume")}>
                Resume
              </Button>
              <Button variant="danger" icon={<Square className="w-4 h-4" />} onClick={() => void handleControl("abort")}>
                Abort
              </Button>
            </>
          )}
        </div>
      </div>

      <SectorGridCanvas
        blockStates={previewStates}
        completedBlocks={run?.completed_blocks ?? 0}
        goodBlocks={goodBlocks}
        slowBlocks={run?.slow_blocks ?? 0}
        weakBlocks={run?.weak_blocks ?? 0}
        badBlocks={run?.bad_blocks ?? 0}
        scanning={run?.status === "running"}
      />

      {/* Destructive Confirmation Modal */}
      <ModalDialog
        open={confirmOpen}
        onClose={() => setConfirmOpen(false)}
        title="Confirm destructive surface write test"
        description={`This write check erases all partitions and files on ${drive.model}. Type ${expectedLast4} to continue.`}
        size="sm"
        footer={
          <>
            <Button variant="ghost" onClick={() => setConfirmOpen(false)}>
              Cancel
            </Button>
            <Button
              variant="danger"
              disabled={serialInput.trim().toUpperCase() !== expectedLast4 || !expectedLast4}
              onClick={() => void handleConfirmDestructive()}
            >
              Erase &amp; Start Test
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          <div className="card-elevated p-3 flex items-start gap-2.5 text-[12px] text-[var(--color-warning)]">
            <ShieldAlert className="w-4 h-4 shrink-0 mt-0.5" aria-hidden="true" />
            <span>
              All volumes on <strong className="font-mono-data">{drive.device_path}</strong> will be permanently overwritten.
            </span>
          </div>
          <div className="space-y-1.5">
            <label htmlFor="confirm-serial-last4" className="block text-[12px] font-medium">
              Last 4 characters of serial (<span className="font-mono-data">{expectedLast4 || "NONE"}</span>)
            </label>
            <input
              id="confirm-serial-last4"
              type="text"
              value={serialInput}
              onChange={(e) => setSerialInput(e.target.value)}
              placeholder={expectedLast4}
              className="w-full h-10 px-3 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border-input)] font-mono-data text-[13px] text-[var(--color-text)]"
            />
          </div>
        </div>
      </ModalDialog>
    </div>
  );
}
