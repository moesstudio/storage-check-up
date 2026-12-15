import { X } from "lucide-react";
import React, { useEffect, useId, useRef } from "react";

interface ModalDialogProps {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  size?: "sm" | "md";
  preventEscapeClose?: boolean;
  children: React.ReactNode;
  footer?: React.ReactNode;
}

export function ModalDialog({
  open,
  onClose,
  title,
  description,
  size = "md",
  preventEscapeClose = false,
  children,
  footer,
}: ModalDialogProps) {
  const titleId = useId();
  const descId = useId();
  const panelRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !preventEscapeClose) {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose, preventEscapeClose]);

  if (!open) return null;

  const widthClass = size === "sm" ? "max-w-[420px]" : "max-w-[560px]";

  return (
    <div
      className="fixed inset-0 z-50 flex items-end md:items-center justify-center p-0 md:p-4"
      style={{ backgroundColor: "var(--color-backdrop)" }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !preventEscapeClose) onClose();
      }}
    >
      <div
        ref={panelRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={description ? descId : undefined}
        className={`w-full ${widthClass} bg-[var(--color-surface)] border border-[var(--color-border)] rounded-t-[var(--radius-lg)] md:rounded-[var(--radius-lg)] shadow-[var(--shadow-pop)] p-5 space-y-4 max-h-[90vh] overflow-y-auto`}
      >
        <div className="flex items-start justify-between gap-3">
          <div>
            <h2 id={titleId} className="text-[16px] font-semibold text-[var(--color-text)] m-0">
              {title}
            </h2>
            {description && (
              <p id={descId} className="text-[13px] text-[var(--color-text-muted)] mt-1 mb-0">
                {description}
              </p>
            )}
          </div>
          {!preventEscapeClose && (
            <button
              type="button"
              onClick={onClose}
              aria-label="Close dialog"
              className="p-1.5 rounded-[var(--radius-sm)] text-[var(--color-text-muted)] hover:text-[var(--color-text)] hover:bg-[var(--color-surface-elevated)] cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          )}
        </div>

        <div>{children}</div>

        {footer && (
          <div className="flex flex-wrap items-center justify-end gap-2 pt-2 border-t border-[var(--color-border)]">
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}
