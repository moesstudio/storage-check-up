import { ChevronDown, ChevronUp, ShieldAlert, ShieldCheck, ShieldQuestion } from "lucide-react";
import { useState } from "react";
import type { HealthDeduction } from "../../types/storage";

interface HealthPerformanceGaugeProps {
  label: string;
  value: number | null;
  variant?: "radial-arc" | "linear-bar";
  deductions?: HealthDeduction[];
  showBreakdownToggle?: boolean;
}

export function HealthPerformanceGauge({
  label,
  value,
  variant = "radial-arc",
  deductions = [],
  showBreakdownToggle = false,
}: HealthPerformanceGaugeProps) {
  const [expanded, setExpanded] = useState(false);

  const tone =
    value === null
      ? "unknown"
      : value >= 80
        ? "healthy"
        : value >= 50
          ? "warning"
          : "critical";

  const strokeColor =
    tone === "healthy"
      ? "var(--color-success)"
      : tone === "warning"
        ? "var(--color-warning)"
        : tone === "critical"
          ? "var(--color-danger)"
          : "var(--color-text-muted)";

  const textColorClass =
    tone === "healthy"
      ? "text-[var(--color-success)]"
      : tone === "warning"
        ? "text-[var(--color-warning)]"
        : tone === "critical"
          ? "text-[var(--color-danger)]"
          : "text-[var(--color-text-muted)]";

  if (variant === "linear-bar") {
    const pct = value ?? 0;
    return (
      <div
        className="space-y-1.5 w-full"
        role="meter"
        aria-label={label}
        aria-valuenow={value ?? 0}
        aria-valuemin={0}
        aria-valuemax={100}
      >
        <div className="flex items-center justify-between text-[12px]">
          <span className="text-[var(--color-text-muted)]">{label}</span>
          <span className={`font-mono-data font-semibold ${textColorClass}`}>
            {value !== null ? `${value}%` : "N/A"}
          </span>
        </div>
        <div className="h-2 w-full rounded-[var(--radius-pill)] bg-[var(--color-surface-elevated)] border border-[var(--color-border)] overflow-hidden">
          <div
            className="h-full rounded-[var(--radius-pill)] transition-all duration-[var(--motion-base)]"
            style={{ width: `${pct}%`, backgroundColor: strokeColor }}
          />
        </div>
      </div>
    );
  }

  const radius = 56;
  const circumference = 2 * Math.PI * radius;
  const pct = value ?? 0;
  const offset = circumference - (pct / 100) * circumference;

  return (
    <div className="flex flex-col items-center">
      <div
        className="relative w-[140px] h-[140px] flex items-center justify-center"
        role="meter"
        aria-label={label}
        aria-valuenow={value ?? 0}
        aria-valuemin={0}
        aria-valuemax={100}
      >
        <svg className="w-[140px] h-[140px] -rotate-90" viewBox="0 0 140 140" aria-hidden="true">
          <circle
            cx="70"
            cy="70"
            r={radius}
            fill="none"
            stroke="var(--color-border)"
            strokeWidth="10"
          />
          <circle
            cx="70"
            cy="70"
            r={radius}
            fill="none"
            stroke={strokeColor}
            strokeWidth="10"
            strokeLinecap="round"
            strokeDasharray={circumference}
            strokeDashoffset={value !== null ? offset : circumference}
            className="transition-all duration-[var(--motion-base)]"
          />
        </svg>
        <div className="absolute inset-0 flex flex-col items-center justify-center text-center">
          <span className={`font-mono-data text-[28px] leading-[34px] font-bold ${textColorClass}`}>
            {value !== null ? `${value}%` : "—"}
          </span>
          <span className="text-[12px] text-[var(--color-text-muted)] font-medium mt-0.5">
            {label}
          </span>
        </div>
      </div>

      {showBreakdownToggle && (
        <div className="mt-3 w-full">
          <button
            type="button"
            onClick={() => setExpanded((prev) => !prev)}
            aria-expanded={expanded}
            className="w-full flex items-center justify-center gap-1.5 text-[12px] font-medium text-[var(--color-accent)] hover:text-[var(--color-accent-hover)] py-1 cursor-pointer"
          >
            {tone === "unknown" ? (
              <ShieldQuestion className="w-3.5 h-3.5" aria-hidden="true" />
            ) : deductions.length > 0 ? (
              <ShieldAlert className="w-3.5 h-3.5" aria-hidden="true" />
            ) : (
              <ShieldCheck className="w-3.5 h-3.5" aria-hidden="true" />
            )}
            <span>Why this score?</span>
            {expanded ? <ChevronUp className="w-3.5 h-3.5" /> : <ChevronDown className="w-3.5 h-3.5" />}
          </button>

          {expanded && (
            <div className="mt-2 card-elevated p-3 text-[12px] space-y-2 text-left">
              {value === null ? (
                <p className="text-[var(--color-text-muted)]">
                  S.M.A.R.T. health counters are hidden by the USB enclosure bridge, so no deduction score can be calculated.
                </p>
              ) : deductions.length === 0 ? (
                <p className="text-[var(--color-text-muted)]">
                  100% baseline with 0 point deductions across critical S.M.A.R.T. sector and media-integrity counters.
                </p>
              ) : (
                <ul className="space-y-1.5">
                  {deductions.map((d) => (
                    <li key={`${d.attr_id}-${d.attr_name}`} className="flex items-start justify-between gap-2">
                      <span className="text-[var(--color-text)]">{d.reason}</span>
                      <span className="font-mono-data font-semibold text-[var(--color-warning)] shrink-0">
                        -{d.points} pts
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
