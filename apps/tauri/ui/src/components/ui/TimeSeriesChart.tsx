import { Table } from "lucide-react";
import { useState } from "react";
import { Skeleton } from "./Skeleton";

export interface ChartPoint {
  label: string;
  primary: number;
  secondary?: number;
}

interface TimeSeriesChartProps {
  title: string;
  variant: "temperature" | "throughput" | "iops";
  points: ChartPoint[];
  unit: string;
  primaryLabel: string;
  secondaryLabel?: string;
  warnThreshold?: number;
  criticalThreshold?: number;
  loading?: boolean;
  emptyMessage?: string;
}

export function TimeSeriesChart({
  title,
  variant,
  points,
  unit,
  primaryLabel,
  secondaryLabel,
  warnThreshold,
  criticalThreshold,
  loading = false,
  emptyMessage = "No telemetry samples available yet.",
}: TimeSeriesChartProps) {
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);
  const [showTable, setShowTable] = useState(false);

  if (loading) {
    return (
      <div className="card-surface p-4 space-y-3">
        <Skeleton className="h-5 w-48" />
        <Skeleton className="h-[220px] w-full" />
      </div>
    );
  }

  if (points.length === 0) {
    return (
      <div className="card-surface p-6 text-center text-[13px] text-[var(--color-text-muted)]">
        {emptyMessage}
      </div>
    );
  }

  const allVals = points.flatMap((p) =>
    p.secondary !== undefined ? [p.primary, p.secondary] : [p.primary]
  );
  if (warnThreshold !== undefined) allVals.push(warnThreshold);
  if (criticalThreshold !== undefined) allVals.push(criticalThreshold);

  const rawMin = Math.min(...allVals);
  const rawMax = Math.max(...allVals);
  const minVal = variant === "temperature" ? Math.max(0, Math.floor(rawMin - 4)) : 0;
  const maxVal = Math.max(minVal + 5, Math.ceil(rawMax * 1.1));

  const w = 720;
  const h = 230;
  const padL = 48;
  const padR = 16;
  const padT = 16;
  const padB = 28;
  const plotW = w - padL - padR;
  const plotH = h - padT - padB;

  const toX = (i: number) =>
    padL + (points.length <= 1 ? plotW / 2 : (i / (points.length - 1)) * plotW);
  const toY = (v: number) =>
    padT + plotH - ((v - minVal) / (maxVal - minVal || 1)) * plotH;

  const primaryPath = points
    .map((p, i) => `${i === 0 ? "M" : "L"} ${toX(i).toFixed(1)} ${toY(p.primary).toFixed(1)}`)
    .join(" ");

  const areaPath = `${primaryPath} L ${toX(points.length - 1).toFixed(1)} ${(padT + plotH).toFixed(1)} L ${toX(0).toFixed(1)} ${(padT + plotH).toFixed(1)} Z`;

  const secondaryPath =
    points[0].secondary !== undefined
      ? points
          .map(
            (p, i) =>
              `${i === 0 ? "M" : "L"} ${toX(i).toFixed(1)} ${toY(p.secondary ?? 0).toFixed(1)}`
          )
          .join(" ")
      : null;

  const activePoint = hoverIdx !== null ? points[hoverIdx] : points[points.length - 1];

  return (
    <div className="card-surface p-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-[14px] font-semibold text-[var(--color-text)] m-0">{title}</h3>
          <p className="text-[12px] text-[var(--color-text-muted)] font-mono-data m-0 mt-0.5">
            {primaryLabel}: {activePoint.primary.toFixed(variant === "temperature" ? 1 : 0)} {unit}
            {secondaryLabel && activePoint.secondary !== undefined
              ? ` • ${secondaryLabel}: ${activePoint.secondary.toFixed(0)} ${unit}`
              : ""}
            {` • ${activePoint.label}`}
          </p>
        </div>

        <button
          type="button"
          onClick={() => setShowTable((s) => !s)}
          aria-expanded={showTable}
          className="inline-flex items-center gap-1.5 text-[12px] px-2.5 py-1.5 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border)] text-[var(--color-text-muted)] hover:text-[var(--color-text)] cursor-pointer"
        >
          <Table className="w-3.5 h-3.5" aria-hidden="true" />
          <span>{showTable ? "Hide Data Table" : "Data Table"}</span>
        </button>
      </div>

      <div className="relative w-full overflow-hidden">
        <svg
          viewBox={`0 0 ${w} ${h}`}
          className="w-full h-[200px] md:h-[260px]"
          role="img"
          aria-label={`${title}. Latest ${primaryLabel}: ${activePoint.primary} ${unit}`}
          onMouseLeave={() => setHoverIdx(null)}
        >
          {[0, 0.25, 0.5, 0.75, 1].map((t) => {
            const y = padT + plotH * t;
            const val = maxVal - (maxVal - minVal) * t;
            return (
              <g key={t}>
                <line
                  x1={padL}
                  y1={y}
                  x2={w - padR}
                  y2={y}
                  stroke="var(--color-border)"
                  strokeWidth="1"
                  strokeDasharray="3 3"
                />
                <text
                  x={padL - 8}
                  y={y + 4}
                  textAnchor="end"
                  fill="var(--color-text-muted)"
                  fontSize="10"
                  fontFamily="var(--font-mono)"
                >
                  {val.toFixed(0)}
                </text>
              </g>
            );
          })}

          {warnThreshold !== undefined && (
            <line
              x1={padL}
              y1={toY(warnThreshold)}
              x2={w - padR}
              y2={toY(warnThreshold)}
              stroke="var(--color-warning)"
              strokeWidth="1.5"
              strokeDasharray="6 4"
            />
          )}

          {criticalThreshold !== undefined && (
            <line
              x1={padL}
              y1={toY(criticalThreshold)}
              x2={w - padR}
              y2={toY(criticalThreshold)}
              stroke="var(--color-danger)"
              strokeWidth="1.5"
              strokeDasharray="6 4"
            />
          )}

          <path d={areaPath} fill="var(--color-accent)" fillOpacity="0.12" />
          <path
            d={primaryPath}
            fill="none"
            stroke="var(--color-accent)"
            strokeWidth="2.5"
            strokeLinejoin="round"
            strokeLinecap="round"
          />

          {secondaryPath && (
            <path
              d={secondaryPath}
              fill="none"
              stroke="var(--color-info)"
              strokeWidth="2"
              strokeLinejoin="round"
              strokeLinecap="round"
            />
          )}

          {points.map((p, i) => (
            <g key={i}>
              <rect
                x={toX(i) - plotW / Math.max(2, points.length * 2)}
                y={padT}
                width={plotW / Math.max(1, points.length)}
                height={plotH}
                fill="transparent"
                onMouseEnter={() => setHoverIdx(i)}
              />
              {hoverIdx === i && (
                <circle
                  cx={toX(i)}
                  cy={toY(p.primary)}
                  r="4.5"
                  fill="var(--color-accent)"
                  stroke="var(--color-bg)"
                  strokeWidth="2"
                />
              )}
            </g>
          ))}

          {points
            .filter((_, i) => i === 0 || i === Math.floor(points.length / 2) || i === points.length - 1)
            .map((p, idx) => {
              const origIdx =
                idx === 0 ? 0 : idx === 1 ? Math.floor(points.length / 2) : points.length - 1;
              return (
                <text
                  key={origIdx}
                  x={toX(origIdx)}
                  y={h - 6}
                  textAnchor={idx === 0 ? "start" : idx === 2 ? "end" : "middle"}
                  fill="var(--color-text-muted)"
                  fontSize="10"
                  fontFamily="var(--font-mono)"
                >
                  {p.label}
                </text>
              );
            })}
        </svg>
      </div>

      {showTable && (
        <div
          tabIndex={0}
          aria-label={`${title} data table`}
          className="max-h-48 overflow-y-auto border border-[var(--color-border)] rounded-[var(--radius-sm)]"
        >
          <table className="w-full text-left text-[12px] border-collapse">
            <thead className="bg-[var(--color-surface-elevated)] text-[var(--color-text-muted)]">
              <tr>
                <th scope="col" className="p-2">Time</th>
                <th scope="col" className="p-2">{primaryLabel}</th>
                {secondaryLabel && <th scope="col" className="p-2">{secondaryLabel}</th>}
              </tr>
            </thead>
            <tbody>
              {points.map((p, i) => (
                <tr key={i} className="border-t border-[var(--color-border)] font-mono-data">
                  <td className="p-2 text-[var(--color-text-muted)]">{p.label}</td>
                  <td className="p-2">{p.primary} {unit}</td>
                  {secondaryLabel && <td className="p-2">{p.secondary ?? 0} {unit}</td>}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
