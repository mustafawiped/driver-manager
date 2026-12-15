// English text: the app frame (header, banners, pane names, announcements, why an action
// waits). See ./index.ts.
import { common } from "./common";

export const app = {
  // Pane names (the detail pane's accessible label).
  paneSettings: "Settings",
  paneHistory: "History",
  paneJob: "Job status",
  paneOverview: common.thisPc,
  paneDevice: "Device details",
  /** Stands in for the name of a device a deeper search is for, when it left the list. */
  aDevice: "a device",

  // Screen-reader announcements.
  searchStarted: "Search started.",
  deeperStarted: "Deeper search started.",
  searchStopped: "Search stopped.",
  checkStarted: "Check started.",
  jobStarted: "Job started.",

  // Why an action cannot run now (disabled controls' tooltips).
  readOnlySearch: "This PC is not x64, so the app only shows the inventory.",
  readOnlyChanges: "This PC is not x64, so the app changes nothing.",
  afterScan: "Available after a successful scan.",
  catalogOff: "To search deeper, turn on the Microsoft Update Catalog in Settings.",
  catalogChecking: "A device is being checked in the Microsoft Update Catalog.",

  /** Accepting the privacy notice when the settings could not be read. */
  settingsUnread: "The settings could not be read, so your answer cannot be saved. Try again a little later.",
  /** The IPC bridge itself failed (not an error from the backend). */
  requestFailed: "The app could not complete this request.",

  // Banners.
  managed: "Your organization manages driver updates on this PC. This app only reports what it finds.",
  readOnly: "This PC is not x64. The app runs read-only and only shows the inventory.",
  linkFailed: (message: string) => `The page could not open. ${message}`,

  // Header.
  overviewTitle: "Show an overview of this PC",
  history: "History",
  historyTitle: "Every driver change, rollback and the log",
  settings: "Settings",
  settingsTitle: "Sources, privacy, installs, the allow-list and logs",
  scanning: "Scanning…",
  scanAgain: "Scan again",
  searching: "Searching…",
  quickCheck: "Quick check",
  quickCheckTitle:
    "Looks only at often updated devices (graphics, audio, network, Bluetooth, camera, vendor system drivers); up to 5 minutes. Devices the Microsoft Update Catalog does not reach are checked when opened. Nothing is downloaded or installed.",
  detailedCheck: "Detailed check",
  detailedCheckTitle:
    "Looks at every device, those on Windows' generic drivers too; does not ask again for devices checked today or yesterday (except often updated ones). It has no time limit: it runs until every source finishes or you stop it. Nothing is downloaded or installed.",
} as const;
