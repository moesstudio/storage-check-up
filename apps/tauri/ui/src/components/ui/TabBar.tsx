import React, { useRef } from "react";

export interface TabItem<T extends string> {
  id: T;
  label: string;
  badgeCount?: number;
  icon?: React.ReactNode;
}

interface TabBarProps<T extends string> {
  items: TabItem<T>[];
  activeId: T;
  onChange: (id: T) => void;
  variant?: "horizontal-desktop" | "bottom-mobile-nav";
  ariaLabel?: string;
}

export function TabBar<T extends string>({
  items,
  activeId,
  onChange,
  variant = "horizontal-desktop",
  ariaLabel = "Section navigation",
}: TabBarProps<T>) {
  const listRef = useRef<HTMLDivElement>(null);

  const handleKeyDown = (e: React.KeyboardEvent, idx: number) => {
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    e.preventDefault();
    const nextIdx =
      e.key === "ArrowRight" ? (idx + 1) % items.length : (idx - 1 + items.length) % items.length;
    onChange(items[nextIdx].id);
    const buttons = listRef.current?.querySelectorAll<HTMLButtonElement>('[role="tab"]');
    buttons?.[nextIdx]?.focus();
  };

  if (variant === "bottom-mobile-nav") {
    return (
      <nav
        aria-label={ariaLabel}
        className="fixed bottom-0 inset-x-0 z-40 md:hidden bg-[var(--color-surface)] border-t border-[var(--color-border)] px-2 pb-[env(safe-area-inset-bottom)]"
      >
        <div role="tablist" ref={listRef} className="grid grid-cols-4 h-[60px]">
          {items.map((item, idx) => {
            const active = item.id === activeId;
            return (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={active}
                tabIndex={active ? 0 : -1}
                onKeyDown={(e) => handleKeyDown(e, idx)}
                onClick={() => onChange(item.id)}
                className={`relative flex flex-col items-center justify-center gap-1 min-h-[44px] text-[11px] font-medium cursor-pointer ${
                  active ? "text-[var(--color-accent)]" : "text-[var(--color-text-muted)]"
                }`}
              >
                {item.icon}
                <span>{item.label}</span>
                {Boolean(item.badgeCount && item.badgeCount > 0) && (
                  <span className="absolute top-2 right-5 w-2 h-2 rounded-full bg-[var(--color-warning)]" />
                )}
              </button>
            );
          })}
        </div>
      </nav>
    );
  }

  return (
    <div
      ref={listRef}
      role="tablist"
      aria-label={ariaLabel}
      className="flex items-center gap-1 border-b border-[var(--color-border)] overflow-x-auto no-scrollbar"
    >
      {items.map((item, idx) => {
        const active = item.id === activeId;
        return (
          <button
            key={item.id}
            type="button"
            role="tab"
            aria-selected={active}
            tabIndex={active ? 0 : -1}
            onKeyDown={(e) => handleKeyDown(e, idx)}
            onClick={() => onChange(item.id)}
            className={`relative inline-flex items-center gap-2 h-10 px-3.5 text-[13px] font-medium whitespace-nowrap border-b-2 transition-colors duration-[var(--motion-fast)] cursor-pointer ${
              active
                ? "text-[var(--color-text)] border-[var(--color-accent)]"
                : "text-[var(--color-text-muted)] border-transparent hover:text-[var(--color-text)]"
            }`}
          >
            {item.icon}
            <span>{item.label}</span>
            {Boolean(item.badgeCount && item.badgeCount > 0) && (
              <span className="inline-flex items-center justify-center min-w-[18px] h-[18px] px-1 text-[11px] font-mono-data font-semibold rounded-[var(--radius-pill)] bg-[var(--color-warning)] text-[var(--color-on-accent)]">
                {item.badgeCount}
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}
