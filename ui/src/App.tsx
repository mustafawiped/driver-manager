import { Building, CircleExclamationPoint, Info, LucideProvider, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useReducer, useRef, useState } from "react";
import type { AllowedHost } from "./bindings/AllowedHost";
import type { AppError } from "./bindings/AppError";
import type { AssistantStatus } from "./bindings/AssistantStatus";
import type { Confirmation } from "./bindings/Confirmation";
import type { DeviceDetail as Detail } from "./bindings/DeviceDetail";
import type { DeviceId } from "./bindings/DeviceId";
import type { DeviceUpdate } from "./bindings/DeviceUpdate";
import type { DeviceView } from "./bindings/DeviceView";
import type { DriverCandidate } from "./bindings/DriverCandidate";
import type { HistoryEntry } from "./bindings/HistoryEntry";
import type { InstallPlan } from "./bindings/InstallPlan";
import type { InventorySnapshot } from "./bindings/InventorySnapshot";
import type { ItemOutcome } from "./bindings/ItemOutcome";
import type { JobEvent } from "./bindings/JobEvent";
import type { JobId } from "./bindings/JobId";
import type { ScanOptions } from "./bindings/ScanOptions";
import type { SearchEvent } from "./bindings/SearchEvent";
import type { SearchRequest } from "./bindings/SearchRequest";
import type { Settings } from "./bindings/Settings";
import type { SourceId } from "./bindings/SourceId";
import type { SourceInfo } from "./bindings/SourceInfo";
import type { SystemInfo } from "./bindings/SystemInfo";
import type { VendorLink } from "./bindings/VendorLink";
import { Banner } from "./components/Banner";
import { ConfirmPlan } from "./components/ConfirmPlan";
import { Header, type Tab } from "./components/Header";
import type { HistoryEntryActions } from "./components/HistoryEntryCard";
import { HomePlate } from "./components/HomePlate";
import { JobStrip } from "./components/JobStrip";
import { PrivacyNotice } from "./components/PrivacyNotice";
import type { CandidateActions } from "./components/SearchResults";
import { SearchStrip } from "./components/SearchStrip";
import { Die } from "./components/Die";
import { currentLanguage, tr } from "./i18n";
import { api } from "./ipc/api";
import {
  EMPTY_CONVERSATION,
  conversationReducer,
  stopText,
  suggestionPlan,
  type AssistantContext,
} from "./lib/assistant";
import { displayName, isTouchpadPart, listedViews, touchpadParents } from "./lib/devices";
import { jobEnding, jobReducer, jobTitle, outcomeMeta } from "./lib/job";
import { planDevices, type PlanSpec } from "./lib/plan";
import { toAppError, type Remote } from "./lib/remote";
import { mergeUpdates, updateOf, type SearchScope } from "./lib/search";
import { INITIAL_SEARCH, runPercent, runSummary, searchReducer, sourceAnnouncement } from "./lib/searchRun";
import {
  NOTHING_PICKED,
  dropCandidates,
  keepListed,
  pickCandidate,
  pickAll,
  pickRow,
  pickedCandidates,
  type Picked,
} from "./lib/selection";
import { isSourceEnabled, sourceName } from "./lib/sources";
import { updateSections } from "./lib/updates";
import { AssistantView, type SuggestionActions } from "./views/Assistant";
import { DeviceDetail, type DriverActions } from "./views/DeviceDetail";
import { Devices, type DevicesHandle } from "./views/Devices";
import { History, type HistoryTab } from "./views/History";
import { Progress } from "./views/Progress";
import { SettingsView } from "./views/Settings";
import { Updates, type UpdatesHandle } from "./views/Updates";
import { UpdateStrip } from "./components/UpdateStrip";
import { NO_UPDATE, autoInstallReady, updateShownInStrip, withUpdateEvent, type AppUpdate } from "./lib/appUpdate";
import { SystemOverview } from "./views/SystemOverview";

interface Selection {
  id: DeviceId;
  /** Selected from inside the detail panel: focus follows to the new device's title. */
  focusDetail: boolean;
}

interface DetailResult {
  id: DeviceId;
  takenAt: string;
  /** Which search result this answer reflects; a newer one asks again (`detailVersion`). */
  version: number;
  result: Remote<Detail>;
}

interface NoticeState {
  open: boolean;
  /** The search to start once the notice is accepted; `null` when opened from Settings. */
  pending: SearchScope | null;
  saving: boolean;
  error: AppError | null;
}

/** What the main area shows: a tab of the header, or the job that runs or just ended. */
type Page = Tab | "job";

/** The pages that list devices: only there does the side panel open what you select. */
function listsDevices(page: Page): page is "updates" | "devices" {
  return page === "updates" || page === "devices";
}

const NO_DEVICES: readonly DeviceView[] = [];
const NOTICE_CLOSED: NoticeState = { open: false, pending: null, saving: false, error: null };

const JOB_RUNS = tr.common.jobRuns;

/** Typing into a field: "/" is a character there, not a shortcut. */
function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true;
  return target instanceof HTMLInputElement && !["checkbox", "radio", "button"].includes(target.type);
}

function searchRequest(scope: SearchScope): SearchRequest {
  return scope.kind === "all"
    ? { devices: null, sources: null, searchDeeper: false, depth: scope.depth }
    : { devices: [scope.id], sources: null, searchDeeper: true, depth: "quick" };
}

/** The `plan_*` command for a confirmation's request. */
function fetchPlan(spec: PlanSpec, dryRun: boolean): Promise<InstallPlan> {
  switch (spec.kind) {
    case "install":
      return api.planInstall({ candidates: spec.candidates, dryRun });
    case "rollback":
      return api.planRollback({ historyId: spec.historyId, dryRun });
    case "deleteBackup":
      return api.planDeleteBackup(spec.historyId);
    case "remove":
      return api.planRemove({ device: spec.device, dryRun });
    case "reinstall":
      return api.planReinstall({ device: spec.device, dryRun });
  }
}

/** The job changed which driver a device uses, so the inventory is out of date. */
function changedDrivers(plan: InstallPlan, outcomes: readonly ItemOutcome[]): boolean {
  return (
    !plan.dryRun &&
    outcomes.some((o, i) => plan.items[i]?.kind !== "deleteBackup" && (o.result === "installed" || o.result === "rolledBack"))
  );
}

export function App() {
  const [system, setSystem] = useState<SystemInfo | null>(null);
  const [systemFailed, setSystemFailed] = useState(false);
  const [scan, setScan] = useState<Remote<InventorySnapshot>>({ state: "loading" });
  const [scanning, setScanning] = useState(true);
  const [includeNotPresent, setIncludeNotPresent] = useState(false);
  // Like Device Manager, hidden devices (DN_NO_SHOW_IN_DM) are left out until asked for.
  const [showHidden, setShowHidden] = useState(false);
  // Devices a search left out (D37) are off the list unless asked for.
  const [showLeftOut, setShowLeftOut] = useState(false);
  const [selection, setSelection] = useState<Selection | null>(null);
  const [page, setPage] = useState<Page>("updates");
  /** The side panel shows the PC's overview, over whatever device is selected. */
  const [overviewOpen, setOverviewOpen] = useState(false);
  const [detail, setDetail] = useState<DetailResult | null>(null);
  const [detailAttempt, setDetailAttempt] = useState(0);
  const [detailVersion, setDetailVersion] = useState(0);

  const [settings, setSettings] = useState<Remote<Settings>>({ state: "loading" });
  // The app's own update (check_update, install_update).
  const [appUpdate, setAppUpdate] = useState<AppUpdate>(NO_UPDATE);
  const [updateDismissed, setUpdateDismissed] = useState(false);
  const autoChecked = useRef(false);
  const [sources, setSources] = useState<Remote<SourceInfo[]>>({ state: "loading" });
  const [allowlist, setAllowlist] = useState<Remote<AllowedHost[]>>({ state: "loading" });
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<AppError | null>(null);
  const [notice, setNotice] = useState<NoticeState>(NOTICE_CLOSED);
  const [linkError, setLinkError] = useState<AppError | null>(null);

  const [search, dispatch] = useReducer(searchReducer, INITIAL_SEARCH);
  const [announcement, setAnnouncement] = useState("");

  // Phase 4: what the install button takes, the open confirmation, the job and the history.
  const [picked, setPicked] = useState<Picked>(NOTHING_PICKED);
  const [confirm, setConfirm] = useState<{ key: number; spec: PlanSpec } | null>(null);
  const [job, dispatchJob] = useReducer(jobReducer, null);
  const [latestJob, setLatestJob] = useState<JobId | null>(null);
  const [historyView, setHistoryView] = useState<{ key: number; tab: HistoryTab }>({ key: 0, tab: "changes" });
  const [historyVersion, setHistoryVersion] = useState(0);

  // The assistant (D45): its status, and the conversation as shown, kept for the session.
  const [assistantStatus, setAssistantStatus] = useState<Remote<AssistantStatus>>({ state: "loading" });
  const [assistantAttempt, setAssistantAttempt] = useState(0);
  const [conversation, dispatchChat] = useReducer(conversationReducer, EMPTY_CONVERSATION);
  const [draft, setDraft] = useState("");
  const [assistantContext, setAssistantContext] = useState<AssistantContext | null>(null);
  const [resetting, setResetting] = useState(false);
  const [resetError, setResetError] = useState<AppError | null>(null);
  /** Settings opened from the assistant panel: its section comes into view. */
  const [settingsAtAssistant, setSettingsAtAssistant] = useState(false);

  const scanToken = useRef(0);
  const searchToken = useRef(0);
  const jobToken = useRef(0);
  const confirmKey = useRef(0);
  const cancelInFlight = useRef(false);
  const chatToken = useRef(0);
  const devices = useRef<DevicesHandle>(null);
  const detailPane = useRef<HTMLElement>(null);
  const updatesPage = useRef<UpdatesHandle>(null);
  /** What to do once the page that was asked for is on screen: a hidden one takes no focus. */
  const afterPage = useRef<(() => void) | null>(null);
  // The selected device left with a rescan while focus was in its detail panel.
  const focusListAfterScan = useRef(false);

  useEffect(() => {
    const act = afterPage.current;
    afterPage.current = null;
    act?.();
  }, [page]);
  /** Opens a page, then acts on it. */
  const openPage = useCallback(
    (next: Page, act?: () => void) => {
      if (next === page) {
        act?.();
        return;
      }
      afterPage.current = act ?? null;
      setPage(next);
    },
    [page],
  );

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

  // What a search may ask, and of whom: read once; the Settings view changes settings.
  const loadSearchSetup = useCallback(() => {
    let live = true;
    const fail = (error: unknown) => ({ state: "error", error: toAppError(error) }) as const;
    api.getSettings().then(
      (value) => live && setSettings({ state: "ready", value }),
      (error: unknown) => live && setSettings(fail(error)),
    );
    api.listSources().then(
      (value) => live && setSources({ state: "ready", value }),
      (error: unknown) => live && setSources(fail(error)),
    );
    api.getAllowlist().then(
      (value) => live && setAllowlist({ state: "ready", value }),
      (error: unknown) => live && setAllowlist(fail(error)),
    );
    return () => {
      live = false;
    };
  }, []);
  useEffect(loadSearchSetup, [loadSearchSetup]);

  // Whether a key is stored, the model, and whether a reply runs. Read again after a settings
  // change, which can turn the assistant or its web research on or off.
  useEffect(() => {
    let live = true;
    setAssistantStatus((prev) => (prev.state === "error" ? { state: "loading" } : prev));
    api.getAssistantStatus().then(
      (value) => live && setAssistantStatus({ state: "ready", value }),
      (error: unknown) => live && setAssistantStatus({ state: "error", error: toAppError(error) }),
    );
    return () => {
      live = false;
    };
  }, [assistantAttempt]);

  const runScan = useCallback((options: ScanOptions) => {
    const token = ++scanToken.current;
    setScanning(true);
    setScan((prev) => (prev.state === "error" ? { state: "loading" } : prev));
    api.scanDevices(options).then(
      (snapshot) => {
        if (token !== scanToken.current) return;
        setScan({ state: "ready", value: snapshot });
        // Results streamed by an earlier search belong to the inventory it searched; the new
        // snapshot carries whatever the backend still holds for each device.
        dispatch({ type: "reset" });
        catalogTried.current.clear();
        // A new inventory can change each device's best candidate: picks start over.
        setPicked(NOTHING_PICKED);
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

  const run = search.run;
  const searching = run?.phase === "running";
  const jobRunning = job?.phase === "running";
  const snapshot = scan.state === "ready" ? scan.value : null;
  const takenAt = snapshot?.takenAt ?? null;

  // The scan with every streamed result applied, and "not checked yet" where a running
  // search has not been yet (D37).
  const merged = useMemo(
    () =>
      snapshot === null
        ? null
        : mergeUpdates(snapshot.devices, search.updates, searching && run !== null ? { scope: run.scope, reached: run.reached } : null),
    [snapshot, search.updates, searching, run],
  );
  // What the list and the overview's summary show: the scan less hidden devices, unless asked.
  const listedScan = useMemo<Remote<InventorySnapshot>>(
    () =>
      scan.state === "ready" && merged !== null
        ? { state: "ready", value: { ...scan.value, devices: [...listedViews(merged, showHidden, showLeftOut)] } }
        : scan,
    [scan, merged, showHidden, showLeftOut],
  );
  const hiddenCount =
    merged === null || listedScan.state !== "ready" ? 0 : merged.length - listedScan.value.devices.length;
  const touchpads = useMemo(() => touchpadParents(merged ?? []), [merged]);
  const byId = useMemo(() => new Map((merged ?? []).map((v) => [v.device.id, v])), [merged]);
  const selectedId = selection?.id ?? null;
  const selectedView = selectedId === null ? null : (byId.get(selectedId) ?? null);

  // A device that leaves the list (hidden again, or gone) leaves the selection with it.
  const listedDevices = listedScan.state === "ready" ? listedScan.value.devices : null;
  useEffect(() => {
    // With nothing picked there is nothing to do, however fast a search streams.
    if (listedDevices !== null && picked.size > 0) setPicked((p) => keepListed(p, listedDevices));
  }, [listedDevices, picked]);

  const sourceList = sources.state === "ready" ? sources.value : null;
  const names = useCallback((id: SourceId) => sourceName(id, sourceList ?? []), [sourceList]);
  // Callbacks of a running search or job read the newest values, not those of their start.
  const latest = useRef({ names, selectedId, includeNotPresent });
  useEffect(() => {
    latest.current = { names, selectedId, includeNotPresent };
  });

  // Render from the snapshot at once; the detail replaces it when it arrives. After a search
  // result for the device, ask again and keep showing the answer we have meanwhile.
  useEffect(() => {
    if (selectedId === null || takenAt === null) return;
    let live = true;
    const version = detailVersion;
    api.getDeviceDetail(selectedId).then(
      (value) => {
        if (live) setDetail({ id: selectedId, takenAt, version, result: { state: "ready", value } });
      },
      (error: unknown) => {
        if (live) setDetail({ id: selectedId, takenAt, version, result: { state: "error", error: toAppError(error) } });
      },
    );
    return () => {
      live = false;
    };
  }, [selectedId, takenAt, detailAttempt, detailVersion]);

  const detailResult: Remote<Detail> =
    detail !== null && detail.id === selectedId && detail.takenAt === takenAt ? detail.result : { state: "loading" };
  // The detail's row is fresher than the snapshot's; streamed results are fresher still.
  const shownView = useMemo(() => {
    if (selectedView === null) return null;
    if (detailResult.state !== "ready") return selectedView;
    const pending = searching && run !== null ? { scope: run.scope, reached: run.reached } : null;
    return mergeUpdates([detailResult.value.view], search.updates, pending)[0] ?? selectedView;
  }, [selectedView, detailResult, search.updates, searching, run]);

  const announce = useCallback((text: string) => {
    // A repeated sentence is still spoken: the text must change for the live region.
    setAnnouncement((prev) => (prev === text ? `${text} ` : text));
  }, []);

  const startSearch = useCallback(
    (scope: SearchScope) => {
      const id = ++searchToken.current;
      dispatch({ type: "start", id, scope, at: Date.now() });
      // A check of the whole PC fills the Updates page as it goes: show it.
      if (scope.kind === "all") {
        setPage("updates");
        setSelection(null);
        setOverviewOpen(false);
      }
      // The search replaces the candidates, so earlier picks would point at old ones.
      setPicked(NOTHING_PICKED);
      announce(scope.kind === "all" ? tr.app.searchStarted : tr.app.deeperStarted);
      const onEvent = (event: SearchEvent) => {
        dispatch({ type: "event", id, event });
        if (event.kind === "sourceFinished") {
          announce(sourceAnnouncement({ id: event.data.source, report: event.data }, latest.current.names(event.data.source), scope));
        } else if (event.kind === "deviceUpdated" && event.data.deviceId === latest.current.selectedId) {
          setDetailVersion((n) => n + 1);
        }
      };
      api.searchUpdates(searchRequest(scope), onEvent).then(
        (summary) => {
          if (id !== searchToken.current) return;
          dispatch({ type: "finished", id, summary, at: Date.now() });
          setDetailVersion((n) => n + 1);
        },
        (error: unknown) => {
          if (id !== searchToken.current) return;
          dispatch({ type: "failed", id, error: toAppError(error), at: Date.now() });
          setDetailVersion((n) => n + 1);
        },
      );
    },
    [announce],
  );

  // A device the Quick check's Catalog search did not reach (`catalogPending`) is checked
  // there alone when opened. It does not touch the strip: the Quick check's summary stays.
  const [catalogCheck, setCatalogCheck] = useState<DeviceId | null>(null);
  const catalogToken = useRef(0);
  // Devices already checked this way since the scan, so a failed check is not repeated.
  const catalogTried = useRef(new Set<DeviceId>());
  const checkInCatalog = useCallback((deviceId: DeviceId) => {
    const id = ++catalogToken.current;
    catalogTried.current.add(deviceId);
    setCatalogCheck(deviceId);
    const changed = (updates: readonly DeviceUpdate[]) => {
      dispatch({ type: "refresh", updates });
      if (updates.some((u) => u.deviceId === latest.current.selectedId)) setDetailVersion((n) => n + 1);
    };
    const request: SearchRequest = {
      devices: [deviceId],
      sources: ["microsoft-update-catalog"],
      searchDeeper: false,
      // Detailed: every device is covered and one device needs no time limit.
      depth: "detailed",
    };
    api
      .searchUpdates(request, (event) => {
        if (event.kind === "deviceUpdated") changed([event.data]);
      })
      .then(
        (summary) => changed(summary.devices),
        () => undefined,
      )
      .finally(() => {
        if (id === catalogToken.current) setCatalogCheck(null);
      });
  }, []);

  const checkUpdate = useCallback(() => {
    setAppUpdate({ phase: "checking" });
    setUpdateDismissed(false);
    api.checkUpdate().then(
      (info) => setAppUpdate(info === null ? { phase: "upToDate" } : { phase: "available", info }),
      (error: unknown) => setAppUpdate({ phase: "failed", error: toAppError(error), info: null }),
    );
  }, []);
  const installUpdate = useCallback(() => {
    setAppUpdate((current) => {
      const info = current.phase === "available" || current.phase === "failed" ? current.info : null;
      if (info === null) return current;
      api.installUpdate((event) => setAppUpdate((s) => withUpdateEvent(s, event))).catch((error: unknown) =>
        setAppUpdate({ phase: "failed", error: toAppError(error), info }),
      );
      return { phase: "available", info };
    });
    setUpdateDismissed(false);
  }, []);
  // Automatic updates: one check when the app opens, with the setting on.
  const autoUpdate = settings.state === "ready" && settings.value.autoUpdate;
  useEffect(() => {
    if (!autoUpdate || autoChecked.current) return;
    autoChecked.current = true;
    checkUpdate();
  }, [autoUpdate, checkUpdate]);

  /** "Stop": the sources stop and keep what they found; the summary still arrives. */
  const stopSearch = useCallback(() => {
    const id = searchToken.current;
    dispatch({ type: "stopping", id });
    // A cancel that fails leaves the search running to its end, which the strip shows.
    api.cancelSearch().catch(() => undefined);
  }, []);

  // The end of a search is announced once, in the words the strip shows.
  const announcedEnd = useRef(0);
  useEffect(() => {
    if (run === null || run.phase === "running" || announcedEnd.current === run.id) return;
    announcedEnd.current = run.id;
    announce(`${run.phase === "failed" ? `${tr.app.searchStopped} ` : ""}${runSummary(run, names)}`);
  }, [run, names, announce]);

  /** Search, once the privacy notice is accepted (D14); otherwise the notice first. */
  const requestSearch = useCallback(
    (scope: SearchScope) => {
      if (settings.state === "ready" && settings.value.privacyNoticeAccepted) {
        startSearch(scope);
        return;
      }
      // Without settings the app cannot know the notice was accepted: show it, and read them again.
      if (settings.state === "error") loadSearchSetup();
      setNotice({ open: true, pending: scope, saving: false, error: null });
    },
    [settings, startSearch, loadSearchSetup],
  );

  const acceptNotice = useCallback(() => {
    if (settings.state !== "ready") {
      setNotice((n) => ({
        ...n,
        error: {
          code: "internal",
          message: tr.app.settingsUnread,
          detail: null,
          retriable: true,
        },
      }));
      loadSearchSetup();
      return;
    }
    const pending = notice.pending;
    setNotice((n) => ({ ...n, saving: true, error: null }));
    api.setSettings({ ...settings.value, privacyNoticeAccepted: true }).then(
      (saved) => {
        setSettings({ state: "ready", value: saved });
        setNotice(NOTICE_CLOSED);
        if (pending !== null && saved.privacyNoticeAccepted) startSearch(pending);
      },
      (error: unknown) => setNotice((n) => ({ ...n, saving: false, error: toAppError(error) })),
    );
  }, [settings, notice.pending, startSearch, loadSearchSetup]);

  const changeSettings = useCallback(
    (next: Settings) => {
      if (settings.state !== "ready" || saving) return;
      const previous = settings.value;
      setSettings({ state: "ready", value: next });
      setSaving(true);
      setSaveError(null);
      api.setSettings(next).then(
        (saved) => {
          setSettings({ state: "ready", value: saved });
          setSaving(false);
          setAssistantAttempt((n) => n + 1);
          // The texts are fixed when the app loads (i18n/index.ts): a new language reloads it.
          if (saved.language !== previous.language) {
            api.getLanguage().then(
              (language) => {
                if (language !== currentLanguage()) window.location.reload();
              },
              () => window.location.reload(),
            );
          }
        },
        (error: unknown) => {
          setSettings({ state: "ready", value: previous });
          setSaveError(toAppError(error));
          setSaving(false);
        },
      );
    },
    [settings, saving],
  );

  const openLink = useCallback((link: VendorLink) => {
    setLinkError(null);
    api.openLink(link.id).catch((error: unknown) => setLinkError(toAppError(error)));
  }, []);

  const selectFromList = useCallback((id: DeviceId | null) => {
    setSelection(id === null ? null : { id, focusDetail: false });
    setOverviewOpen(false);
    setLinkError(null);
  }, []);
  const selectFromDetail = useCallback(
    (id: DeviceId) => {
      // A hidden device (the parent of a listed one, say) turns the hidden devices on.
      if (!showHidden && byId.get(id)?.device.state.hidden === true) setShowHidden(true);
      setSelection({ id, focusDetail: true });
      setOverviewOpen(false);
      setPage((p) => (p === "updates" ? p : "devices"));
      setLinkError(null);
      devices.current?.revealRow(id);
    },
    [showHidden, byId],
  );
  // A block on the die: the row comes into view, and focus stays where the pointer left it.
  const selectFromDie = useCallback(
    (id: DeviceId) => {
      selectFromList(id);
      setPage((p) => (p === "updates" ? p : "devices"));
      devices.current?.revealRow(id);
    },
    [selectFromList],
  );
  const showSystem = useCallback(() => {
    setOverviewOpen(true);
    setPage((p) => (p === "devices" ? p : "updates"));
  }, []);
  // The panel's close button, and Esc in it or in the list beside it: focus goes back to the row it came from.
  const closePanel = useCallback(() => {
    setSelection(null);
    setOverviewOpen(false);
    if (page === "devices") devices.current?.focusList();
    else updatesPage.current?.focusRow(selectedId);
  }, [page, selectedId]);
  const showSources = useCallback(() => {
    setSettingsAtAssistant(false);
    setPage("settings");
  }, []);
  const showAssistantSettings = useCallback(() => {
    setSettingsAtAssistant(true);
    setPage("settings");
  }, []);
  const showHistory = useCallback((tab: HistoryTab = "changes") => {
    setHistoryView((v) => ({ key: v.key + 1, tab }));
    setPage("history");
  }, []);
  const openTab = useCallback(
    (tab: Tab) => {
      if (tab === "history") showHistory();
      else if (tab === "settings") showSources();
      else {
        // The open tab again: back to its list, with the panel closed.
        if (tab === page) {
          setSelection(null);
          setOverviewOpen(false);
        }
        setPage(tab);
      }
    },
    [page, showHistory, showSources],
  );
  const filterDevices = useCallback(
    (query: string) => openPage("devices", () => devices.current?.filter(query)),
    [openPage],
  );
  const lookup = useCallback((id: DeviceId) => byId.get(id), [byId]);
  const deviceName = useCallback(
    (id: DeviceId) => {
      const v = byId.get(id);
      return v === undefined ? null : displayName(v.device);
    },
    [byId],
  );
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

  // Ctrl+F and "/" focus the filter from anywhere, unless a dialog is open.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (document.querySelector("dialog[open]") !== null) return;
      const ctrlF = (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "f";
      const slash = e.key === "/" && !e.ctrlKey && !e.metaKey && !e.altKey && !isTypingTarget(e.target);
      if (ctrlF || slash) {
        e.preventDefault();
        openPage("devices", () => devices.current?.focusFilter());
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [openPage]);

  // Plans and jobs (Phase 4) ---------------------------------------------------------------

  const openConfirm = useCallback((spec: PlanSpec) => {
    confirmKey.current += 1;
    setConfirm({ key: confirmKey.current, spec });
  }, []);

  /** After a job: what it changed decides what the app reads again (CONTRACTS.md 18). */
  const afterJob = useCallback(
    (plan: InstallPlan, outcomes: readonly ItemOutcome[] | null) => {
      if (outcomes !== null) {
        const done = plan.items.map((i) => i.candidateId).filter((c): c is string => c !== null);
        setPicked((p) => dropCandidates(p, done));
      }
      if (!plan.dryRun) setHistoryVersion((n) => n + 1);
      if (outcomes !== null && changedDrivers(plan, outcomes)) {
        // Drivers changed: the inventory is out of date. The backend keeps the search results.
        runScan({ includeNotPresent: latest.current.includeNotPresent });
        return;
      }
      if (plan.dryRun) {
        // The backend updated the checked candidates and recomputed each device's status;
        // read the devices again so the list and the detail show it.
        Promise.allSettled(planDevices(plan).map((id) => api.getDeviceDetail(id))).then((results) => {
          const updates = results.flatMap((r) => (r.status === "fulfilled" ? [updateOf(r.value.view)] : []));
          dispatch({ type: "refresh", updates });
          setDetailVersion((n) => n + 1);
        });
        return;
      }
      setDetailVersion((n) => n + 1);
    },
    [runScan],
  );

  const runJob = useCallback(
    (spec: PlanSpec, plan: InstallPlan, confirmation: Confirmation) => {
      if (job?.phase === "running") return;
      const id = ++jobToken.current;
      dispatchJob({ type: "start", id, spec, plan, at: Date.now() });
      setConfirm(null);
      setPage("job");
      announce(plan.dryRun ? tr.app.checkStarted : tr.app.jobStarted);
      const onEvent = (event: JobEvent) => {
        dispatchJob({ type: "event", id, event, at: Date.now() });
        if (event.kind === "started") setLatestJob(event.data.jobId);
        if (event.kind === "itemDone") {
          const item = plan.items[event.data.item];
          if (item !== undefined) announce(`${item.title}: ${outcomeMeta(event.data.outcome, item.kind).label}.`);
        }
      };
      api.executePlan(confirmation, onEvent).then(
        (summary) => {
          if (id !== jobToken.current) return;
          setLatestJob(summary.jobId);
          dispatchJob({ type: "finished", id, summary, at: Date.now() });
          afterJob(plan, summary.outcomes);
        },
        (error: unknown) => {
          if (id !== jobToken.current) return;
          dispatchJob({ type: "failed", id, error: toAppError(error), at: Date.now() });
          afterJob(plan, null);
        },
      );
    },
    [job, announce, afterJob],
  );

  // Cancel needs the job ID, which comes with the first event: send it once both are there.
  useEffect(() => {
    if (job === null || job.cancel !== "requested" || job.jobId === null || cancelInFlight.current) return;
    const { id, jobId } = job;
    cancelInFlight.current = true;
    api.cancelJob(jobId).then(
      () => {
        cancelInFlight.current = false;
        dispatchJob({ type: "cancelSent", id, ok: true });
      },
      () => {
        cancelInFlight.current = false;
        dispatchJob({ type: "cancelSent", id, ok: false });
      },
    );
  }, [job]);

  // The end of a job is announced once.
  const announcedJob = useRef(0);
  useEffect(() => {
    if (job === null || job.phase === "running" || announcedJob.current === job.id) return;
    announcedJob.current = job.id;
    announce(`${jobTitle(job)}. ${jobEnding(job)}`);
  }, [job, announce]);

  const closeJob = useCallback(() => {
    dispatchJob({ type: "dismiss" });
    setPage("updates");
  }, []);

  // Why each action cannot run now ----------------------------------------------------------

  // Why a search cannot start now; the header shows it as the button's tooltip.
  let searchBlocked: string | null = null;
  if (system?.readOnly) searchBlocked = tr.app.readOnlySearch;
  else if (jobRunning) searchBlocked = JOB_RUNS;
  else if (scanning) searchBlocked = tr.common.scanRuns;
  else if (scan.state !== "ready") searchBlocked = tr.app.afterScan;
  else if (catalogCheck !== null) searchBlocked = tr.app.catalogChecking;

  const catalogOn = isSourceEnabled(
    "microsoft-update-catalog",
    settings.state === "ready" ? settings.value : null,
    sourceList ?? [],
  );
  let deeperBlocked: string | null = searchBlocked;
  if (deeperBlocked === null && searching) deeperBlocked = tr.common.searchRuns;
  if (deeperBlocked === null && settings.state === "ready" && !catalogOn) {
    deeperBlocked = tr.app.catalogOff;
  }

  // Opening a device the Catalog has not reached yet checks it there, once per scan.
  const pendingId = shownView?.check === "catalogPending" ? shownView.device.id : null;
  const canCheckCatalog = deeperBlocked === null && catalogCheck === null && !jobRunning;
  useEffect(() => {
    if (pendingId === null || !canCheckCatalog || catalogTried.current.has(pendingId)) return;
    checkInCatalog(pendingId);
  }, [pendingId, canCheckCatalog, checkInCatalog]);

  // A managed PC only reports (D9); a read-only one shows the inventory only (D15).
  const installHidden = system === null || system.managed || system.readOnly;
  let installBlocked: string | null = null;
  if (jobRunning) installBlocked = JOB_RUNS;
  else if (searching) installBlocked = tr.common.searchRuns;
  else if (catalogCheck !== null) installBlocked = tr.app.catalogChecking;
  else if (scanning) installBlocked = tr.common.scanRuns;
  // A found update installs on its own once no scan, search or job runs.
  const autoInstall = autoInstallReady(appUpdate, autoUpdate, installBlocked !== null);
  useEffect(() => {
    if (autoInstall) installUpdate();
  }, [autoInstall, installUpdate]);
  const historyBlocked = system?.readOnly
    ? tr.app.readOnlyChanges
    : jobRunning
      ? JOB_RUNS
      : scanning
        ? tr.common.scanRuns
        : null;

  const candidateActions = useMemo<CandidateActions | null>(
    () =>
      installHidden || shownView === null
        ? null
        : {
            picked: picked.get(shownView.device.id) ?? null,
            onPick: (c: DriverCandidate, checked: boolean) => setPicked((p) => pickCandidate(p, c.deviceId, c.id, checked)),
            onCheck: (c: DriverCandidate) => openConfirm({ kind: "install", candidates: [c.id], check: true }),
            blocked: installBlocked,
          },
    [installHidden, shownView, picked, installBlocked, openConfirm],
  );

  const driverActions = useMemo<DriverActions | null>(
    () =>
      installHidden
        ? null
        : {
            blocked: installBlocked,
            onRemove: (device: DeviceId) => openConfirm({ kind: "remove", device }),
            onReinstall: (device: DeviceId) => openConfirm({ kind: "reinstall", device }),
          },
    [installHidden, installBlocked, openConfirm],
  );

  const historyActions = useMemo<HistoryEntryActions>(
    () => ({
      blocked: historyBlocked,
      onRollback: (entry: HistoryEntry) => openConfirm({ kind: "rollback", historyId: entry.id }),
      onDeleteBackup: (entry: HistoryEntry) => openConfirm({ kind: "deleteBackup", historyId: entry.id }),
      onSelectDevice: selectFromDetail,
      isListed: (id: DeviceId) => byId.has(id),
    }),
    [historyBlocked, openConfirm, selectFromDetail, byId],
  );

  const pickFromList = useCallback(
    (id: DeviceId, checked: boolean) => {
      const view = byId.get(id);
      if (view !== undefined) setPicked((p) => pickRow(p, view, checked));
    },
    [byId],
  );
  const pickedIds = useMemo(() => new Set(picked.keys()), [picked]);
  const installSelected = useCallback(() => {
    const candidates = pickedCandidates(picked, merged ?? []);
    if (candidates.length > 0) openConfirm({ kind: "install", candidates, check: false });
  }, [picked, merged, openConfirm]);

  // A check of the whole PC ends with every driver it can install ticked: what most people
  // want, one confirmation away. Once per run, and never over a choice already made.
  const sections = useMemo(() => updateSections(listedDevices ?? NO_DEVICES), [listedDevices]);
  const pickedRun = useRef(0);
  useEffect(() => {
    if (run === null || run.phase !== "finished" || run.scope.kind !== "all" || pickedRun.current === run.id) return;
    if (installHidden || listedDevices === null) return;
    pickedRun.current = run.id;
    setPicked((p) => (p.size === 0 ? pickAll(p, listedDevices) : p));
  }, [run, installHidden, listedDevices]);
  const pickAllListed = useCallback(() => {
    if (listedDevices !== null) setPicked((p) => pickAll(p, listedDevices));
  }, [listedDevices]);

  // The assistant (D45) ---------------------------------------------------------------------

  const assistantEnabled =
    settings.state === "ready"
      ? settings.value.assistant.enabled
      : assistantStatus.state === "ready" && assistantStatus.value.enabled;
  const assistantBusy = conversation.active !== null;

  const sendToAssistant = useCallback(
    (message: string) => {
      const text = message.trim();
      if (assistantBusy || text === "") return;
      const id = ++chatToken.current;
      const about = assistantContext;
      dispatchChat({ type: "send", id, text, about });
      setDraft("");
      // The device goes with this message only; the conversation remembers it from here.
      setAssistantContext(null);
      setResetError(null);
      announce(tr.assistant.announceSent);
      api
        .assistantSend({ message: text, deviceId: about?.id ?? null }, (event) => dispatchChat({ type: "event", id, event }))
        .then(
          () => dispatchChat({ type: "ended", id }),
          (error: unknown) => dispatchChat({ type: "failed", id, error: toAppError(error) }),
        );
    },
    [assistantBusy, assistantContext, announce],
  );

  const stopAssistant = useCallback(() => {
    const id = conversation.active;
    if (id === null) return;
    dispatchChat({ type: "stopping", id });
    // The reply ends with `finished` (cancelled) or the command's return; a failed cancel
    // leaves it running, and the reply still ends on its own.
    api.assistantCancel().catch(() => undefined);
  }, [conversation.active]);

  const resetAssistant = useCallback(() => {
    if (assistantBusy || resetting) return;
    setResetting(true);
    setResetError(null);
    api.assistantReset().then(
      (status) => {
        setAssistantStatus({ state: "ready", value: status });
        dispatchChat({ type: "reset" });
        setResetting(false);
        announce(tr.assistant.announceReset);
      },
      (error: unknown) => {
        setResetError(toAppError(error));
        setResetting(false);
      },
    );
  }, [assistantBusy, resetting, announce]);

  // The end of each reply is announced once; the text itself is read from the conversation.
  const announcedReply = useRef(0);
  useEffect(() => {
    const last = conversation.turns[conversation.turns.length - 1];
    if (last?.kind !== "assistant" || last.reply.phase === "streaming" || announcedReply.current === last.id) return;
    announcedReply.current = last.id;
    const { reply } = last;
    if (reply.error !== null) announce(tr.assistant.announceFailed(reply.error.message));
    else announce(stopText(reply.stop) ?? tr.assistant.announceReplied);
  }, [conversation, announce]);

  // A suggestion opens the same confirmation as the install button or a Check: plan_install
  // with its candidates and the dry-run choice, then ConfirmPlan. Nothing runs from the panel.
  const suggestionActions = useMemo<SuggestionActions | null>(
    () =>
      installHidden
        ? null
        : {
            blocked: installBlocked,
            onReview: (suggestion) => {
              const spec = suggestionPlan(suggestion);
              if (spec !== null) openConfirm(spec);
            },
          },
    [installHidden, installBlocked, openConfirm],
  );

  const runDevice =
    run === null || run.scope.kind === "all"
      ? null
      : (() => {
          const v = byId.get(run.scope.id);
          return v === undefined ? tr.app.aDevice : displayName(v.device);
        })();
  const deeperRunning = searching && run?.scope.kind === "device" && run.scope.id === selectedId;

  // The page in the main area, when it is not one of the two device lists.
  let pane = null;
  let paneLabel = "";
  if (page === "settings") {
    paneLabel = tr.app.paneSettings;
    pane = (
      <SettingsView
        sources={sources}
        settings={settings}
        allowlist={allowlist}
        system={system}
        searching={searching}
        saving={saving}
        languageBlocked={searching ? tr.common.searchRuns : jobRunning ? JOB_RUNS : null}
        saveError={saveError}
        onChange={changeSettings}
        onShowNotice={() => setNotice({ open: true, pending: null, saving: false, error: null })}
        assistantStatus={assistantStatus}
        onAssistantStatus={(value) => setAssistantStatus({ state: "ready", value })}
        onRetryAssistantStatus={() => setAssistantAttempt((n) => n + 1)}
        focusAssistant={settingsAtAssistant}
        appUpdate={appUpdate}
        updateBlocked={installBlocked}
        onCheckUpdate={checkUpdate}
        onInstallUpdate={installUpdate}
      />
    );
  } else if (page === "assistant") {
    paneLabel = tr.assistant.name;
    pane = (
      <AssistantView
        status={assistantStatus}
        enabled={assistantEnabled}
        conversation={conversation}
        draft={draft}
        onDraftChange={setDraft}
        context={assistantContext}
        onRemoveContext={() => setAssistantContext(null)}
        onSend={sendToAssistant}
        onStop={stopAssistant}
        onReset={resetAssistant}
        resetting={resetting}
        resetError={resetError}
        onShowSettings={showAssistantSettings}
        onRetryStatus={() => setAssistantAttempt((n) => n + 1)}
        suggestionActions={suggestionActions}
      />
    );
  } else if (page === "history") {
    paneLabel = tr.app.paneHistory;
    pane = (
      <History
        key={historyView.key}
        initialTab={historyView.tab}
        version={historyVersion}
        latestJob={latestJob}
        names={names}
        deviceName={deviceName}
        {...historyActions}
      />
    );
  } else if (page === "job" && job !== null) {
    paneLabel = tr.app.paneJob;
    pane = (
      <Progress
        job={job}
        deviceName={deviceName}
        onCancel={() => dispatchJob({ type: "cancelRequested", id: job.id })}
        onClose={closeJob}
        onShowHistory={() => showHistory("changes")}
        onPlanAgain={(spec) => {
          closeJob();
          openConfirm(spec);
        }}
      />
    );
  }

  // What the side panel holds; `null` leaves it to the die and the PC's plate.
  let panel = null;
  let panelLabel = "";
  if (listsDevices(page) && overviewOpen) {
    panelLabel = tr.app.paneOverview;
    panel = (
      <SystemOverview
        system={system}
        systemFailed={systemFailed}
        scan={listedScan}
        scanning={scanning}
        run={run}
        names={names}
        runDevice={runDevice}
      />
    );
  } else if (listsDevices(page) && shownView !== null) {
    panelLabel = tr.app.paneDevice;
    panel = (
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
        names={names}
        deeperBlocked={deeperBlocked}
        deeperRunning={deeperRunning}
        catalogChecking={catalogCheck === shownView.device.id}
        onSearchDeeper={() => requestSearch({ kind: "device", id: shownView.device.id })}
        allowlist={allowlist.state === "ready" ? allowlist.value : []}
        onOpenLink={openLink}
        candidateActions={candidateActions}
        driverActions={driverActions}
        historyActions={historyActions}
        onShowHistory={() => showHistory("changes")}
        onAskAssistant={
          assistantEnabled
            ? () => {
                setAssistantContext({ id: shownView.device.id, name: displayName(shownView.device) });
                setPage("assistant");
              }
            : null
        }
      />
    );
  }

  const checkPercent = searching && run?.scope.kind === "all" ? runPercent(run) : null;
  // The bond pads around the die light up with whatever runs.
  let progress = 1;
  if (jobRunning && job !== null) progress = job.items.filter((i) => i.outcome !== null).length / Math.max(1, job.items.length);
  else if (searching && run !== null) progress = runPercent(run) / 100;

  return (
    <LucideProvider size={16} strokeWidth={1.75}>
      <div className="app">
        <Header
          tab={page === "job" ? null : page}
          onTab={openTab}
          updateCount={sections.installable.length + sections.windowsUpdate.length}
          percent={checkPercent}
          assistantBusy={assistantBusy}
          scanBlocked={jobRunning ? JOB_RUNS : null}
          scanning={scanning}
          onScan={rescan}
          searching={searching}
          searchBlocked={searchBlocked}
          searchingDepth={searching && run?.scope.kind === "all" ? run.scope.depth : null}
          onSearch={(depth) => requestSearch({ kind: "all", depth })}
        />
        <div className="banners">
          {system?.managed ? (
            <Banner icon={Building}>
              {tr.app.managed}
            </Banner>
          ) : null}
          {system?.readOnly ? (
            <Banner icon={Info}>{tr.app.readOnly}</Banner>
          ) : null}
          {linkError === null ? null : (
            <Banner icon={CircleExclamationPoint}>{tr.app.linkFailed(linkError.message)}</Banner>
          )}
          {job === null || page === "job" ? null : (
            <JobStrip job={job} onShow={() => setPage("job")} onDismiss={() => dispatchJob({ type: "dismiss" })} />
          )}
          {updateDismissed || !updateShownInStrip(appUpdate) ? null : (
            <UpdateStrip
              update={appUpdate}
              blocked={installBlocked}
              auto={autoUpdate}
              onInstall={installUpdate}
              onDismiss={() => setUpdateDismissed(true)}
            />
          )}
          {/* A check of the whole PC reports on the Updates page itself. */}
          {run === null || run.scope.kind === "all" || search.dismissed ? null : (
            <SearchStrip
              run={run}
              names={names}
              deviceName={runDevice}
              onShowReport={showSystem}
              onDismiss={() => dispatch({ type: "dismiss" })}
              onStop={stopSearch}
              onRestart={() => requestSearch(run.scope)}
              restartBlocked={searchBlocked}
            />
          )}
        </div>
        <main
          className={panel === null ? "workspace" : "workspace is-open"}
          onKeyDown={(e) => {
            if (e.key !== "Escape" || e.defaultPrevented || panel === null) return;
            e.preventDefault();
            closePanel();
          }}
        >
          <Updates
            ref={updatesPage}
            hidden={page !== "updates"}
            scan={listedScan}
            scanning={scanning}
            onRescan={rescan}
            sections={sections}
            run={run}
            names={names}
            onSearch={(depth) => requestSearch({ kind: "all", depth })}
            searchBlocked={searchBlocked}
            onStop={stopSearch}
            onShowReport={showSystem}
            readOnly={system?.readOnly ?? false}
            onShowDevices={() => setPage("devices")}
            selectedId={overviewOpen ? null : selectedId}
            onSelect={selectFromList}
            picked={picked}
            onPick={pickFromList}
            onPickAll={pickAllListed}
            onClearPicked={() => setPicked(NOTHING_PICKED)}
            onInstall={installSelected}
            installHidden={installHidden}
            installBlocked={installBlocked}
          />
          <Devices
            ref={devices}
            hidden={page !== "devices"}
            scan={listedScan}
            scanning={scanning}
            searching={searching}
            includeNotPresent={includeNotPresent}
            onIncludeNotPresentChange={changeIncludeNotPresent}
            showHidden={showHidden}
            onShowHiddenChange={changeShowHidden}
            showLeftOut={showLeftOut}
            onShowLeftOutChange={setShowLeftOut}
            hiddenCount={hiddenCount}
            selectedId={overviewOpen ? null : selectedId}
            onSelect={selectFromList}
            onRescan={rescan}
            picked={pickedIds}
            onPick={pickFromList}
            onClearPicked={() => setPicked(NOTHING_PICKED)}
            onPickAll={pickAllListed}
            onInstallSelected={installSelected}
            installHidden={installHidden}
            installBlocked={installBlocked}
          />
          {pane === null ? null : (
            <section className="pane page-pane" aria-label={paneLabel}>
              {pane}
            </section>
          )}
          <aside
            ref={detailPane}
            className="pane side"
            aria-label={panel === null ? tr.common.thisPc : panelLabel}
          >
            <div className="side-stage on-stage">
              <Die
                devices={listedDevices ?? NO_DEVICES}
                focus={panel === null || overviewOpen ? null : selectedId}
                progress={progress}
                onSelect={selectFromDie}
              />
              {panel === null ? null : (
                <button type="button" className="icon-button side-close" title={tr.common.close} aria-label={tr.common.close} onClick={closePanel}>
                  <X size={18} />
                </button>
              )}
            </div>
            {panel === null ? (
              <div className="side-plate on-stage">
                <HomePlate system={system} devices={listedDevices} searching={searching} onShowSystem={showSystem} onFilter={filterDevices} />
              </div>
            ) : (
              panel
            )}
          </aside>
        </main>
        <PrivacyNotice
          open={notice.open}
          sources={sourceList ?? []}
          settings={settings.state === "ready" ? settings.value : null}
          saving={notice.saving}
          error={notice.error}
          startsSearch={notice.pending !== null}
          onAccept={acceptNotice}
          onClose={() => setNotice((n) => (n.saving ? n : NOTICE_CLOSED))}
          onReviewSources={() => {
            setNotice(NOTICE_CLOSED);
            showSources();
          }}
        />
        {confirm === null ? null : (
          <ConfirmPlan
            key={confirm.key}
            spec={confirm.spec}
            defaultDryRun={settings.state === "ready" ? settings.value.defaultDryRun : false}
            fetchPlan={fetchPlan}
            deviceName={deviceName}
            onConfirm={runJob}
            onClose={() => setConfirm(null)}
          />
        )}
        {/* Progress for screen readers: a search's start, each source, its end; a job's items and end. */}
        <p className="sr-only" role="status">
          {announcement}
        </p>
      </div>
    </LucideProvider>
  );
}
