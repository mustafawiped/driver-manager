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
  searchButton: "Search for updates",
  searchTitle: "Asks the enabled sources whether newer drivers exist. Nothing is downloaded or installed.",
} as const;
