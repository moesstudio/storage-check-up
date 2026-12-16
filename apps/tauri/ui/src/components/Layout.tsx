import {
  Activity,
  Bell,
  FileDown,
  HardDrive,
  Info,
  Menu,
  Moon,
  Radio,
  ScanLine,
  ScrollText,
  ShieldCheck,
  Smartphone,
  Sun,
  Thermometer,
  Wrench,
  X,
} from "lucide-react";
import React, { useState } from "react";
import type { DriveSummary, RemoteNode, ScreenId, ViewStateOverride } from "../types/storage";
import { ModalDialog } from "./ui/ModalDialog";
import { SidebarDriveCard } from "./ui/SidebarDriveCard";
import { TabBar, type TabItem } from "./ui/TabBar";

interface LayoutProps {
  nodes: RemoteNode[];
  selectedNodeId: string;
  onSelectNode: (nodeId: string) => void;
  drives: DriveSummary[];
  selectedDriveId: string;
  onSelectDrive: (driveId: string) => void;
  screen: ScreenId;
  onNavigate: (screen: ScreenId) => void;
  theme: "dark" | "light";
  onToggleTheme: () => void;
  stateOverride: ViewStateOverride;
  onChangeStateOverride: (s: ViewStateOverride) => void;
  alertCount: number;
  children: React.ReactNode;
}

const DRIVE_TABS: TabItem<ScreenId>[] = [
  { id: "S01", label: "Overview", icon: <ShieldCheck className="w-4 h-4" /> },
  { id: "S02", label: "Temperature", icon: <Thermometer className="w-4 h-4" /> },
  { id: "S03", label: "S.M.A.R.T.", icon: <Wrench className="w-4 h-4" /> },
  { id: "S04", label: "Information", icon: <Info className="w-4 h-4" /> },
  { id: "S05", label: "Log", icon: <ScrollText className="w-4 h-4" /> },
  { id: "S06", label: "Performance", icon: <Activity className="w-4 h-4" /> },
];

const MOBILE_TABS: TabItem<ScreenId>[] = [
  { id: "S01", label: "Overview", icon: <HardDrive className="w-4 h-4" /> },
  { id: "S11", label: "Remote", icon: <Smartphone className="w-4 h-4" /> },
  { id: "S06", label: "Benchmark", icon: <Activity className="w-4 h-4" /> },
  { id: "S09", label: "Alerts", icon: <Bell className="w-4 h-4" /> },
];

const TOOL_NAV: { id: ScreenId; label: string; icon: React.ReactNode }[] = [
  { id: "S07", label: "Surface Test", icon: <ScanLine className="w-4 h-4" /> },
  { id: "S08", label: "Self-Test", icon: <ShieldCheck className="w-4 h-4" /> },
  { id: "S09", label: "Alerts", icon: <Bell className="w-4 h-4" /> },
  { id: "S10", label: "Tray Popover", icon: <Radio className="w-4 h-4" /> },
  { id: "S11", label: "Remote & Mobile", icon: <Smartphone className="w-4 h-4" /> },
  { id: "S12", label: "Reports & Export", icon: <FileDown className="w-4 h-4" /> },
];

export function Layout({
  nodes,
  selectedNodeId,
  onSelectNode,
  drives,
  selectedDriveId,
  onSelectDrive,
  screen,
  onNavigate,
  theme,
  onToggleTheme,
  stateOverride,
  onChangeStateOverride,
  alertCount,
  children,
}: LayoutProps) {
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);

  const visibleDrives =
    selectedNodeId === "all" ? drives : drives.filter((d) => d.node_id === selectedNodeId);

  const selectedDrive = drives.find((d) => d.id === selectedDriveId) ?? drives[0];
  const isDriveTab = DRIVE_TABS.some((t) => t.id === screen);

  const sidebarBody = (
    <div className="flex flex-col h-full">
      <div className="px-4 min-h-[56px] pt-[max(env(safe-area-inset-top),28px)] lg:pt-0 py-2 lg:py-0 flex items-center justify-between border-b border-[var(--color-border)] shrink-0">
        <button
          type="button"
          onClick={() => {
            onNavigate("S01");
            setDrawerOpen(false);
          }}
          className="flex items-center gap-2.5 text-left cursor-pointer"
        >
          <img
            src="/app-icon.png"
            alt="Storage Check Up icon"
            className="w-7 h-7 rounded-[var(--radius-sm)] object-cover"
          />
          <div>
            <div className="text-[14px] font-bold tracking-tight text-[var(--color-text)] leading-tight">
              Storage Check Up
            </div>
            <div className="text-[11px] text-[var(--color-text-muted)] leading-tight">
              Disk &amp; S.M.A.R.T. Monitor
            </div>
          </div>
        </button>
        <button
          type="button"
          onClick={() => setDrawerOpen(false)}
          aria-label="Close navigation drawer"
          className="lg:hidden p-1.5 rounded-[var(--radius-sm)] text-[var(--color-text-muted)] hover:text-[var(--color-text)]"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* Host Switcher */}
      <div className="px-3 pt-3 pb-2 border-b border-[var(--color-border)]">
        <label htmlFor="host-switcher" className="sr-only">
          Filter drives by host node
        </label>
        <select
          id="host-switcher"
          value={selectedNodeId}
          onChange={(e) => onSelectNode(e.target.value)}
          className="w-full h-9 px-2.5 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border)] text-[12px] font-medium text-[var(--color-text)]"
        >
          <option value="all">All Hosts ({drives.length} drives)</option>
          {nodes.map((n) => (
            <option key={n.id} value={n.id}>
              {n.is_local ? `Local: ${n.name}` : `${n.name} (${n.status})`}
            </option>
          ))}
        </select>
      </div>

      {/* Drive list */}
      <div className="flex-1 overflow-y-auto p-3 space-y-2" aria-label="Monitored drives">
        <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--color-text-muted)] px-1">
          Attached Drives ({visibleDrives.length})
        </div>
        {visibleDrives.map((d) => {
          const node = nodes.find((n) => n.id === d.node_id);
          return (
            <SidebarDriveCard
              key={d.id}
              drive={d}
              variant={d.is_remote ? "remote-host" : "detailed"}
              selected={d.id === selectedDriveId}
              offline={node?.status === "offline"}
              onClick={() => {
                onSelectDrive(d.id);
                if (!isDriveTab) onNavigate("S01");
                setDrawerOpen(false);
              }}
            />
          );
        })}

        <div className="pt-3 border-t border-[var(--color-border)] space-y-1">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--color-text-muted)] px-1 pb-1">
            Diagnostics &amp; Tools
          </div>
          {TOOL_NAV.map((item) => {
            const active = screen === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  onNavigate(item.id);
                  setDrawerOpen(false);
                }}
                className={`w-full flex items-center gap-2.5 px-2.5 py-2 rounded-[var(--radius-sm)] text-[13px] font-medium transition-colors cursor-pointer ${
                  active
                    ? "bg-[var(--color-surface-elevated)] text-[var(--color-accent)]"
                    : "text-[var(--color-text-muted)] hover:text-[var(--color-text)] hover:bg-[var(--color-surface-elevated)]"
                }`}
              >
                {item.icon}
                <span>{item.label}</span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Footer */}
      <div className="p-3 border-t border-[var(--color-border)] flex items-center justify-between gap-2 text-[12px] text-[var(--color-text-muted)]">
        <button
          type="button"
          onClick={() => setAboutOpen(true)}
          className="hover:text-[var(--color-text)] cursor-pointer"
        >
          About &amp; License
        </button>
        <span className="font-mono-data text-[11px]">v0.1.0</span>
      </div>
    </div>
  );

  const driveTabsWithBadge = DRIVE_TABS.map((t) =>
    t.id === "S05" && alertCount > 0 ? { ...t, badgeCount: alertCount } : t
  );
  const mobileTabsWithBadge = MOBILE_TABS.map((t) =>
    t.id === "S09" && alertCount > 0 ? { ...t, badgeCount: alertCount } : t
  );

  return (
    <div className="min-h-screen bg-[var(--color-bg)] text-[var(--color-text)] flex overflow-x-hidden">
      {/* Desktop Fixed Sidebar */}
      <aside className="hidden lg:block w-[var(--sidebar-width)] shrink-0 bg-[var(--color-surface)] border-r border-[var(--color-border)] sticky top-0 h-screen">
        {sidebarBody}
      </aside>

      {/* Tablet/Mobile Slide-Over Drawer */}
      {drawerOpen && (
        <div
          className="fixed inset-0 z-50 lg:hidden flex"
          style={{ backgroundColor: "var(--color-backdrop)" }}
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) setDrawerOpen(false);
          }}
        >
          <aside className="w-[280px] max-w-[85vw] bg-[var(--color-surface)] border-r border-[var(--color-border)] h-full">
            {sidebarBody}
          </aside>
        </div>
      )}

      {/* Main Content */}
      <div className="flex-1 min-w-0 flex flex-col pb-20 md:pb-6">
        <header className="min-h-[56px] pt-[max(env(safe-area-inset-top),28px)] md:pt-0 py-2 md:py-0 shrink-0 bg-[var(--color-surface)] border-b border-[var(--color-border)] px-4 lg:px-6 flex items-center justify-between gap-3 sticky top-0 z-30">
          <div className="flex items-center gap-3 min-w-0">
            <button
              type="button"
              onClick={() => setDrawerOpen(true)}
              aria-label="Open drive list and tools"
              className="lg:hidden p-2 -ml-2 rounded-[var(--radius-sm)] text-[var(--color-text-muted)] hover:text-[var(--color-text)] hover:bg-[var(--color-surface-elevated)] cursor-pointer"
            >
              <Menu className="w-5 h-5" />
            </button>
            <div className="min-w-0">
              <div className="text-[14px] font-semibold truncate">
                {selectedDrive ? selectedDrive.model : "No Drives Selected"}
              </div>
              <div className="text-[11px] text-[var(--color-text-muted)] font-mono-data truncate">
                {selectedDrive
                  ? `${selectedDrive.node_name} • ${selectedDrive.device_path} • ${selectedDrive.interface}`
                  : "Connect a drive to inspect health"}
              </div>
            </div>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <label htmlFor="state-inspector" className="sr-only">
              Preview screen state
            </label>
            <select
              id="state-inspector"
              value={stateOverride}
              onChange={(e) => onChangeStateOverride(e.target.value as ViewStateOverride)}
              title="Inspect screen states"
              className="hidden sm:block h-8 px-2 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border)] text-[12px] text-[var(--color-text-muted)]"
            >
              <option value="auto">State: Live</option>
              <option value="loading">State: Loading</option>
              <option value="empty">State: Empty</option>
              <option value="error">State: Error</option>
              <option value="permission">State: Permission</option>
              <option value="offline">State: Offline</option>
            </select>

            <button
              type="button"
              onClick={onToggleTheme}
              aria-label={theme === "dark" ? "Switch to light theme" : "Switch to dark theme"}
              className="p-2 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border)] text-[var(--color-text-muted)] hover:text-[var(--color-text)] cursor-pointer"
            >
              {theme === "dark" ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
            </button>
          </div>
        </header>

        {/* Mobile Host Pills */}
        <div className="md:hidden flex items-center gap-2 px-4 py-2 overflow-x-auto border-b border-[var(--color-border)] bg-[var(--color-surface)]">
          <button
            type="button"
            onClick={() => onSelectNode("all")}
            className={`px-3 py-1.5 rounded-[var(--radius-pill)] text-[12px] font-medium whitespace-nowrap border cursor-pointer ${
              selectedNodeId === "all"
                ? "bg-[var(--color-accent)] text-[var(--color-on-accent)] border-transparent"
                : "bg-[var(--color-surface-elevated)] text-[var(--color-text-muted)] border-[var(--color-border)]"
            }`}
          >
            All Hosts
          </button>
          {nodes.map((n) => (
            <button
              key={n.id}
              type="button"
              onClick={() => onSelectNode(n.id)}
              className={`px-3 py-1.5 rounded-[var(--radius-pill)] text-[12px] font-medium whitespace-nowrap border cursor-pointer ${
                selectedNodeId === n.id
                  ? "bg-[var(--color-accent)] text-[var(--color-on-accent)] border-transparent"
                  : "bg-[var(--color-surface-elevated)] text-[var(--color-text-muted)] border-[var(--color-border)]"
              }`}
            >
              {n.name}
            </button>
          ))}
        </div>

        {/* Desktop & Tablet Drive TabBar */}
        <div className="bg-[var(--color-surface)] px-4 lg:px-6">
          <TabBar
            items={driveTabsWithBadge}
            activeId={isDriveTab ? screen : ("" as ScreenId)}
            onChange={(id) => onNavigate(id)}
            variant="horizontal-desktop"
            ariaLabel="Drive telemetry tabs"
          />
        </div>

        <main className="flex-1 w-full max-w-[var(--max-content-width)] mx-auto px-4 lg:px-6 py-5">
          {children}
        </main>
      </div>

      {/* Mobile Bottom Navigation */}
      <TabBar
        items={mobileTabsWithBadge}
        activeId={MOBILE_TABS.some((t) => t.id === screen) ? screen : "S01"}
        onChange={(id) => onNavigate(id)}
        variant="bottom-mobile-nav"
        ariaLabel="Mobile primary navigation"
      />

      <ModalDialog
        open={aboutOpen}
        onClose={() => setAboutOpen(false)}
        title="About Storage Check Up"
        description="Cross-platform Rust storage health monitor & S.M.A.R.T. diagnostics"
        size="sm"
      >
        <div className="space-y-3 text-[13px] text-[var(--color-text-muted)]">
          <div className="flex items-center gap-3">
            <img src="/app-icon.png" alt="Storage Check Up" className="w-12 h-12 rounded-[var(--radius-md)]" />
            <div>
              <div className="text-[14px] font-semibold text-[var(--color-text)]">Storage Check Up v0.1.0</div>
              <div>Copyright (c) 2026 Mustamar</div>
              <div>MIT License</div>
            </div>
          </div>
          <p className="m-0">
            Built cleanly in Rust + Tauri 2.0 with transparent point-deduction scoring, wake-only telemetry, and encrypted remote pairing.
          </p>
        </div>
      </ModalDialog>
    </div>
  );
}
