import { CheckCheck, FileDown, ScrollText, Search } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { AlertBanner } from "../components/ui/AlertBanner";
import { Button } from "../components/ui/Button";
import { ScreenSkeleton } from "../components/ui/Skeleton";
import { formatRelativeTime, listLogEvents } from "../lib/api";
import type { DriveSummary, LogEvent, LogSeverity, ViewStateOverride } from "../types/storage";

interface S05LogProps {
  drives: DriveSummary[];
  selectedDriveId: string | null;
  stateOverride: ViewStateOverride;
  onAck: (ids: string[]) => Promise<void>;
  onExport: () => void;
}

export function S05Log({
  drives,
  selectedDriveId,
  stateOverride,
  onAck,
  onExport,
}: S05LogProps) {
  const [logs, setLogs] = useState<LogEvent[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [severityFilter, setSeverityFilter] = useState<"all" | LogSeverity>("all");
  const [scope, setScope] = useState<"all" | "selected">("all");
  const [query, setQuery] = useState("");
  const [acking, setAcking] = useState(false);

  const loadLogs = async () => {
    setLoading(true);
    setError(null);
    try {
      const items = await listLogEvents(
        null,
        scope === "selected" ? selectedDriveId : null,
        severityFilter === "all" ? null : severityFilter
      );
      setLogs(items);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load log events.");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadLogs();
  }, [scope, severityFilter, selectedDriveId]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return logs;
    return logs.filter(
      (l) =>
        l.message.toLowerCase().includes(q) ||
        l.code.toLowerCase().includes(q) ||
        (l.drive_model ?? "").toLowerCase().includes(q)
    );
  }, [logs, query]);

  if (stateOverride === "loading" || loading) {
    return <ScreenSkeleton rows={5} />;
  }

  if (stateOverride === "error" || error) {
    return (
      <AlertBanner
        variant="critical"
        title="Unable to read event log"
        message={error ?? "SQLite log query failed."}
      />
    );
  }

  const unackedIds = filtered.filter((l) => !l.acknowledged).map((l) => l.id);

  const handleAck = async (ids: string[]) => {
    if (ids.length === 0) return;
    setAcking(true);
    try {
      await onAck(ids);
      await loadLogs();
    } finally {
      setAcking(false);
    }
  };

  const sevPill = (sev: LogSeverity) => {
    if (sev === "critical") return "border-[var(--color-danger)] text-[var(--color-danger)]";
    if (sev === "warn") return "border-[var(--color-warning)] text-[var(--color-warning)]";
    return "border-[var(--color-info)] text-[var(--color-info)]";
  };

  return (
    <div className="space-y-4">
      <div className="card-surface p-3.5 flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant={scope === "all" ? "primary" : "secondary"}
            onClick={() => setScope("all")}
          >
            All Drives ({drives.length})
          </Button>
          <Button
            size="sm"
            variant={scope === "selected" ? "primary" : "secondary"}
            onClick={() => setScope("selected")}
          >
            Selected Drive
          </Button>

          <div className="h-5 w-px bg-[var(--color-border)] mx-1 hidden sm:block" />

          {(["all", "critical", "warn", "info"] as const).map((s) => (
            <Button
              key={s}
              size="sm"
              variant={severityFilter === s ? "secondary" : "ghost"}
              onClick={() => setSeverityFilter(s)}
            >
              {s === "all" ? "All" : s === "warn" ? "Warnings" : s === "critical" ? "Critical" : "Info"}
            </Button>
          ))}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="relative w-56">
            <label htmlFor="log-search" className="sr-only">
              Search event messages
            </label>
            <Search
              className="w-4 h-4 text-[var(--color-text-muted)] absolute left-3 top-1/2 -translate-y-1/2"
              aria-hidden="true"
            />
            <input
              id="log-search"
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search code or message..."
              className="w-full h-9 pl-9 pr-3 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border-input)] text-[13px] text-[var(--color-text)] placeholder:text-[var(--color-text-muted)]"
            />
          </div>
          <Button
            size="sm"
            variant="secondary"
            icon={<CheckCheck className="w-4 h-4" />}
            disabled={unackedIds.length === 0}
            loading={acking}
            onClick={() => void handleAck(unackedIds)}
          >
            Acknowledge All ({unackedIds.length})
          </Button>
          <Button size="sm" variant="ghost" icon={<FileDown className="w-4 h-4" />} onClick={onExport}>
            Export
          </Button>
        </div>
      </div>

      {stateOverride === "empty" || filtered.length === 0 ? (
        <div className="card-surface p-8 text-center space-y-3">
          <ScrollText className="w-10 h-10 mx-auto text-[var(--color-text-muted)]" aria-hidden="true" />
          <h2 className="text-[16px] font-semibold m-0">No events recorded</h2>
          <p className="text-[13px] text-[var(--color-text-muted)] m-0">
            No warnings, health deductions, or thermal threshold breaches match your filters.
          </p>
        </div>
      ) : (
        <div className="card-surface overflow-hidden">
          <div className="hidden md:block overflow-x-auto">
            <table className="w-full text-left border-collapse text-[13px]">
              <thead className="bg-[var(--color-surface-elevated)] text-[12px] text-[var(--color-text-muted)] border-b border-[var(--color-border)]">
                <tr>
                  <th scope="col" className="py-2.5 px-4">Time</th>
                  <th scope="col" className="py-2.5 px-4">Severity</th>
                  <th scope="col" className="py-2.5 px-4">Drive</th>
                  <th scope="col" className="py-2.5 px-4">Event</th>
                  <th scope="col" className="py-2.5 px-4 text-right">Action</th>
                </tr>
              </thead>
              <tbody>
                {filtered.map((evt) => (
                  <tr key={evt.id} className="border-t border-[var(--color-border)] hover:bg-[var(--color-surface-elevated)]">
                    <td className="py-3 px-4 font-mono-data text-[12px] text-[var(--color-text-muted)] whitespace-nowrap">
                      {formatRelativeTime(evt.occurred_at)}
                    </td>
                    <td className="py-3 px-4">
                      <span
                        className={`inline-block px-2.5 py-0.5 rounded-[var(--radius-pill)] border text-[11px] font-semibold uppercase ${sevPill(
                          evt.severity
                        )}`}
                      >
                        {evt.severity}
                      </span>
                    </td>
                    <td className="py-3 px-4 font-medium max-w-[200px] truncate">
                      {evt.drive_model ?? "System"}
                    </td>
                    <td className="py-3 px-4">
                      <div className="font-mono-data text-[11px] text-[var(--color-text-muted)]">{evt.code}</div>
                      <div className="text-[var(--color-text)]">{evt.message}</div>
                    </td>
                    <td className="py-3 px-4 text-right">
                      {evt.acknowledged ? (
                        <span className="text-[12px] text-[var(--color-text-muted)]">Acknowledged</span>
                      ) : (
                        <Button size="sm" variant="ghost" onClick={() => void handleAck([evt.id])}>
                          Acknowledge
                        </Button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="md:hidden divide-y divide-[var(--color-border)]">
            {filtered.map((evt) => (
              <div key={evt.id} className="p-4 space-y-2">
                <div className="flex items-center justify-between gap-2">
                  <span
                    className={`px-2 py-0.5 rounded-[var(--radius-pill)] border text-[11px] font-semibold uppercase ${sevPill(
                      evt.severity
                    )}`}
                  >
                    {evt.severity}
                  </span>
                  <span className="font-mono-data text-[11px] text-[var(--color-text-muted)]">
                    {formatRelativeTime(evt.occurred_at)}
                  </span>
                </div>
                <div className="text-[13px] font-semibold">{evt.drive_model ?? "System"}</div>
                <p className="text-[13px] text-[var(--color-text-muted)] m-0">{evt.message}</p>
                {!evt.acknowledged && (
                  <Button size="sm" variant="secondary" onClick={() => void handleAck([evt.id])}>
                    Acknowledge
                  </Button>
                )}
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
