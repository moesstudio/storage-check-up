import { Bell, Thermometer } from "lucide-react";
import { useEffect, useState } from "react";
import { AlertBanner } from "../components/ui/AlertBanner";
import { Button } from "../components/ui/Button";
import { ScreenSkeleton } from "../components/ui/Skeleton";
import { TemperatureBadge } from "../components/ui/TemperatureBadge";
import { TimeSeriesChart } from "../components/ui/TimeSeriesChart";
import { getTemperatureHistory } from "../lib/api";
import type { DriveSummary, ScreenId, TempSeries, ViewStateOverride } from "../types/storage";

interface S02TemperatureProps {
  drive: DriveSummary | null;
  stateOverride: ViewStateOverride;
  onNavigate: (s: ScreenId) => void;
}

const RANGES = ["1h", "24h", "7d", "30d"] as const;

export function S02Temperature({ drive, stateOverride, onNavigate }: S02TemperatureProps) {
  const [range, setRange] = useState<string>("24h");
  const [series, setSeries] = useState<TempSeries | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    if (!drive) {
      setSeries(null);
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    getTemperatureHistory(drive.id, range)
      .then((res) => {
        if (active) setSeries(res);
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : "Failed to load thermal history.");
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [drive?.id, range]);

  if (stateOverride === "loading" || loading) {
    return <ScreenSkeleton rows={3} />;
  }

  if (stateOverride === "error" || error) {
    return (
      <AlertBanner
        variant="critical"
        title="Thermal telemetry unavailable"
        message={error ?? "Unable to query temperature samples for this drive."}
      />
    );
  }

  if (stateOverride === "empty" || !drive || !series || !series.sensor_supported) {
    return (
      <div className="card-surface p-8 text-center space-y-3">
        <Thermometer className="w-10 h-10 mx-auto text-[var(--color-text-muted)]" aria-hidden="true" />
        <h2 className="text-[16px] font-semibold m-0">Temperature sensor not reported</h2>
        <p className="text-[13px] text-[var(--color-text-muted)] max-w-md mx-auto m-0">
          {drive?.usb_bridge_limited
            ? "This USB bridge does not forward thermal sensor frames to the operating system."
            : "This device does not expose an internal thermal sensor."}
        </p>
      </div>
    );
  }

  const isOverWarn =
    series.current_c !== null && series.current_c >= series.warn_threshold_c;
  const isOverCrit =
    series.current_c !== null && series.current_c >= series.critical_threshold_c;

  const chartPoints = series.samples.map((s) => ({
    label: new Date(s.recorded_at).toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
    }),
    primary: s.temp_c,
  }));

  return (
    <div className="space-y-5">
      {(isOverWarn || isOverCrit) && (
        <AlertBanner
          variant={isOverCrit ? "critical" : "warning"}
          title={isOverCrit ? "Thermal limit exceeded" : "Elevated drive temperature"}
          message={`Current temperature is ${series.current_c?.toFixed(1)} °C (warning limit ${series.warn_threshold_c} °C, critical limit ${series.critical_threshold_c} °C).`}
          action={
            <Button size="sm" variant="secondary" icon={<Bell className="w-3.5 h-3.5" />} onClick={() => onNavigate("S09")}>
              Adjust Thresholds
            </Button>
          }
        />
      )}

      {/* Thermal Summary */}
      <section className="grid grid-cols-2 lg:grid-cols-4 gap-3" aria-label="Temperature summary statistics">
        <div className="card-surface p-4">
          <div className="text-[12px] text-[var(--color-text-muted)]">Current</div>
          <div className="mt-1 text-[22px] font-bold font-mono-data">
            {series.current_c !== null ? `${series.current_c.toFixed(1)} °C` : "—"}
          </div>
        </div>
        <div className="card-surface p-4">
          <div className="text-[12px] text-[var(--color-text-muted)]">Session Min</div>
          <div className="mt-1 text-[22px] font-bold font-mono-data text-[var(--color-info)]">
            {series.min_c !== null ? `${series.min_c.toFixed(1)} °C` : "—"}
          </div>
        </div>
        <div className="card-surface p-4">
          <div className="text-[12px] text-[var(--color-text-muted)]">Average</div>
          <div className="mt-1 text-[22px] font-bold font-mono-data">
            {series.avg_c !== null ? `${series.avg_c.toFixed(1)} °C` : "—"}
          </div>
        </div>
        <div className="card-surface p-4">
          <div className="text-[12px] text-[var(--color-text-muted)]">Peak Max</div>
          <div className="mt-1 text-[22px] font-bold font-mono-data text-[var(--color-warning)]">
            {series.max_c !== null ? `${series.max_c.toFixed(1)} °C` : "—"}
          </div>
        </div>
      </section>

      <div className="card-surface p-4 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="text-[13px] font-semibold">Operating Range &amp; History</div>
          <div className="flex items-center gap-1" role="group" aria-label="Time range">
            {RANGES.map((r) => (
              <Button
                key={r}
                size="sm"
                variant={range === r ? "primary" : "ghost"}
                onClick={() => setRange(r)}
              >
                {r}
              </Button>
            ))}
          </div>
        </div>

        <TemperatureBadge
          variant="thermal-bar"
          tempC={series.current_c}
          minC={series.min_c}
          avgC={series.avg_c}
          maxC={series.max_c}
          warnThreshold={series.warn_threshold_c}
          criticalThreshold={series.critical_threshold_c}
        />
      </div>

      <TimeSeriesChart
        title={`Temperature Trend (${range})`}
        variant="temperature"
        points={chartPoints}
        unit="°C"
        primaryLabel="Drive Temp"
        warnThreshold={series.warn_threshold_c}
        criticalThreshold={series.critical_threshold_c}
      />
    </div>
  );
}
