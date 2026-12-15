// English text: the update search (the strip under the header, each source's state, the
// summary), the sources as listed, and the privacy notice. See ./index.ts.
import { count } from "./util";

export const search = {
  // The strip.
  stripLabel: "Update search",
  sourcesLabel: "Sources",
  titleRunning: { quick: "Quick check running", detailed: "Detailed check running" },
  titleRunningDevice: (name: string) => `Searching deeper for ${name}`,
  titleFailed: "The search stopped",
  titleFinished: { quick: "Quick check finished", detailed: "Detailed check finished" },
  titleFinishedDevice: (name: string) => `Deeper search for ${name} finished`,
  // Not "finished": some answers are not final (D40).
  titleEnded: { quick: "Quick check ended", detailed: "Detailed check ended" },
  quickHint: "The quick check looked at often updated devices; run the Detailed check for every device.",
  titleEndedDevice: (name: string) => `Deeper search for ${name} ended`,
  waiting: "Waiting for the first results. Nothing is downloaded or installed.",
  soFar: (n: number) => `Results so far for ${count(n, "device")}. Nothing is downloaded or installed.`,
  showReport: "Show report",
  stop: "Stop",
  stopping: "Stopping…",
  restart: "Start again",
  titleStopped: "Search stopped",
  percent: (n: number) => `${n}%`,
  progressLabel: "Search progress",
  closeSummary: "Close the search summary",

  // One source's state.
  running: "Searching…",
  failed: "Failed",
  failedWith: (detail: string) => `Failed: ${detail}`,
  skipped: "Skipped",
  skippedWith: (detail: string) => `Skipped: ${detail}`,
  didNotFinish: "Did not finish",
  cancelled: "cancelled",
  outOfTime: "out of time",
  stopped: (why: string) => `Stopped, ${why}`,
  stoppedMissed: (why: string, n: number) => `Stopped, ${why}: ${count(n, "device")} not reached`,
  quickCatalog: (done: number, left: number) =>
    `${count(done, "device")} checked; the other ${count(left, "device")} are checked when opened`,
  incomplete: "Incomplete",
  incompleteFor: (n: number) => `Incomplete for ${count(n, "device")}`,
  done: "Done",
  doneFor: (n: number) => `Done, ${count(n, "device")}`,
  doneNewestOnly: (n: number, newest: number) =>
    `Done, ${count(n, "device")}; only the newest results for ${count(newest, "device")}`,

  // The sentence once the search has ended.
  took: (duration: string) => `Took ${duration}. `,
  searchFailed: "The search failed.",
  keptBefore: (n: number) => `Before the search stopped, results came for ${count(n, "device")}.`,
  noSource: "No source was asked: every suitable source is turned off.",
  complete: "Every source finished for every device it was asked about.",
  completeQuickCatalog: (n: number) =>
    `The often updated devices were checked. The ${count(n, "device")} the Microsoft Update Catalog did not reach are checked there when opened.`,
  finishedNames: (names: string) => `${names} finished. `,
  shortNames: (names: string) => `${names} did not finish for every device, so some answers are not final.`,
  /** The last word of a list of names: "Dell, HP and Lenovo". */
  and: "and",

  // Sources.
  localFolder: "A folder you choose",
  kindNetwork: "Searched over the network",
  kindLinkOut: "Vendor pages",
  kindLocal: "On this PC",
  purposeMetadata: "Search data",
  purposeDownload: "Downloads",
  purposeLinkOut: "Vendor page",

  // The privacy notice.
  noticeTitleAccepted: "What a search sends",
  noticeTitleFirst: "Before the first search",
  noticeLead:
    "A search asks the enabled sources whether newer drivers exist for your devices. It downloads and installs nothing. This is what each source receives:",
  noticeEmpty: "Every source is off, so a search asks nothing. Turn on a source in Settings.",
  noticeFootBefore: "You can turn off any source in ",
  noticeFootLink: "Settings",
  noticeFootAfter: ", where you can also see every address the app can connect to.",
  notNow: "Not now",
  saving: "Saving…",
  acceptAndSearch: "Accept and search",
  accept: "Accept",
} as const;
