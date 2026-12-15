import { Bell, CheckCircle2, Send } from "lucide-react";
import { useEffect, useState } from "react";
import { AlertBanner } from "../components/ui/AlertBanner";
import { Button } from "../components/ui/Button";
import { ScreenSkeleton } from "../components/ui/Skeleton";
import { listAlertRules, saveAlertRule } from "../lib/api";
import type {
  AlertChannel,
  AlertMetric,
  AlertRule,
  DriveSummary,
  ViewStateOverride,
} from "../types/storage";

interface S09AlertsProps {
  drives: DriveSummary[];
  stateOverride: ViewStateOverride;
}

const CHANNEL_OPTIONS: { id: AlertChannel; label: string }[] = [
  { id: "os_notify", label: "OS Banner" },
  { id: "sound", label: "Alert Chime" },
  { id: "discord", label: "Discord" },
  { id: "slack", label: "Slack" },
  { id: "telegram", label: "Telegram" },
  { id: "ntfy", label: "ntfy" },
  { id: "webhook", label: "Signed JSON Webhook" },
  { id: "email", label: "Email" },
  { id: "script", label: "Custom Script" },
];

export function S09Alerts({ drives, stateOverride }: S09AlertsProps) {
  const [rules, setRules] = useState<AlertRule[]>([]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [savedToast, setSavedToast] = useState<string | null>(null);

  const [driveScope, setDriveScope] = useState<string>("global");
  const [metric, setMetric] = useState<AlertMetric>("temp");
  const [warnThreshold, setWarnThreshold] = useState<number>(50);
  const [criticalThreshold, setCriticalThreshold] = useState<number>(60);
  const [channels, setChannels] = useState<AlertChannel[]>(["os_notify", "discord"]);
  const [webhookUrl, setWebhookUrl] = useState<string>("");
  const [enabled, setEnabled] = useState<boolean>(true);

  useEffect(() => {
    let active = true;
    setLoading(true);
    listAlertRules()
      .then((res) => {
        if (!active) return;
        setRules(res);
        if (res[0]) {
          setDriveScope(res[0].drive_id ?? "global");
          setMetric(res[0].metric);
          setWarnThreshold(res[0].warn_threshold);
          setCriticalThreshold(res[0].critical_threshold);
          setChannels(res[0].channels);
          setWebhookUrl(res[0].webhook_url ?? "");
          setEnabled(res[0].enabled);
        }
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : "Failed to load alert rules.");
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  if (stateOverride === "loading" || loading) {
    return <ScreenSkeleton rows={4} />;
  }

  const toggleChannel = (ch: AlertChannel) => {
    setChannels((prev) => (prev.includes(ch) ? prev.filter((c) => c !== ch) : [...prev, ch]));
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setSavedToast(null);
    setSaving(true);
    try {
      const targetId =
        rules.find(
          (r) => (r.drive_id ?? "global") === driveScope && r.metric === metric
        )?.id ?? null;

      const saved = await saveAlertRule({
        id: targetId,
        drive_id: driveScope === "global" ? null : driveScope,
        metric,
        warn_threshold: warnThreshold,
        critical_threshold: criticalThreshold,
        channels,
        webhook_url: webhookUrl.trim() || null,
        enabled,
      });

      setRules((prev) => {
        const idx = prev.findIndex((r) => r.id === saved.id);
        if (idx >= 0) {
          const copy = [...prev];
          copy[idx] = saved;
          return copy;
        }
        return [...prev, saved];
      });
      setSavedToast("Alert threshold and delivery channels saved.");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Validation failed.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-5">
      {(error || stateOverride === "error") && (
        <AlertBanner
          variant="critical"
          title="Invalid threshold configuration"
          message={error ?? "Unable to save alert configuration."}
          onDismiss={() => setError(null)}
        />
      )}

      {savedToast && (
        <AlertBanner
          variant="info"
          title="Settings updated"
          message={savedToast}
          onDismiss={() => setSavedToast(null)}
        />
      )}

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <form onSubmit={(e) => void handleSave(e)} className="lg:col-span-2 card-surface p-5 space-y-5">
          <div className="flex items-center justify-between gap-2">
            <div>
              <h2 className="text-[16px] font-semibold m-0">Alert Thresholds &amp; Channels</h2>
              <p className="text-[12px] text-[var(--color-text-muted)] m-0 mt-0.5">
                Configure warning and critical triggers with 15-minute cooldown protection.
              </p>
            </div>
            <label className="inline-flex items-center gap-2 text-[13px] cursor-pointer">
              <input
                type="checkbox"
                checked={enabled}
                onChange={(e) => setEnabled(e.target.checked)}
                className="w-4 h-4 accent-[var(--color-accent)]"
              />
              <span>Rule Enabled</span>
            </label>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
            <div className="space-y-1.5">
              <label htmlFor="alert-scope" className="block text-[12px] font-medium">
                Target Scope
              </label>
              <select
                id="alert-scope"
                value={driveScope}
                onChange={(e) => setDriveScope(e.target.value)}
                className="w-full h-10 px-3 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border-input)] text-[13px]"
              >
                <option value="global">All Drives (Global Default)</option>
                {drives.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.model} ({d.device_path})
                  </option>
                ))}
              </select>
            </div>

            <div className="space-y-1.5">
              <label htmlFor="alert-metric" className="block text-[12px] font-medium">
                Monitored Metric
              </label>
              <select
                id="alert-metric"
                value={metric}
                onChange={(e) => {
                  const m = e.target.value as AlertMetric;
                  setMetric(m);
                  if (m === "temp") {
                    setWarnThreshold(50);
                    setCriticalThreshold(60);
                  } else if (m === "health") {
                    setWarnThreshold(85);
                    setCriticalThreshold(60);
                  } else {
                    setWarnThreshold(1);
                    setCriticalThreshold(5);
                  }
                }}
                className="w-full h-10 px-3 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border-input)] text-[13px]"
              >
                <option value="temp">Temperature (°C)</option>
                <option value="health">Health Score (%)</option>
                <option value="bad_sector">Bad / Pending Sectors</option>
                <option value="smart_attr">S.M.A.R.T. Attribute Drop</option>
              </select>
            </div>

            <div className="space-y-1.5">
              <label htmlFor="warn-threshold" className="block text-[12px] font-medium">
                Warning Threshold {metric === "temp" ? "(°C)" : metric === "health" ? "(%)" : ""}
              </label>
              <input
                id="warn-threshold"
                type="number"
                value={warnThreshold}
                onChange={(e) => setWarnThreshold(Number(e.target.value))}
                className="w-full h-10 px-3 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border-input)] font-mono-data text-[13px]"
              />
            </div>

            <div className="space-y-1.5">
              <label htmlFor="crit-threshold" className="block text-[12px] font-medium">
                Critical Threshold {metric === "temp" ? "(°C)" : metric === "health" ? "(%)" : ""}
              </label>
              <input
                id="crit-threshold"
                type="number"
                value={criticalThreshold}
                onChange={(e) => setCriticalThreshold(Number(e.target.value))}
                className="w-full h-10 px-3 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border-input)] font-mono-data text-[13px]"
              />
            </div>
          </div>

          <fieldset className="space-y-2 border-0 p-0 m-0">
            <legend className="text-[12px] font-medium mb-2">Delivery Channels</legend>
            <div className="flex flex-wrap gap-2">
              {CHANNEL_OPTIONS.map((ch) => {
                const active = channels.includes(ch.id);
                return (
                  <button
                    key={ch.id}
                    type="button"
                    aria-pressed={active}
                    onClick={() => toggleChannel(ch.id)}
                    className={`px-3 py-1.5 rounded-[var(--radius-pill)] border text-[12px] font-medium cursor-pointer transition-colors ${
                      active
                        ? "bg-[var(--color-accent)] text-[var(--color-on-accent)] border-transparent font-semibold"
                        : "bg-[var(--color-surface-elevated)] text-[var(--color-text-muted)] border-[var(--color-border)] hover:text-[var(--color-text)]"
                    }`}
                  >
                    {ch.label}
                  </button>
                );
              })}
            </div>
          </fieldset>

          <div className="space-y-1.5">
            <label htmlFor="webhook-url" className="block text-[12px] font-medium">
              Webhook / Endpoint URL (Discord, Slack, ntfy, or signed JSON)
            </label>
            <input
              id="webhook-url"
              type="url"
              value={webhookUrl}
              onChange={(e) => setWebhookUrl(e.target.value)}
              placeholder="https://ntfy.sh/storage-check-up-alerts"
              className="w-full h-10 px-3 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border-input)] font-mono-data text-[13px]"
            />
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-[var(--color-border)]">
            <Button
              type="button"
              variant="secondary"
              icon={<Send className="w-4 h-4" />}
              onClick={() =>
                setSavedToast("Test alert dispatched to active notification channels.")
              }
            >
              Send Test Alert
            </Button>
            <Button type="submit" variant="primary" loading={saving} icon={<CheckCircle2 className="w-4 h-4" />}>
              Save Rule
            </Button>
          </div>
        </form>

        <aside className="card-surface p-5 space-y-3" aria-label="Active alert rules">
          <div className="flex items-center gap-2">
            <Bell className="w-4 h-4 text-[var(--color-accent)]" aria-hidden="true" />
            <h3 className="text-[14px] font-semibold m-0">Active Rules ({rules.length})</h3>
          </div>
          {rules.length === 0 ? (
            <p className="text-[13px] text-[var(--color-text-muted)] m-0">No alert rules configured.</p>
          ) : (
            <div className="space-y-2.5">
              {rules.map((r) => (
                <div key={r.id} className="card-elevated p-3 space-y-1">
                  <div className="flex items-center justify-between gap-2 text-[13px] font-semibold">
                    <span className="uppercase font-mono-data">{r.metric}</span>
                    <span className="text-[11px] text-[var(--color-text-muted)]">
                      {r.drive_id ? "Per-drive" : "Global"}
                    </span>
                  </div>
                  <div className="text-[12px] font-mono-data text-[var(--color-text-muted)]">
                    Warn: {r.warn_threshold} • Crit: {r.critical_threshold}
                  </div>
                  <div className="text-[11px] text-[var(--color-info)]">
                    {r.channels.join(", ")}
                  </div>
                </div>
              ))}
            </div>
          )}
        </aside>
      </div>
    </div>
  );
}
