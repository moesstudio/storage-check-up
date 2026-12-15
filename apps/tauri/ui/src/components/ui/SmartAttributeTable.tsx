import { ArrowUpDown, ChevronDown, ChevronRight } from "lucide-react";
import React, { useMemo, useState } from "react";
import type { SmartAttribute } from "../../types/storage";
import { AlertBanner } from "./AlertBanner";

interface SmartAttributeTableProps {
  attributes: SmartAttribute[];
  usbBridgeLimited?: boolean;
  variant?: "summary-first" | "full-raw";
}

export function SmartAttributeTable({
  attributes,
  usbBridgeLimited = false,
  variant = "summary-first",
}: SmartAttributeTableProps) {
  const [expandedId, setExpandedId] = useState<string | null>(null);
  const [sortBy, setSortBy] = useState<"id" | "severity">("severity");
  const [sortAsc, setSortAsc] = useState(false);

  const rows = useMemo(() => {
    const filtered =
      variant === "summary-first"
        ? attributes.filter(
            (a) =>
              a.severity !== "ok" ||
              a.deduction_pts > 0 ||
              [5, 9, 177, 194, 197, 198, 205, 214].includes(a.attr_id)
          )
        : attributes;

    return [...filtered].sort((a, b) => {
      if (sortBy === "id") {
        return sortAsc ? a.attr_id - b.attr_id : b.attr_id - a.attr_id;
      }
      const rank = { critical: 3, warn: 2, ok: 1 };
      const diff = rank[b.severity] - rank[a.severity];
      return sortAsc ? -diff : diff;
    });
  }, [attributes, variant, sortBy, sortAsc]);

  if (usbBridgeLimited) {
    return (
      <AlertBanner
        variant="usb-bridge-limitation"
        title="S.M.A.R.T. pass-through blocked by USB enclosure"
        message="Your USB enclosure hides S.M.A.R.T. counters from the OS. Connect directly via SATA/NVMe or use a UASP/SAT-compatible dock to inspect sector attributes."
      />
    );
  }

  if (rows.length === 0) {
    return (
      <div className="card-surface p-6 text-center text-[13px] text-[var(--color-text-muted)]">
        No S.M.A.R.T. attributes match the current filter.
      </div>
    );
  }

  const toggleSort = (col: "id" | "severity") => {
    if (sortBy === col) setSortAsc((p) => !p);
    else {
      setSortBy(col);
      setSortAsc(false);
    }
  };

  const badgeFor = (sev: SmartAttribute["severity"]) => {
    if (sev === "critical") {
      return "text-[var(--color-danger)] border-[var(--color-danger)]";
    }
    if (sev === "warn") {
      return "text-[var(--color-warning)] border-[var(--color-warning)]";
    }
    return "text-[var(--color-success)] border-[var(--color-border)]";
  };

  return (
    <div className="card-surface overflow-hidden">
      {/* Desktop Table */}
      <div className="hidden md:block overflow-x-auto">
        <table className="w-full text-left border-collapse">
          <thead className="bg-[var(--color-surface-elevated)] text-[12px] text-[var(--color-text-muted)] border-b border-[var(--color-border)]">
            <tr>
              <th scope="col" className="py-2.5 px-3 w-20">
                <button
                  type="button"
                  onClick={() => toggleSort("id")}
                  className="inline-flex items-center gap-1 font-semibold hover:text-[var(--color-text)] cursor-pointer"
                >
                  <span>ID</span>
                  <ArrowUpDown className="w-3 h-3" />
                </button>
              </th>
              <th scope="col" className="py-2.5 px-3">Attribute</th>
              <th scope="col" className="py-2.5 px-3">Value / Worst / Thresh</th>
              <th scope="col" className="py-2.5 px-3">Raw</th>
              <th scope="col" className="py-2.5 px-3">
                <button
                  type="button"
                  onClick={() => toggleSort("severity")}
                  className="inline-flex items-center gap-1 font-semibold hover:text-[var(--color-text)] cursor-pointer"
                >
                  <span>Status</span>
                  <ArrowUpDown className="w-3 h-3" />
                </button>
              </th>
            </tr>
          </thead>
          <tbody>
            {rows.map((attr) => {
              const isOpen = expandedId === attr.id;
              return (
                <React.Fragment key={attr.id}>
                  <tr
                    className={`border-b border-[var(--color-border)] text-[13px] hover:bg-[var(--color-surface-elevated)] ${
                      attr.severity === "critical"
                        ? "bg-[var(--color-danger)]/5"
                        : attr.severity === "warn"
                          ? "bg-[var(--color-warning)]/5"
                          : ""
                    }`}
                  >
                    <td className="py-2.5 px-3 font-mono-data text-[var(--color-text-muted)]">
                      #{attr.attr_id}
                    </td>
                    <td className="py-2.5 px-3">
                      <button
                        type="button"
                        aria-expanded={isOpen}
                        onClick={() => setExpandedId(isOpen ? null : attr.id)}
                        className="inline-flex items-center gap-2 font-medium text-[var(--color-text)] hover:text-[var(--color-accent)] cursor-pointer text-left"
                      >
                        {isOpen ? (
                          <ChevronDown className="w-4 h-4 shrink-0" />
                        ) : (
                          <ChevronRight className="w-4 h-4 shrink-0" />
                        )}
                        <span>{attr.name}</span>
                      </button>
                    </td>
                    <td className="py-2.5 px-3 font-mono-data text-[12px] text-[var(--color-text-muted)]">
                      {attr.current_val ?? "—"} / {attr.worst_val ?? "—"} /{" "}
                      {attr.threshold_val ?? "—"}
                    </td>
                    <td className="py-2.5 px-3 font-mono-data font-semibold">
                      {attr.raw_value} {attr.normalized_unit}
                    </td>
                    <td className="py-2.5 px-3">
                      <span
                        className={`inline-flex items-center gap-1 px-2.5 py-0.5 rounded-[var(--radius-pill)] border text-[11px] font-semibold uppercase ${badgeFor(
                          attr.severity
                        )}`}
                      >
                        {attr.severity}
                        {attr.deduction_pts > 0 ? ` (-${attr.deduction_pts} pts)` : ""}
                      </span>
                    </td>
                  </tr>
                  {isOpen && (
                    <tr className="bg-[var(--color-surface-elevated)] border-b border-[var(--color-border)]">
                      <td colSpan={5} className="px-4 py-3 text-[13px] text-[var(--color-text-muted)]">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <p className="m-0 text-[var(--color-text)]">{attr.description}</p>
                          <span className="font-mono-data text-[12px]">
                            Hex ID: 0x{attr.attr_id.toString(16).toUpperCase().padStart(2, "0")}
                          </span>
                        </div>
                      </td>
                    </tr>
                  )}
                </React.Fragment>
              );
            })}
          </tbody>
        </table>
      </div>

      {/* Mobile Stacked Cards */}
      <div className="md:hidden divide-y divide-[var(--color-border)]">
        {rows.map((attr) => (
          <div key={attr.id} className="p-3.5 space-y-1.5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[13px] font-semibold text-[var(--color-text)]">
                #{attr.attr_id} {attr.name}
              </span>
              <span
                className={`px-2 py-0.5 rounded-[var(--radius-pill)] border text-[11px] font-semibold uppercase ${badgeFor(
                  attr.severity
                )}`}
              >
                {attr.severity}
              </span>
            </div>
            <div className="flex items-center justify-between text-[12px] font-mono-data text-[var(--color-text-muted)]">
              <span>Raw: {attr.raw_value} {attr.normalized_unit}</span>
              {attr.deduction_pts > 0 && (
                <span className="text-[var(--color-warning)]">-{attr.deduction_pts} pts</span>
              )}
            </div>
            <p className="text-[12px] text-[var(--color-text-muted)] m-0">{attr.description}</p>
          </div>
        ))}
      </div>
    </div>
  );
}
