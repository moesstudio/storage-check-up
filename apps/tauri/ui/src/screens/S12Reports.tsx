import { Download, EyeOff, FileCheck2, FileText } from "lucide-react";
import { useEffect, useState } from "react";
import { AlertBanner } from "../components/ui/AlertBanner";
import { Button } from "../components/ui/Button";
import { ScreenSkeleton } from "../components/ui/Skeleton";
import { exportReport } from "../lib/api";
import type {
  DriveSummary,
  ExportResult,
  ReportFormat,
  ViewStateOverride,
} from "../types/storage";

interface S12ReportsProps {
  drives: DriveSummary[];
  selectedDriveId: string | null;
  stateOverride: ViewStateOverride;
}

const FORMATS: { id: ReportFormat; label: string; ext: string }[] = [
  { id: "html", label: "HTML Report", ext: "html" },
  { id: "json", label: "JSON Bundle", ext: "json" },
  { id: "csv", label: "CSV Table", ext: "csv" },
  { id: "txt", label: "Plain Text", ext: "txt" },
];

export function S12Reports({
  drives,
  selectedDriveId,
  stateOverride,
}: S12ReportsProps) {
  const [format, setFormat] = useState<ReportFormat>("html");
  const [scope, setScope] = useState<"all" | "selected">("all");
  const [maskSerials, setMaskSerials] = useState<boolean>(true);
  const [destPath, setDestPath] = useState<string>("");
  const [preview, setPreview] = useState<ExportResult | null>(null);
  const [generating, setGenerating] = useState<boolean>(false);
  const [exportedMsg, setExportedMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    setGenerating(true);
    setError(null);
    exportReport({
      drive_id: scope === "selected" ? selectedDriveId : null,
      format,
      mask_serials: maskSerials,
      dest_path: "",
    })
      .then((res) => {
        if (active) setPreview(res);
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : "Failed to generate preview.");
      })
      .finally(() => {
        if (active) setGenerating(false);
      });
    return () => {
      active = false;
    };
  }, [format, scope, maskSerials, selectedDriveId]);

  if (stateOverride === "loading") {
    return <ScreenSkeleton rows={4} />;
  }

  if (stateOverride === "empty" || drives.length === 0) {
    return (
      <div className="card-surface p-8 text-center space-y-3">
        <FileText className="w-10 h-10 mx-auto text-[var(--color-text-muted)]" aria-hidden="true" />
        <h2 className="text-[16px] font-semibold m-0">No drives available to export</h2>
        <p className="text-[13px] text-[var(--color-text-muted)] m-0">
          Attach a local drive or pair a remote host before generating a diagnostic report.
        </p>
      </div>
    );
  }

  const handleExport = async () => {
    setError(null);
    setExportedMsg(null);
    setGenerating(true);
    try {
      const ext = FORMATS.find((f) => f.id === format)?.ext ?? "txt";
      const fileName = `storage-check-up-report.${ext}`;
      const res = await exportReport({
        drive_id: scope === "selected" ? selectedDriveId : null,
        format,
        mask_serials: maskSerials,
        dest_path: destPath.trim(),
      });
      setPreview(res);

      // Offer immediate file download in web/browser preview mode
      if (!destPath.trim() && typeof Blob !== "undefined") {
        const mime =
          format === "html"
            ? "text/html"
            : format === "json"
              ? "application/json"
              : format === "csv"
                ? "text/csv"
                : "text/plain";
        const blob = new Blob([res.preview], { type: mime });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = fileName;
        a.click();
        URL.revokeObjectURL(url);
      }

      setExportedMsg(
        maskSerials
          ? "Diagnostic report saved. Serial numbers masked for safe sharing."
          : "Diagnostic report saved with full unmasked serial numbers."
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not write diagnostic report to disk.");
    } finally {
      setGenerating(false);
    }
  };

  return (
    <div className="space-y-5">
      {(error || stateOverride === "error") && (
        <AlertBanner
          variant="critical"
          title="Export write error"
          message={error ?? "Target path is not writable. Choose another folder or clear the custom path."}
          onDismiss={() => setError(null)}
        />
      )}

      {exportedMsg && (
        <AlertBanner
          variant="info"
          title="Export complete"
          message={exportedMsg}
          onDismiss={() => setExportedMsg(null)}
        />
      )}

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <section className="card-surface p-5 space-y-5" aria-label="Report export settings">
          <div>
            <h2 className="text-[16px] font-semibold m-0">Diagnostic Report Export</h2>
            <p className="text-[12px] text-[var(--color-text-muted)] m-0 mt-0.5">
              Shareable snapshot for IT support, homelab backups, or warranty claims.
            </p>
          </div>

          <fieldset className="space-y-2 border-0 p-0 m-0">
            <legend className="text-[12px] font-medium mb-2">Export Format</legend>
            <div className="grid grid-cols-2 gap-2">
              {FORMATS.map((f) => {
                const active = format === f.id;
                return (
                  <button
                    key={f.id}
                    type="button"
                    aria-pressed={active}
                    onClick={() => setFormat(f.id)}
                    className={`px-3 py-2.5 rounded-[var(--radius-sm)] border text-[13px] font-medium cursor-pointer text-left ${
                      active
                        ? "bg-[var(--color-surface-elevated)] border-[var(--color-accent)] text-[var(--color-accent)]"
                        : "bg-[var(--color-surface-elevated)]/40 border-[var(--color-border)] text-[var(--color-text)]"
                    }`}
                  >
                    {f.label}
                  </button>
                );
              })}
            </div>
          </fieldset>

          <div className="space-y-1.5">
            <label htmlFor="report-scope" className="block text-[12px] font-medium">
              Drive Scope
            </label>
            <select
              id="report-scope"
              value={scope}
              onChange={(e) => setScope(e.target.value as "all" | "selected")}
              className="w-full h-10 px-3 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border-input)] text-[13px]"
            >
              <option value="all">All Monitored Drives ({drives.length})</option>
              <option value="selected">Selected Drive Only</option>
            </select>
          </div>

          <label className="flex items-start gap-2.5 card-elevated p-3 cursor-pointer">
            <input
              type="checkbox"
              checked={maskSerials}
              onChange={(e) => setMaskSerials(e.target.checked)}
              className="mt-0.5 w-4 h-4 accent-[var(--color-accent)]"
            />
            <div className="text-[12px]">
              <div className="font-semibold text-[var(--color-text)] flex items-center gap-1.5">
                <EyeOff className="w-3.5 h-3.5 text-[var(--color-accent)]" aria-hidden="true" />
                <span>Mask serial numbers</span>
              </div>
              <div className="text-[var(--color-text-muted)] mt-0.5">
                Redacts serials to ****XXXX before saving for public sharing.
              </div>
            </div>
          </label>

          <div className="space-y-1.5">
            <label htmlFor="report-dest" className="block text-[12px] font-medium">
              Destination Path (optional on desktop; blank downloads directly)
            </label>
            <input
              id="report-dest"
              type="text"
              value={destPath}
              onChange={(e) => setDestPath(e.target.value)}
              placeholder="/Users/you/Desktop/drive-report.html"
              className="w-full h-10 px-3 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border-input)] font-mono-data text-[12px]"
            />
          </div>

          <Button
            variant="primary"
            size="lg"
            loading={generating}
            icon={<Download className="w-4 h-4" />}
            className="w-full"
            onClick={() => void handleExport()}
          >
            Save Diagnostic Report
          </Button>
        </section>

        <section className="lg:col-span-2 card-surface p-5 space-y-3 flex flex-col" aria-label="Report preview">
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-[14px] font-semibold m-0 flex items-center gap-2">
              <FileCheck2 className="w-4 h-4 text-[var(--color-accent)]" aria-hidden="true" />
              <span>Output Preview ({format.toUpperCase()})</span>
            </h3>
            {preview && (
              <span className="font-mono-data text-[12px] text-[var(--color-text-muted)]">
                {preview.bytes_written.toLocaleString()} bytes •{" "}
                {preview.serials_masked ? "Serials Masked" : "Serials Visible"}
              </span>
            )}
          </div>

          <pre className="flex-1 min-h-[320px] max-h-[480px] overflow-auto p-4 rounded-[var(--radius-md)] bg-[var(--color-bg)] border border-[var(--color-border)] font-mono-data text-[12px] text-[var(--color-text)] whitespace-pre-wrap break-words m-0">
            {preview?.preview ?? "Generating preview..."}
          </pre>
        </section>
      </div>
    </div>
  );
}
