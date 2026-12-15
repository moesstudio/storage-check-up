import { useEffect, useState } from "react";
import { Layout } from "./components/Layout";
import {
  ackLogs,
  listDrives,
  listLogEvents,
  listNodes,
} from "./lib/api";
import { S01Overview } from "./screens/S01Overview";
import { S02Temperature } from "./screens/S02Temperature";
import { S03Smart } from "./screens/S03Smart";
import { S04Info } from "./screens/S04Info";
import { S05Log } from "./screens/S05Log";
import { S06Performance } from "./screens/S06Performance";
import { S07SurfaceTest } from "./screens/S07SurfaceTest";
import { S08SelfTest } from "./screens/S08SelfTest";
import { S09Alerts } from "./screens/S09Alerts";
import { S10Tray } from "./screens/S10Tray";
import { S11Remote } from "./screens/S11Remote";
import { S12Reports } from "./screens/S12Reports";
import type { DriveSummary, RemoteNode, ScreenId, ViewStateOverride } from "./types/storage";

const VALID_SCREENS = new Set<ScreenId>([
  "S01", "S02", "S03", "S04", "S05", "S06",
  "S07", "S08", "S09", "S10", "S11", "S12",
]);

function readInitialParams() {
  if (typeof window === "undefined") {
    return {
      screen: "S01" as ScreenId,
      state: "auto" as ViewStateOverride,
      theme: "dark" as "dark" | "light",
      driveIndex: 0,
    };
  }
  const params = new URLSearchParams(window.location.search);
  const rawScreen = (params.get("screen") ?? "S01").toUpperCase() as ScreenId;
  const rawState = (params.get("state") ?? "auto") as ViewStateOverride;
  const rawTheme = params.get("theme") === "light" ? "light" : "dark";
  const driveIndex = Number.parseInt(params.get("driveIndex") ?? "0", 10) || 0;
  return {
    screen: VALID_SCREENS.has(rawScreen) ? rawScreen : ("S01" as ScreenId),
    state: rawState,
    theme: rawTheme as "dark" | "light",
    driveIndex,
  };
}

export function App() {
  const initial = readInitialParams();
  const [nodes, setNodes] = useState<RemoteNode[]>([]);
  const [drives, setDrives] = useState<DriveSummary[]>([]);
  const [selectedNodeId, setSelectedNodeId] = useState<string>("all");
  const [selectedDriveId, setSelectedDriveId] = useState<string>("");
  const [screen, setScreen] = useState<ScreenId>(initial.screen);
  const [theme, setTheme] = useState<"dark" | "light">(initial.theme);
  const [stateOverride, setStateOverride] = useState<ViewStateOverride>(initial.state);
  const [alertCount, setAlertCount] = useState<number>(0);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  const refreshData = async () => {
    const [n, d, logs] = await Promise.all([listNodes(), listDrives(null), listLogEvents()]);
    setNodes(n);
    setDrives(d);
    setAlertCount(logs.filter((l) => !l.acknowledged && l.severity !== "info").length);
    setSelectedDriveId((prev) => {
      if (prev && d.some((item) => item.id === prev)) return prev;
      return d[initial.driveIndex]?.id ?? d[0]?.id ?? "";
    });
  };

  useEffect(() => {
    void refreshData();
  }, []);

  const selectedDrive = drives.find((d) => d.id === selectedDriveId) ?? drives[0] ?? null;

  const renderScreen = () => {
    switch (screen) {
      case "S01":
        return (
          <S01Overview
            drive={selectedDrive}
            stateOverride={stateOverride}
            onNavigate={setScreen}
            onRetry={() => void refreshData()}
          />
        );
      case "S02":
        return (
          <S02Temperature
            drive={selectedDrive}
            stateOverride={stateOverride}
            onNavigate={setScreen}
          />
        );
      case "S03":
        return <S03Smart drive={selectedDrive} stateOverride={stateOverride} />;
      case "S04":
        return <S04Info drive={selectedDrive} stateOverride={stateOverride} />;
      case "S05":
        return (
          <S05Log
            drives={drives}
            selectedDriveId={selectedDrive?.id ?? null}
            stateOverride={stateOverride}
            onAck={async (ids) => {
              await ackLogs(ids);
              await refreshData();
            }}
            onExport={() => setScreen("S12")}
          />
        );
      case "S06":
        return <S06Performance drive={selectedDrive} stateOverride={stateOverride} />;
      case "S07":
        return <S07SurfaceTest drive={selectedDrive} stateOverride={stateOverride} />;
      case "S08":
        return <S08SelfTest drive={selectedDrive} stateOverride={stateOverride} />;
      case "S09":
        return <S09Alerts drives={drives} stateOverride={stateOverride} />;
      case "S10":
        return (
          <S10Tray
            drives={drives}
            stateOverride={stateOverride}
            onSelectDrive={(id) => {
              setSelectedDriveId(id);
              setScreen("S01");
            }}
            onOpenDashboard={() => setScreen("S01")}
          />
        );
      case "S11":
        return (
          <S11Remote
            nodes={nodes}
            drives={drives}
            stateOverride={stateOverride}
            onPaired={() => void refreshData()}
            onInspectDrive={(id) => {
              setSelectedDriveId(id);
              setScreen("S01");
            }}
          />
        );
      case "S12":
        return (
          <S12Reports
            drives={drives}
            selectedDriveId={selectedDrive?.id ?? null}
            stateOverride={stateOverride}
          />
        );
    }
  };

  return (
    <Layout
      nodes={nodes}
      selectedNodeId={selectedNodeId}
      onSelectNode={setSelectedNodeId}
      drives={drives}
      selectedDriveId={selectedDriveId}
      onSelectDrive={setSelectedDriveId}
      screen={screen}
      onNavigate={setScreen}
      theme={theme}
      onToggleTheme={() => setTheme((t) => (t === "dark" ? "light" : "dark"))}
      stateOverride={stateOverride}
      onChangeStateOverride={setStateOverride}
      alertCount={alertCount}
    >
      {renderScreen()}
    </Layout>
  );
}
export default App;
