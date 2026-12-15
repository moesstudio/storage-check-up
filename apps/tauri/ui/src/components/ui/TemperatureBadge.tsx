import { Thermometer } from "lucide-react";

interface TemperatureBadgeProps {
  tempC: number | null;
  warnThreshold?: number;
  criticalThreshold?: number;
  variant?: "pill" | "thermal-bar";
  minC?: number | null;
  avgC?: number | null;
  maxC?: number | null;
  size?: "sm" | "md";
}

export function TemperatureBadge({
  tempC,
  warnThreshold = 45,
  criticalThreshold = 55,
  variant = "pill",
  minC = null,
  avgC = null,
  maxC = null,
  size = "sm",
}: TemperatureBadgeProps) {
  if (tempC === null) {
    return (
      <span
        className={`inline-flex items-center gap-1.5 font-mono-data rounded-[var(--radius-pill)] border border-[var(--color-border)] bg-[var(--color-surface-elevated)] text-[var(--color-text-muted)] ${
          size === "sm" ? "h-6 px-2.5 text-[12px]" : "h-8 px-3 text-[13px]"
        }`}
      >
        <Thermometer className="w-3.5 h-3.5" aria-hidden="true" />
        <span>Sensor N/A</span>
      </span>
    );
  }

  const state =
    tempC >= criticalThreshold
      ? "hot"
      : tempC >= warnThreshold
        ? "warm"
        : "cool";

  const colorClass =
    state === "hot"
      ? "border-[var(--color-danger)] text-[var(--color-danger)]"
      : state === "warm"
        ? "border-[var(--color-warning)] text-[var(--color-warning)]"
        : "border-[var(--color-border)] text-[var(--color-info)]";

  const statusLabel =
    state === "hot" ? "Hot" : state === "warm" ? "Warm" : "Normal";

  if (variant === "thermal-bar") {
    const pct = Math.max(4, Math.min(100, ((tempC - 15) / 65) * 100));
    const fillBg =
      state === "hot"
        ? "bg-[var(--color-danger)]"
        : state === "warm"
          ? "bg-[var(--color-warning)]"
          : "bg-[var(--color-accent)]";

    return (
      <div className="space-y-2">
        <div className="flex items-center justify-between text-[13px]">
          <span className="inline-flex items-center gap-1.5 font-medium">
            <Thermometer className="w-4 h-4 text-[var(--color-text-muted)]" aria-hidden="true" />
            <span>Thermal Envelope ({statusLabel})</span>
          </span>
          <span className="font-mono-data font-semibold">
            {tempC.toFixed(1)} °C
          </span>
        </div>
        <div className="h-2.5 w-full rounded-[var(--radius-pill)] bg-[var(--color-surface-elevated)] border border-[var(--color-border)] overflow-hidden">
          <div
            className={`h-full rounded-[var(--radius-pill)] transition-all duration-[var(--motion-base)] ${fillBg}`}
            style={{ width: `${pct}%` }}
          />
        </div>
        <div className="flex flex-wrap justify-between gap-2 text-[12px] text-[var(--color-text-muted)] font-mono-data">
          <span>Min: {minC !== null ? `${minC.toFixed(1)} °C` : "—"}</span>
          <span>Avg: {avgC !== null ? `${avgC.toFixed(1)} °C` : "—"}</span>
          <span>Max: {maxC !== null ? `${maxC.toFixed(1)} °C` : "—"}</span>
          <span>Limit: {criticalThreshold} °C</span>
        </div>
      </div>
    );
  }

  return (
    <span
      className={`inline-flex items-center gap-1.5 font-mono-data whitespace-nowrap shrink-0 rounded-[var(--radius-pill)] border bg-[var(--color-bg)] ${colorClass} ${
        size === "sm" ? "h-6 px-2.5 text-[12px]" : "h-8 px-3 text-[13px]"
      }`}
      title={`${tempC.toFixed(1)} °C — ${statusLabel}`}
    >
      <Thermometer className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
      <span>{tempC.toFixed(0)} °C</span>
    </span>
  );
}
