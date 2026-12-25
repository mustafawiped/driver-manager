// English text: the History view, its entries and the Log tab (lib/history.ts). See ./index.ts.

export const history = {
  // What an entry did.
  actionInstall: "Installed",
  actionRollback: "Rolled back",
  actionVendorInstall: "Ran the vendor's installer",
  actionBackupDeleted: "Deleted a backup",
  actionRemove: "Removed the driver",
  actionReinstall: "Reinstalled",

  // Rollback availability, derived from later entries.
  onlyInstallRollsBack: "Only an install or a removal can be rolled back.",
  rolledBackOn: (at: string) => `Rolled back on ${at}.`,
  backupDeletedOn: (at: string) => `Its backup was deleted on ${at}.`,

  // The outcome written with an entry.
  outcomeDone: "Done",
  outcomeSucceeded: "Succeeded",
  outcomeDryRun: "Dry run",
  outcomeBlocked: "Blocked",
  outcomeFailed: "Failed",
  outcomeSkipped: "Skipped",
  outcomeCancelled: "Cancelled",

  // The Log tab's filters.
  latestJob: "Latest job",
  jobChoice: (at: string, action: string, device: string) => `${at}: ${action}, ${device}`,
  levelInfo: "Info",
  levelWarning: "Warning",
  levelError: "Error",
  filterAll: "All",
  filterWarn: "Warnings and errors",
  filterError: "Errors",

  // System Protection.
  restoreNewest: (at: string) => `The newest restore point is from ${at}.`,
  restoreOn: "On",
  restoreOff: "Off",
  restoreOffNote:
    "Windows cannot create restore points. The app never turns System Protection on; you can turn it on in System Properties > System Protection.",
  restoreUnknownNote: "The app cannot know this without administrator rights; the helper program finds out when it tries.",
  restorePoints: "Restore points",

  // The view.
  title: "History",
  sub: "Every driver change this app made and what it logged meanwhile.",
  tabChanges: "Changes",
  tabLog: "Log",
  systemProtection: "System Protection",
  reading: "Reading…",
  restoreReadError: "The restore point status could not be read.",
  changes: "Changes",
  readingHistory: "Reading the history…",
  historyReadError: "The history could not be read.",
  empty: "This app has not installed or rolled back any driver yet.",
  lead: "Newest first. History is never rewritten: a rollback or a deleted backup is an entry of its own.",

  // The Log tab.
  job: "Job",
  everyJob: "All jobs",
  device: "Device",
  everyDevice: "All devices",
  show: "Show",
  logLead:
    "The logs of the app and the helper program, newest first. Device IDs in them are shortened, so no serial number shows.",
  readingLog: "Reading the log…",
  logReadError: "The log could not be read.",
  noRecords: "The log has no records for this choice.",
  noRecordsAtLevel: "No records at this level. Choose “All” to see the rest.",
  logRecords: "Log records",
  showOlder: "Show older records",
  openLogsFolder: "Open the logs folder",
  folderError: (message: string) => `The folder could not open. ${message}`,

  // One entry.
  before: "Before",
  after: "After",
  noDriver: "No driver",
  notRecorded: "Not recorded",
  undid: "Undid",
  backupOf: "Backup of",
  revertedOn: (action: string, at: string) => `${action}, ${at}`,
  source: "Source",
  driverStoreName: "Driver Store name",
  restorePoint: "Restore point",
  why: "Why",
  rollback: "Rollback",
  available: "Available",
  backup: "Backup",
  deleted: "Deleted",
  rollbackTitle: "Plans the rollback and shows it for your confirmation",
  rollbackButton: "Roll back",
  deleteBackupTitle: "Deletes the saved copy of the previous driver after your confirmation",
  deleteBackupButton: "Delete backup",
  showLog: "Show log",
} as const;
