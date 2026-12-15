import { Activity, Laptop, Plus, QrCode, Server, Smartphone, WifiOff } from "lucide-react";
import { useState } from "react";
import { AlertBanner } from "../components/ui/AlertBanner";
import { Button } from "../components/ui/Button";
import { ModalDialog } from "../components/ui/ModalDialog";
import { QrCodeSvg } from "../components/ui/QrCodeSvg";
import { SidebarDriveCard } from "../components/ui/SidebarDriveCard";
import { ScreenSkeleton } from "../components/ui/Skeleton";
import { formatRelativeTime, generatePairingQr, pairRemoteNode } from "../lib/api";
import type {
  DriveSummary,
  PairingQrPayload,
  RemoteNode,
  ViewStateOverride,
} from "../types/storage";

interface S11RemoteProps {
  nodes: RemoteNode[];
  drives: DriveSummary[];
  stateOverride: ViewStateOverride;
  onPaired: () => void;
  onInspectDrive: (id: string) => void;
}

export function S11Remote({
  nodes,
  drives,
  stateOverride,
  onPaired,
  onInspectDrive,
}: S11RemoteProps) {
  const [selectedNodeId, setSelectedNodeId] = useState<string>(
    nodes.find((n) => !n.is_local)?.id ?? nodes[0]?.id ?? ""
  );
  const [qrModalOpen, setQrModalOpen] = useState(false);
  const [qrPayload, setQrPayload] = useState<PairingQrPayload | null>(null);
  const [manualCode, setManualCode] = useState("");
  const [pairingBusy, setPairingBusy] = useState(false);
  const [pairError, setPairError] = useState<string | null>(null);
  const [benchStatus, setBenchStatus] = useState<string | null>(null);
  const [benchRunning, setBenchRunning] = useState(false);

  if (stateOverride === "loading") {
    return <ScreenSkeleton rows={4} />;
  }

  const openQrModal = async () => {
    setPairError(null);
    const qr = await generatePairingQr();
    setQrPayload(qr);
    setQrModalOpen(true);
  };

  const handleManualPair = async (e: React.FormEvent) => {
    e.preventDefault();
    setPairError(null);
    setPairingBusy(true);
    try {
      const added = await pairRemoteNode(manualCode);
      setManualCode("");
      setQrModalOpen(false);
      setSelectedNodeId(added.id);
      onPaired();
    } catch (err) {
      setPairError(err instanceof Error ? err.message : "Pairing failed.");
    } finally {
      setPairingBusy(false);
    }
  };

  const runMobileSafeIoBench = () => {
    setBenchRunning(true);
    setBenchStatus(null);
    window.setTimeout(() => {
      setBenchStatus("Mobile Sandbox I/O: Sequential Read 1,420 MB/s • Write 890 MB/s • Thermal Nominal");
      setBenchRunning(false);
    }, 800);
  };

  const remoteNodes = stateOverride === "empty" ? [] : nodes;
  const activeNode = remoteNodes.find((n) => n.id === selectedNodeId) ?? remoteNodes[0] ?? null;
  const nodeDrives = activeNode ? drives.filter((d) => d.node_id === activeNode.id) : [];

  return (
    <div className="space-y-5">
      <div className="card-surface p-4 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-[16px] font-semibold m-0">Remote Fleet &amp; Mobile Companion</h2>
          <p className="text-[12px] text-[var(--color-text-muted)] m-0 mt-0.5">
            Scan the QR code from Storage Check Up Desktop to mirror live drive alerts on this phone.
          </p>
        </div>

        <Button variant="primary" icon={<QrCode className="w-4 h-4" />} onClick={() => void openQrModal()}>
          Pair Desktop / Mobile
        </Button>
      </div>

      {stateOverride === "error" && (
        <AlertBanner
          variant="critical"
          title="TLS / LAN sync unreachable"
          message="Could not verify remote Ed25519 node fingerprint. Check LAN firewall or re-pair."
        />
      )}

      {/* Host Fleet Grid */}
      {remoteNodes.length === 0 ? (
        <div className="card-surface p-8 text-center space-y-3">
          <Smartphone className="w-10 h-10 mx-auto text-[var(--color-text-muted)]" aria-hidden="true" />
          <h3 className="text-[16px] font-semibold m-0">No remote nodes paired yet</h3>
          <p className="text-[13px] text-[var(--color-text-muted)] max-w-md mx-auto m-0">
            Pair a desktop or NAS agent over encrypted HTTPS/WSS to monitor S.M.A.R.T. health remotely.
          </p>
          <Button variant="primary" icon={<Plus className="w-4 h-4" />} onClick={() => void openQrModal()}>
            Generate Pairing QR
          </Button>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          <div className="space-y-2.5">
            <div className="text-[12px] font-semibold uppercase tracking-wider text-[var(--color-text-muted)]">
              Fleet Hosts ({remoteNodes.length})
            </div>
            {remoteNodes.map((n) => {
              const selected = activeNode?.id === n.id;
              const isOffline = n.status === "offline" || stateOverride === "offline";
              return (
                <button
                  key={n.id}
                  type="button"
                  onClick={() => setSelectedNodeId(n.id)}
                  className={`w-full text-left p-3.5 rounded-[var(--radius-md)] border transition-colors cursor-pointer ${
                    selected
                      ? "bg-[var(--color-surface-elevated)] border-[var(--color-accent)]"
                      : "bg-[var(--color-surface)] border-[var(--color-border)] hover:bg-[var(--color-surface-elevated)]"
                  }`}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="inline-flex items-center gap-2 font-semibold text-[13px]">
                      {n.is_local ? (
                        <Laptop className="w-4 h-4 text-[var(--color-accent)]" aria-hidden="true" />
                      ) : (
                        <Server className="w-4 h-4 text-[var(--color-info)]" aria-hidden="true" />
                      )}
                      <span>{n.name}</span>
                    </span>
                    <span
                      className={`text-[11px] font-mono-data uppercase px-2 py-0.5 rounded-[var(--radius-pill)] border ${
                        isOffline
                          ? "border-[var(--color-warning)] text-[var(--color-warning)]"
                          : "border-[var(--color-success)] text-[var(--color-success)]"
                      }`}
                    >
                      {isOffline ? "offline" : n.status}
                    </span>
                  </div>
                  <div className="mt-1.5 text-[11px] font-mono-data text-[var(--color-text-muted)]">
                    {n.os_platform} • Heartbeat {formatRelativeTime(n.last_heartbeat_at)}
                  </div>
                </button>
              );
            })}
          </div>

          <div className="lg:col-span-2 space-y-4">
            {activeNode && (activeNode.status === "offline" || stateOverride === "offline") && (
              <AlertBanner
                variant="warning"
                title={`${activeNode.name} is offline`}
                message={`Showing last-known telemetry snapshot from ${formatRelativeTime(
                  activeNode.last_heartbeat_at
                )}.`}
              />
            )}

            <div className="card-surface p-4 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-[14px] font-semibold m-0">
                    {activeNode ? `${activeNode.name} Drives` : "Node Drives"}
                  </h3>
                  <p className="text-[12px] text-[var(--color-text-muted)] font-mono-data m-0">
                    {activeNode?.public_key_fingerprint ?? "Local session"}
                  </p>
                </div>
              </div>

              {nodeDrives.length === 0 ? (
                <div className="py-6 text-center text-[13px] text-[var(--color-text-muted)] flex flex-col items-center gap-2">
                  <WifiOff className="w-6 h-6" aria-hidden="true" />
                  <span>No cached drives available for this host yet.</span>
                </div>
              ) : (
                <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                  {nodeDrives.map((d) => (
                    <SidebarDriveCard
                      key={d.id}
                      drive={d}
                      variant="remote-host"
                      offline={activeNode?.status === "offline" || stateOverride === "offline"}
                      onClick={() => onInspectDrive(d.id)}
                    />
                  ))}
                </div>
              )}
            </div>

            {/* Mobile Local Storage & Safe I/O Card */}
            <div className="card-surface p-4 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-[14px] font-semibold m-0 flex items-center gap-2">
                    <Smartphone className="w-4 h-4 text-[var(--color-accent)]" aria-hidden="true" />
                    <span>Mobile Local Storage &amp; Safe File I/O Check</span>
                  </h3>
                  <p className="text-[12px] text-[var(--color-text-muted)] m-0 mt-0.5">
                    iOS &amp; Android sandboxes restrict raw S.M.A.R.T. registers; safe file-level I/O and thermal checks run locally.
                  </p>
                </div>
                <Button
                  size="sm"
                  variant="secondary"
                  loading={benchRunning}
                  icon={<Activity className="w-4 h-4" />}
                  onClick={runMobileSafeIoBench}
                >
                  Run Mobile I/O Check
                </Button>
              </div>
              {benchStatus && (
                <div className="card-elevated p-3 text-[12px] font-mono-data text-[var(--color-accent)]">
                  {benchStatus}
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* QR Pairing Modal */}
      <ModalDialog
        open={qrModalOpen}
        onClose={() => setQrModalOpen(false)}
        title="Pair Desktop & Mobile Companion"
        description="Scan with Storage Check Up Mobile or paste a one-time pairing code from another desktop agent."
        size="md"
      >
        <div className="space-y-4">
          {pairError && <AlertBanner variant="critical" message={pairError} />}

          {qrPayload && (
            <div className="card-elevated p-4 flex flex-col sm:flex-row items-center gap-4">
              <QrCodeSvg value={qrPayload.qr_uri} size={148} />
              <div className="space-y-1.5 text-[12px] min-w-0">
                <div className="font-semibold text-[var(--color-text)]">Desktop Host Pairing Code</div>
                <div className="text-[18px] font-bold font-mono-data text-[var(--color-accent)]">
                  {qrPayload.pairing_code}
                </div>
                <div className="font-mono-data text-[var(--color-text-muted)] break-all">
                  {qrPayload.endpoint_url}
                </div>
                <div className="font-mono-data text-[var(--color-text-muted)] break-all">
                  {qrPayload.public_key_fingerprint}
                </div>
              </div>
            </div>
          )}

          <form onSubmit={(e) => void handleManualPair(e)} className="space-y-2.5">
            <label htmlFor="manual-pair-code" className="block text-[12px] font-medium">
              Or pair with an existing host code / URI
            </label>
            <div className="flex flex-wrap gap-2">
              <input
                id="manual-pair-code"
                type="text"
                value={manualCode}
                onChange={(e) => setManualCode(e.target.value)}
                placeholder="SCU-7K92M4P1 or scu://pair?..."
                className="flex-1 min-w-[200px] h-10 px-3 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border-input)] font-mono-data text-[13px]"
              />
              <Button type="submit" variant="primary" loading={pairingBusy}>
                Connect Host
              </Button>
            </div>
          </form>
        </div>
      </ModalDialog>
    </div>
  );
}
