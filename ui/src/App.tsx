import { Building, Info, LucideProvider } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { DeviceDetail as Detail } from "./bindings/DeviceDetail";
import type { DeviceId } from "./bindings/DeviceId";
import type { InventorySnapshot } from "./bindings/InventorySnapshot";
import type { ScanOptions } from "./bindings/ScanOptions";
import type { SystemInfo } from "./bindings/SystemInfo";
import { Banner } from "./components/Banner";
import { Header } from "./components/Header";
import { api } from "./ipc/api";
import { isTouchpadPart, listedViews, touchpadParents } from "./lib/devices";
import { toAppError, type Remote } from "./lib/remote";
import { DeviceDetail } from "./views/DeviceDetail";
import { Devices, type DevicesHandle } from "./views/Devices";
import { SystemOverview } from "./views/SystemOverview";

interface Selection {
  id: DeviceId;
  /** Selected from inside the detail panel: focus follows to the new device's title. */
  focusDetail: boolean;
}

interface DetailResult {
  id: DeviceId;
  takenAt: string;
  result: Remote<Detail>;
}

/** Typing into a field: "/" is a character there, not a shortcut. */
function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable || target instanceof HTMLTextAreaElement) return true;
  return target instanceof HTMLInputElement && !["checkbox", "radio", "button"].includes(target.type);
}

export function App() {
  const [system, setSystem] = useState<SystemInfo | null>(null);
  const [systemFailed, setSystemFailed] = useState(false);
  const [scan, setScan] = useState<Remote<InventorySnapshot>>({ state: "loading" });
  const [scanning, setScanning] = useState(true);
  const [includeNotPresent, setIncludeNotPresent] = useState(false);
  // Like Device Manager, hidden devices (DN_NO_SHOW_IN_DM) are left out until asked for.
  const [showHidden, setShowHidden] = useState(false);
  const [selection, setSelection] = useState<Selection | null>(null);
  const [detail, setDetail] = useState<DetailResult | null>(null);
  const [detailAttempt, setDetailAttempt] = useState(0);
  const scanToken = useRef(0);
  const devices = useRef<DevicesHandle>(null);
  const detailPane = useRef<HTMLElement>(null);
  // The selected device left with a rescan while focus was in its detail panel.
  const focusListAfterScan = useRef(false);

  // The PC identity is fast: show it before the scan finishes.
  useEffect(() => {
    let live = true;
    api.getSystemInfo().then(
      (info) => {
        if (live) setSystem((current) => current ?? info);
      },
      () => {
        if (live) setSystemFailed(true);
      },
    );
    return () => {
      live = false;
    };
  }, []);

  const runScan = useCallback((options: ScanOptions) => {
    const token = ++scanToken.current;
    setScanning(true);
    setScan((prev) => (prev.state === "error" ? { state: "loading" } : prev));
    api.scanDevices(options).then(
      (snapshot) => {
        if (token !== scanToken.current) return;
        setScan({ state: "ready", value: snapshot });
        setSystem(snapshot.system);
        setSelection((current) => {
          if (current === null || snapshot.devices.some((v) => v.device.id === current.id)) return current;
          // The detail panel, and whatever had focus in it, goes away with the device.
          const active = document.activeElement;
          if (active === document.body || (active !== null && detailPane.current?.contains(active))) {
            focusListAfterScan.current = true;
          }
          return null;
        });
        setScanning(false);
      },
      (error: unknown) => {
        if (token !== scanToken.current) return;
        setScan({ state: "error", error: toAppError(error) });
        setScanning(false);
      },
    );
  }, []);

  useEffect(() => {
    runScan({ includeNotPresent: false });
    return () => {
      // A scan still running belongs to a discarded mount; ignore its answer.
      scanToken.current += 1;
    };
  }, [runScan]);

  const snapshot = scan.state === "ready" ? scan.value : null;
  const takenAt = snapshot?.takenAt ?? null;
  // What the list and the overview's summary show: the scan less hidden devices, unless asked.
  const listedScan = useMemo<Remote<InventorySnapshot>>(
    () => (scan.state === "ready" ? { state: "ready", value: { ...scan.value, devices: [...listedViews(scan.value.devices, showHidden)] } } : scan),
    [scan, showHidden],
  );
  const hiddenCount =
    snapshot === null || listedScan.state !== "ready" ? 0 : snapshot.devices.length - listedScan.value.devices.length;
  const touchpads = useMemo(() => touchpadParents(snapshot?.devices ?? []), [snapshot]);
  const byId = useMemo(() => new Map((snapshot?.devices ?? []).map((v) => [v.device.id, v])), [snapshot]);
  const selectedId = selection?.id ?? null;
  const selectedView = selectedId === null ? null : (byId.get(selectedId) ?? null);

  // Render from the snapshot at once; the detail replaces it when it arrives.
  useEffect(() => {
    if (selectedId === null || takenAt === null) return;
    let live = true;
    api.getDeviceDetail(selectedId).then(
      (value) => {
        if (live) setDetail({ id: selectedId, takenAt, result: { state: "ready", value } });
      },
      (error: unknown) => {
        if (live) setDetail({ id: selectedId, takenAt, result: { state: "error", error: toAppError(error) } });
      },
    );
    return () => {
      live = false;
    };
  }, [selectedId, takenAt, detailAttempt]);

  const detailResult: Remote<Detail> =
    detail !== null && detail.id === selectedId && detail.takenAt === takenAt ? detail.result : { state: "loading" };
  const shownView =
    selectedView === null ? null : detailResult.state === "ready" ? detailResult.value.view : selectedView;

  const selectFromList = useCallback((id: DeviceId | null) => {
    setSelection(id === null ? null : { id, focusDetail: false });
  }, []);
  const selectFromDetail = useCallback(
    (id: DeviceId) => {
      // A hidden device (the parent of a listed one, say) turns the hidden devices on.
      if (!showHidden && byId.get(id)?.device.state.hidden === true) setShowHidden(true);
      setSelection({ id, focusDetail: true });
      devices.current?.revealRow(id);
    },
    [showHidden, byId],
  );
  const showOverview = useCallback(() => setSelection(null), []);
  const lookup = useCallback((id: DeviceId) => byId.get(id), [byId]);
  const retryDetail = useCallback(() => {
    setDetail(null);
    setDetailAttempt((n) => n + 1);
  }, []);
  const rescan = useCallback(() => runScan({ includeNotPresent }), [runScan, includeNotPresent]);
  const changeShowHidden = useCallback(
    (value: boolean) => {
      setShowHidden(value);
      if (!value && selectedView?.device.state.hidden === true) setSelection(null);
    },
    [selectedView],
  );
  const changeIncludeNotPresent = useCallback(
    (value: boolean) => {
      setIncludeNotPresent(value);
      runScan({ includeNotPresent: value });
    },
    [runScan],
  );

  useEffect(() => {
    if (!focusListAfterScan.current || scan.state !== "ready") return;
    focusListAfterScan.current = false;
    devices.current?.focusList();
  }, [scan]);

  // Ctrl+F and "/" focus the filter from anywhere.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const ctrlF = (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "f";
      const slash = e.key === "/" && !e.ctrlKey && !e.metaKey && !e.altKey && !isTypingTarget(e.target);
      if (ctrlF || slash) {
        e.preventDefault();
        devices.current?.focusFilter();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <LucideProvider size={16} strokeWidth={1.75}>
      <div className="app">
        <Header
          system={system}
          overviewShown={shownView === null}
          onShowOverview={showOverview}
          scanning={scanning}
          onScan={rescan}
        />
        <div className="banners">
          {system?.managed ? (
            <Banner icon={Building}>
              Your organization manages driver updates on this PC. This app only reports what it finds.
            </Banner>
          ) : null}
          {system?.readOnly ? (
            <Banner icon={Info}>This PC is not x64. The app runs read-only and shows the inventory only.</Banner>
          ) : null}
        </div>
        <main className="workspace">
          <Devices
            ref={devices}
            scan={listedScan}
            scanning={scanning}
            includeNotPresent={includeNotPresent}
            onIncludeNotPresentChange={changeIncludeNotPresent}
            showHidden={showHidden}
            onShowHiddenChange={changeShowHidden}
            hiddenCount={hiddenCount}
            selectedId={selectedId}
            onSelect={selectFromList}
            onRescan={rescan}
          />
          <section ref={detailPane} className="pane" aria-label={shownView === null ? "This PC" : "Device details"}>
            {shownView === null ? (
              <SystemOverview system={system} systemFailed={systemFailed} scan={listedScan} scanning={scanning} />
            ) : (
              <DeviceDetail
                key={shownView.device.id}
                view={shownView}
                detail={detailResult}
                onRetry={retryDetail}
                onRescan={rescan}
                touchpad={isTouchpadPart(shownView.device, touchpads)}
                lookup={lookup}
                onSelectDevice={selectFromDetail}
                focusOnMount={selection?.focusDetail ?? false}
              />
            )}
          </section>
        </main>
      </div>
    </LucideProvider>
  );
}
