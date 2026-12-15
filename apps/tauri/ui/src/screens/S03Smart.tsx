import { Search, Wrench } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { AlertBanner } from "../components/ui/AlertBanner";
import { Button } from "../components/ui/Button";
import { ScreenSkeleton } from "../components/ui/Skeleton";
import { SmartAttributeTable } from "../components/ui/SmartAttributeTable";
import { getSmartAttributes } from "../lib/api";
import type { DriveSummary, SmartAttribute, SmartSeverity, ViewStateOverride } from "../types/storage";

interface S03SmartProps {
  drive: DriveSummary | null;
  stateOverride: ViewStateOverride;
}

export function S03Smart({ drive, stateOverride }: S03SmartProps) {
  const [attributes, setAttributes] = useState<SmartAttribute[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [viewMode, setViewMode] = useState<"summary-first" | "full-raw">("summary-first");
  const [severityFilter, setSeverityFilter] = useState<"all" | SmartSeverity>("all");
  const [query, setQuery] = useState("");

  useEffect(() => {
    let active = true;
    if (!drive) {
      setAttributes([]);
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    getSmartAttributes(drive.id)
      .then((res) => {
        if (active) setAttributes(res);
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : "Failed to load S.M.A.R.T. table.");
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [drive?.id]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return attributes.filter((a) => {
      if (severityFilter !== "all" && a.severity !== severityFilter) return false;
      if (!q) return true;
      return (
        a.name.toLowerCase().includes(q) ||
        a.description.toLowerCase().includes(q) ||
        String(a.attr_id).includes(q)
      );
    });
  }, [attributes, severityFilter, query]);

  if (stateOverride === "loading" || loading) {
    return <ScreenSkeleton rows={5} />;
  }

  if (stateOverride === "error" || error) {
    return (
      <AlertBanner
        variant="critical"
        title="S.M.A.R.T. query error"
        message={error ?? "Unable to read S.M.A.R.T. counters from the device."}
      />
    );
  }

  if (stateOverride === "empty" || !drive) {
    return (
      <div className="card-surface p-8 text-center space-y-3">
        <Wrench className="w-10 h-10 mx-auto text-[var(--color-text-muted)]" aria-hidden="true" />
        <h2 className="text-[16px] font-semibold m-0">No S.M.A.R.T. telemetry available</h2>
        <p className="text-[13px] text-[var(--color-text-muted)] m-0">
          Select a drive with supported health counters to inspect attributes.
        </p>
      </div>
    );
  }

  const flaggedCount = attributes.filter((a) => a.severity !== "ok").length;

  return (
    <div className="space-y-4">
      {flaggedCount > 0 && (
        <AlertBanner
          variant="warning"
          title={`${flaggedCount} S.M.A.R.T. counter(s) require attention`}
          message="Select any row below to inspect its raw value, hex identifier, and plain-language meaning."
        />
      )}

      <div className="card-surface p-3.5 flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant={viewMode === "summary-first" ? "primary" : "secondary"}
            onClick={() => setViewMode("summary-first")}
          >
            Key &amp; Flagged
          </Button>
          <Button
            size="sm"
            variant={viewMode === "full-raw" ? "primary" : "secondary"}
            onClick={() => setViewMode("full-raw")}
          >
            All Attributes ({attributes.length})
          </Button>

          <div className="h-5 w-px bg-[var(--color-border)] mx-1 hidden sm:block" />

          {(["all", "warn", "critical"] as const).map((sev) => (
            <Button
              key={sev}
              size="sm"
              variant={severityFilter === sev ? "secondary" : "ghost"}
              onClick={() => setSeverityFilter(sev)}
            >
              {sev === "all" ? "All Severities" : sev === "warn" ? "Warnings" : "Critical"}
            </Button>
          ))}
        </div>

        <div className="relative w-full sm:w-64">
          <label htmlFor="smart-search" className="sr-only">
            Filter S.M.A.R.T. attributes
          </label>
          <Search
            className="w-4 h-4 text-[var(--color-text-muted)] absolute left-3 top-1/2 -translate-y-1/2"
            aria-hidden="true"
          />
          <input
            id="smart-search"
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter by ID or attribute..."
            className="w-full h-9 pl-9 pr-3 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border-input)] text-[13px] text-[var(--color-text)] placeholder:text-[var(--color-text-muted)]"
          />
        </div>
      </div>

      <SmartAttributeTable
        attributes={filtered}
        usbBridgeLimited={drive.usb_bridge_limited}
        variant={viewMode}
      />
    </div>
  );
}
