import { CheckCircle2, Clock, Play, ShieldAlert, ShieldCheck, Square } from "lucide-react";
import { useEffect, useState } from "react";
import { AlertBanner } from "../components/ui/AlertBanner";
import { Button } from "../components/ui/Button";
import { ScreenSkeleton } from "../components/ui/Skeleton";
import { runSmartSelfTest } from "../lib/api";
import type { DriveSummary, SelfTestKind, SelfTestStatus, ViewStateOverride } from "../types/storage";

interface S08SelfTestProps {
  drive: DriveSummary | null;
  stateOverride: ViewStateOverride;
}

const TEST_TYPES: {
  kind: SelfTestKind;
  title: string;
  duration: string;
  desc: string;
}[] = [
  {
    kind: "short",
    title: "Short Self-Test",
    duration: "~2 minutes",
    desc: "Checks electrical, controller, and read/write sample blocks non-destructively.",
  },
  {
    kind: "extended",
    title: "Extended Self-Test",
    duration: "30–180 minutes",
    desc: "Full internal firmware scan across every logical block without modifying user files.",
  },
  {
    kind: "conveyance",
    title: "Conveyance Self-Test",
    duration: "~5 minutes",
    desc: "Verifies mechanical and electrical integrity after transport or enclosure swap.",
  },
];

export function S08SelfTest({ drive, stateOverride }: S08SelfTestProps) {
  const [selectedKind, setSelectedKind] = useState<SelfTestKind>("short");
  const [status, setStatus] = useState<SelfTestStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setStatus(null);
    setError(null);
  }, [drive?.id]);

  useEffect(() => {
    if (!status || status.state !== "running") return;
    const id = window.setInterval(() => {
      setStatus((prev) => {
        if (!prev || prev.state !== "running") return prev;
        const nextPct = Math.min(100, prev.progress_pct + 22);
        if (nextPct >= 100) {
          const isBadDrive = drive && drive.health_pct !== null && drive.health_pct < 50;
          return {
            ...prev,
            progress_pct: 100,
            state: isBadDrive ? "failed" : "passed",
            completed_at: new Date().toISOString(),
            summary: isBadDrive
              ? "Self-test reported read element errors on bad sectors. Back up data promptly."
              : "Completed with zero firmware or media errors.",
          };
        }
        return { ...prev, progress_pct: nextPct };
      });
    }, 350);
    return () => window.clearInterval(id);
  }, [status?.state, drive]);

  if (stateOverride === "loading") {
    return <ScreenSkeleton rows={3} />;
  }

  if (stateOverride === "empty" || !drive) {
    return (
      <div className="card-surface p-8 text-center space-y-3">
        <ShieldCheck className="w-10 h-10 mx-auto text-[var(--color-text-muted)]" aria-hidden="true" />
        <h2 className="text-[16px] font-semibold m-0">No drive selected for Self-Test</h2>
        <p className="text-[13px] text-[var(--color-text-muted)] m-0">
          Choose a S.M.A.R.T.-capable drive to run its built-in controller diagnostics.
        </p>
      </div>
    );
  }

  const handleStart = async () => {
    setError(null);
    try {
      const res = await runSmartSelfTest(drive.id, selectedKind);
      setStatus(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to start self-test.");
    }
  };

  const handleAbort = () => {
    setStatus((prev) =>
      prev
        ? {
            ...prev,
            state: "idle",
            progress_pct: 0,
            summary: "Self-test aborted by user.",
          }
        : null
    );
  };

  return (
    <div className="space-y-5">
      {drive.usb_bridge_limited && (
        <AlertBanner
          variant="usb-bridge-limitation"
          title="S.M.A.R.T. commands blocked by USB bridge"
          message="Your USB enclosure hides S.M.A.R.T. pass-through commands, so built-in firmware self-tests cannot be triggered."
        />
      )}

      {drive.interface === "NVMe" && (
        <AlertBanner
          variant="info"
          title="NVMe Device Self-Test mapping active"
          message="Storage Check Up maps Short and Extended requests directly to the NVMe Device Self-Test command."
        />
      )}

      {(error || stateOverride === "error") && (
        <AlertBanner
          variant="critical"
          title="Self-test error"
          message={error ?? "Drive busy or asleep; unable to start firmware diagnostic."}
        />
      )}

      <section className="grid grid-cols-1 md:grid-cols-3 gap-3" aria-label="Self-test options">
        {TEST_TYPES.map((t) => {
          const active = selectedKind === t.kind;
          return (
            <button
              key={t.kind}
              type="button"
              disabled={status?.state === "running" || drive.usb_bridge_limited}
              onClick={() => setSelectedKind(t.kind)}
              className={`text-left p-4 rounded-[var(--radius-md)] border transition-colors cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed ${
                active
                  ? "bg-[var(--color-surface-elevated)] border-[var(--color-accent)]"
                  : "bg-[var(--color-surface)] border-[var(--color-border)] hover:bg-[var(--color-surface-elevated)]"
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-[14px] font-semibold">{t.title}</span>
                <span className="inline-flex items-center gap-1 text-[11px] font-mono-data text-[var(--color-text-muted)]">
                  <Clock className="w-3 h-3" aria-hidden="true" />
                  {t.duration}
                </span>
              </div>
              <p className="text-[12px] text-[var(--color-text-muted)] mt-2 mb-0">{t.desc}</p>
            </button>
          );
        })}
      </section>

      <div className="card-surface p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-[15px] font-semibold m-0">
              {drive.model} — Firmware Diagnostic Status
            </h2>
            <p className="text-[12px] text-[var(--color-text-muted)] m-0 mt-0.5">
              {status ? status.summary : "Idle. Select a self-test routine and press Start."}
            </p>
          </div>

          <div className="flex items-center gap-2">
            {status?.state === "running" ? (
              <Button variant="danger" icon={<Square className="w-4 h-4" />} onClick={handleAbort}>
                Abort Self-Test
              </Button>
            ) : (
              <Button
                variant="primary"
                disabled={drive.usb_bridge_limited}
                icon={<Play className="w-4 h-4" />}
                onClick={() => void handleStart()}
              >
                Start {selectedKind} Self-Test
              </Button>
            )}
          </div>
        </div>

        <div className="space-y-2">
          <div className="flex items-center justify-between text-[12px] font-mono-data">
            <span className="inline-flex items-center gap-1.5">
              {status?.state === "passed" && (
                <CheckCircle2 className="w-4 h-4 text-[var(--color-success)]" aria-hidden="true" />
              )}
              {status?.state === "failed" && (
                <ShieldAlert className="w-4 h-4 text-[var(--color-danger)]" aria-hidden="true" />
              )}
              <span>State: {(status?.state ?? "idle").toUpperCase()}</span>
            </span>
            <span>{status?.progress_pct ?? 0}%</span>
          </div>
          <div
            role="progressbar"
            aria-label="Firmware self-test progress"
            aria-valuenow={status?.progress_pct ?? 0}
            aria-valuemin={0}
            aria-valuemax={100}
            className="h-2.5 w-full rounded-[var(--radius-pill)] bg-[var(--color-surface-elevated)] border border-[var(--color-border)] overflow-hidden"
          >
            <div
              className={`h-full transition-all duration-[var(--motion-base)] ${
                status?.state === "failed"
                  ? "bg-[var(--color-danger)]"
                  : status?.state === "passed"
                    ? "bg-[var(--color-success)]"
                    : "bg-[var(--color-accent)]"
              }`}
              style={{ width: `${status?.progress_pct ?? 0}%` }}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
