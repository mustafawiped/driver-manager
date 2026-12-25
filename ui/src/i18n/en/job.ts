// English text: a running or ended job (lib/job.ts, Progress, JobStrip). See ./index.ts.
import { formatCount, formatDecimal } from "../locale";
import { count } from "./util";

export const job = {
  // Each stage as a plain phrase.
  stage: {
    downloading: "Downloading",
    verifying: "Checking the download's size, hash and signature",
    extracting: "Opening the package",
    verifyingCatalog: "Checking the driver's catalog signature",
    ranking: "Asking Windows how it ranks the driver",
    awaitingElevation: "Waiting for your permission in the Windows prompt",
    staging: "The helper program copies the package and checks it again",
    creatingRestorePoint: "Creating a restore point",
    backingUp: "Saving the current driver",
    installing: "Installing",
    finalizing: "Finishing",
  },
  // "installing", for a removal and a reinstall.
  stageRemoving: "Removing",
  stageReinstalling: "Reinstalling",
  stageNoteElevation:
    "Windows asks whether the app's helper program may make changes. The helper program then shows the changes in its own window. Nothing changes until you confirm there too.",
  stageNoteStaging: "Next comes the helper program's own confirmation. If you cancel there, nothing changes.",

  // Outcomes.
  usesNewDriver: (n: number) => `${count(n, "device")} now ${n === 1 ? "uses" : "use"} the new driver.`,
  alsoMoved: (n: number) => `Windows moved ${count(n, "more device", "more devices")} to this driver.`,
  otherChanged: (n: number) => `${count(n, "more device", "more devices")} changed.`,
  wouldAlsoUpdate: (n: number) => `It would also update ${count(n, "more device", "more devices")}.`,
  checkDetail: (verdict: string, signature: string) => `${verdict}. Signature: ${signature}.`,
  outcomeBackupDeleted: "Backup deleted",
  outcomeInstalled: "Installed",
  outcomeRolledBack: "Rolled back",
  outcomeRemoved: "Removed",
  outcomeReinstalled: "Reinstalled",
  outcomeCheckPassed: "Check passed",
  outcomeCheckedNoUpdate: "Checked: not an update",
  outcomeBlocked: "Blocked",
  outcomeFailed: "Failed",
  outcomeSkipped: "Skipped",
  outcomeCancelled: "Cancelled",
  cancelledDetail: "Nothing changed for this item.",
  /** "2 installed": an outcome label, counted. */
  counted: (n: number, label: string) => `${formatCount(n)} ${label}`,
  notDoneCount: (n: number) => `${formatCount(n)} not done`,

  // The view's title.
  titleChecking: (n: number) => `Checking ${count(n, "driver")}`,
  titleCheckEnded: "Check finished",
  titleInstalling: (n: number) => `Installing ${count(n, "driver")}`,
  titleInstallEnded: "Install finished",
  titleRollingBack: "Rolling back",
  titleRollbackEnded: "Rollback finished",
  titleDeletingBackup: "Deleting the backup",
  titleDeleteEnded: "Backup deletion finished",
  titleRemoving: "Removing the driver",
  titleRemoveEnded: "Removal finished",
  titleReinstalling: "Reinstalling the driver",
  titleReinstallEnded: "Reinstall finished",

  // The ending.
  stopped: "The job stopped.",
  restoreReused: (n: number) => `Instead of creating a new restore point, Windows kept the recent point #${n}.`,
  restoreCreated: (n: number) => `Restore point #${n} was created first.`,
  nothingChanged: "Nothing changed on this PC.",

  // Job-wide failures.
  failElevationDenied: "Windows did not get permission to make changes, so nothing changed.",
  failCancelled: "The job was cancelled before anything not listed below changed.",
  failPlanChanged:
    "Something changed after the plan was shown, so the app stopped without changing anything. Plan again to see the current changes.",
  failBusy: "Another job is running. Try again when it finishes.",
  failRestoreDisabled:
    "Windows could not create a restore point and you did not allow continuing without one, so nothing changed.",
  failRestoreFailed:
    "The restore point could not be created and you did not allow continuing without one, so nothing changed.",

  // Sizes: "12.4 MB / 48.0 MB".
  bytesOf: (done: string, total: string) => `${done} / ${total}`,
  bytes: (n: number) => `${formatCount(n)} B`,
  kilobytes: (n: number) => `${formatCount(n)} KB`,
  megabytes: (n: number) => `${formatDecimal(n, 1)} MB`,
  gigabytes: (n: number) => `${formatDecimal(n, 2)} GB`,

  // The Progress view.
  paneLabel: "Job status",
  subDryRun: "Dry run: the packages are downloaded and checked. Nothing changes on this PC.",
  subRunning: "During the job, Windows' permission prompt and the helper program's own window open.",
  subEnded: "The job finished.",
  took: (duration: string) => `The job took ${duration}.`,
  cancellingNote: "Cancelling… The job stops before the next change.",
  starting: "Starting…",
  working: "Working…",
  cancelFailed: "The cancel request did not reach the job. Try again.",
  cancelTitle: "Stops before the next step that changes this PC",
  cancelling: "Cancelling…",
  cancel: "Cancel",
  planAgain: "Plan again",
  showHistory: "Show history",
  restart: "Restart Windows to finish. The app never restarts it for you.",
  itemsOne: "Item",
  items: (n: number) => `Items (${formatCount(n)})`,
  messages: "Messages",
  noMessagesYet: "No messages yet.",
  noMessages: "The job sent no messages.",
  levelWarning: "Warning",
  levelError: "Error",
  logFoot: "Every message is also in the Log tab of History.",
  itemNotDone: "Not done",
  itemWaiting: "Waiting",
  itemFinal: "A security check refused this. This decision cannot be overridden.",
  downloadOf: (title: string) => `Download of ${title}`,

  // The strip under the header.
  stripWorking: "Working",
  stripDetail: (stage: string, done: number, total: number) =>
    `${stage}. ${formatCount(done)} of ${formatCount(total)} done.`,
  stripLabel: "Install job",
  showProgress: "Show progress",
  closeSummary: "Close the job summary",
} as const;
