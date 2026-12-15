import { AlertCircle, AlertTriangle, Info, Usb, X } from "lucide-react";
import React from "react";

export type AlertBannerVariant = "info" | "warning" | "critical" | "usb-bridge-limitation";

interface AlertBannerProps {
  variant: AlertBannerVariant;
  title?: string;
  message: string;
  action?: React.ReactNode;
  onDismiss?: () => void;
}

export function AlertBanner({
  variant,
  title,
  message,
  action,
  onDismiss,
}: AlertBannerProps) {
  const isCritical = variant === "critical";
  const borderAccent =
    variant === "critical"
      ? "border-l-[var(--color-danger)]"
      : variant === "warning"
        ? "border-l-[var(--color-warning)]"
        : "border-l-[var(--color-info)]";

  const Icon =
    variant === "critical"
      ? AlertCircle
      : variant === "warning"
        ? AlertTriangle
        : variant === "usb-bridge-limitation"
          ? Usb
          : Info;

  const iconColor =
    variant === "critical"
      ? "text-[var(--color-danger)]"
      : variant === "warning"
        ? "text-[var(--color-warning)]"
        : "text-[var(--color-info)]";

  return (
    <div
      role={isCritical ? "alert" : "status"}
      className={`card-elevated border-l-4 ${borderAccent} px-4 py-3 flex flex-wrap items-center justify-between gap-3`}
    >
      <div className="flex items-start gap-3 min-w-0 flex-1">
        <Icon className={`w-5 h-5 mt-0.5 shrink-0 ${iconColor}`} aria-hidden="true" />
        <div className="min-w-0">
          {title && <div className="text-[13px] font-semibold text-[var(--color-text)]">{title}</div>}
          <p className="text-[13px] text-[var(--color-text-muted)] m-0">{message}</p>
        </div>
      </div>
      <div className="flex items-center gap-2 shrink-0">
        {action}
        {onDismiss && (
          <button
            type="button"
            onClick={onDismiss}
            aria-label="Dismiss notification"
            className="p-1.5 rounded-[var(--radius-sm)] text-[var(--color-text-muted)] hover:text-[var(--color-text)] hover:bg-[var(--color-surface)] cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        )}
      </div>
    </div>
  );
}
