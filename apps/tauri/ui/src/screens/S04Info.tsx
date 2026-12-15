import { Copy, Eye, EyeOff, HardDrive, Info } from "lucide-react";
import { useEffect, useState } from "react";
import { AlertBanner } from "../components/ui/AlertBanner";
import { Button } from "../components/ui/Button";
import { ScreenSkeleton } from "../components/ui/Skeleton";
import { formatBytes, getDriveInfo, maskSerial } from "../lib/api";
import type { DriveHardwareInfo, DriveSummary, ViewStateOverride } from "../types/storage";

interface S04InfoProps {
  drive: DriveSummary | null;
  stateOverride: ViewStateOverride;
}

export function S04Info({ drive, stateOverride }: S04InfoProps) {
  const [info, setInfo] = useState<DriveHardwareInfo | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [revealSerial, setRevealSerial] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let active = true;
    if (!drive) {
      setInfo(null);
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    getDriveInfo(drive.id)
      .then((res) => {
        if (active) setInfo(res);
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : "Unable to read drive hardware info.");
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [drive?.id]);

  if (stateOverride === "loading" || loading) {
    return <ScreenSkeleton rows={4} />;
  }

  if (stateOverride === "error" || error) {
    return (
      <AlertBanner
        variant="critical"
        title="Hardware descriptor error"
        message={error ?? "Failed to inspect device controller properties."}
      />
    );
  }

  if (stateOverride === "empty" || !drive || !info) {
    return (
      <div className="card-surface p-8 text-center space-y-3">
        <Info className="w-10 h-10 mx-auto text-[var(--color-text-muted)]" aria-hidden="true" />
        <h2 className="text-[16px] font-semibold m-0">No hardware information selected</h2>
        <p className="text-[13px] text-[var(--color-text-muted)] m-0">
          Select a physical drive from the sidebar to view bus specifications and partitions.
        </p>
      </div>
    );
  }

  const shownSerial = revealSerial ? info.serial || "Unavailable" : maskSerial(info.serial);

  const copySerial = () => {
    if (!info.serial) return;
    navigator.clipboard?.writeText(info.serial).catch(() => {});
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div className="space-y-5">
      {info.usb_bridge_chip && (
        <AlertBanner
          variant={info.smart_supported ? "info" : "usb-bridge-limitation"}
          title="Controller bridge detected"
          message={`Connected via ${info.usb_bridge_chip}. ${
            info.smart_supported
              ? "Pass-through is active for S.M.A.R.T. metrics."
              : "Some low-level firmware fields are hidden behind the enclosure controller."
          }`}
        />
      )}

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* Identity Group */}
        <section className="card-surface p-5 space-y-3" aria-label="Device identity">
          <h2 className="text-[14px] font-semibold text-[var(--color-text)] m-0">Device Identity</h2>
          <dl className="divide-y divide-[var(--color-border)] text-[13px] m-0">
            <div className="py-2.5 flex items-start justify-between gap-4">
              <dt className="text-[var(--color-text-muted)] shrink-0">Model</dt>
              <dd className="m-0 font-medium text-right break-words">{info.model}</dd>
            </div>
            <div className="py-2.5 flex items-center justify-between gap-2">
              <dt className="text-[var(--color-text-muted)] shrink-0">Serial Number</dt>
              <dd className="m-0 flex items-center gap-1.5 font-mono-data">
                <span>{shownSerial}</span>
                <button
                  type="button"
                  onClick={() => setRevealSerial((s) => !s)}
                  aria-label={revealSerial ? "Hide serial number" : "Reveal serial number"}
                  className="p-1 rounded-[var(--radius-sm)] text-[var(--color-text-muted)] hover:text-[var(--color-text)] cursor-pointer"
                >
                  {revealSerial ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                </button>
                <Button size="sm" variant="ghost" icon={<Copy className="w-3.5 h-3.5" />} onClick={copySerial}>
                  {copied ? "Copied" : "Copy"}
                </Button>
              </dd>
            </div>
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[var(--color-text-muted)]">Firmware Revision</dt>
              <dd className="m-0 font-mono-data">{info.firmware || "Unavailable"}</dd>
            </div>
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[var(--color-text-muted)]">Form Factor</dt>
              <dd className="m-0">{info.form_factor}</dd>
            </div>
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[var(--color-text-muted)]">Device Path</dt>
              <dd className="m-0 font-mono-data">{drive.device_path}</dd>
            </div>
          </dl>
        </section>

        {/* Bus & Capabilities Group */}
        <section className="card-surface p-5 space-y-3" aria-label="Interface and capabilities">
          <h2 className="text-[14px] font-semibold text-[var(--color-text)] m-0">
            Interface &amp; Capabilities
          </h2>
          <dl className="divide-y divide-[var(--color-border)] text-[13px] m-0">
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[var(--color-text-muted)]">Interface</dt>
              <dd className="m-0 font-mono-data">{info.interface}</dd>
            </div>
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[var(--color-text-muted)]">Transfer Mode</dt>
              <dd className="m-0 text-right">{info.transport_mode}</dd>
            </div>
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[var(--color-text-muted)]">Controller</dt>
              <dd className="m-0 text-right">{info.bus_detail}</dd>
            </div>
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[var(--color-text-muted)]">Capacity / Sector Size</dt>
              <dd className="m-0 font-mono-data">
                {formatBytes(info.capacity_bytes)} ({info.sector_size_bytes} B)
              </dd>
            </div>
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[var(--color-text-muted)]">TRIM / S.M.A.R.T.</dt>
              <dd className="m-0 font-mono-data">
                TRIM: {info.trim_supported ? "Supported" : "No"} • S.M.A.R.T.:{" "}
                {info.smart_supported ? "Supported" : "Blocked"}
              </dd>
            </div>
          </dl>
        </section>
      </div>

      {/* Partitions */}
      <section className="card-surface overflow-hidden" aria-label="Partition layout">
        <div className="px-5 py-3.5 border-b border-[var(--color-border)] flex items-center justify-between">
          <h2 className="text-[14px] font-semibold m-0 flex items-center gap-2">
            <HardDrive className="w-4 h-4 text-[var(--color-accent)]" aria-hidden="true" />
            <span>Partition &amp; Volume Layout ({info.partitions.length})</span>
          </h2>
        </div>

        {info.partitions.length === 0 ? (
          <div className="p-6 text-center text-[13px] text-[var(--color-text-muted)]">
            No mounted partitions reported on this drive.
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse text-[13px]">
              <thead className="bg-[var(--color-surface-elevated)] text-[12px] text-[var(--color-text-muted)] border-b border-[var(--color-border)]">
                <tr>
                  <th scope="col" className="py-2.5 px-4">Volume Name</th>
                  <th scope="col" className="py-2.5 px-4">Device Node</th>
                  <th scope="col" className="py-2.5 px-4">Filesystem</th>
                  <th scope="col" className="py-2.5 px-4">Mount Point</th>
                  <th scope="col" className="py-2.5 px-4">Size</th>
                </tr>
              </thead>
              <tbody>
                {info.partitions.map((p) => (
                  <tr key={p.device_node} className="border-t border-[var(--color-border)]">
                    <td className="py-2.5 px-4 font-medium">{p.name}</td>
                    <td className="py-2.5 px-4 font-mono-data text-[var(--color-text-muted)]">
                      {p.device_node}
                    </td>
                    <td className="py-2.5 px-4 font-mono-data">{p.filesystem}</td>
                    <td className="py-2.5 px-4 font-mono-data text-[var(--color-text-muted)]">
                      {p.mount_point ?? "Unmounted"}
                    </td>
                    <td className="py-2.5 px-4 font-mono-data">{formatBytes(p.size_bytes)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}
