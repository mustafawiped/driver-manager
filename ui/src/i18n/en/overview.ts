// English text: the "This PC" overview and the PC labels in lib/system.ts. See ./index.ts.
import { formatCount } from "../locale";
import { count } from "./util";

export const overview = {
  readingDevices: "Reading devices from Windows…",
  noSystem: "Windows reported no details about this PC.",
  alsoReportedAs: "Also reported as: ",

  // Sections and their rows.
  system: "System",
  board: "Motherboard",
  firmware: "Firmware",
  windows: "Windows",
  policy: "Policy",
  manufacturer: "Manufacturer",
  productName: "Product name",
  version: "Version",
  sku: "SKU",
  family: "Family",
  formFactor: "Form factor",
  product: "Product",
  biosVersion: "BIOS version",
  releaseDate: "Release date",
  displayVersion: "Display version",
  nativeArch: "Native architecture",
  processArch: "Process architecture",
  memoryIntegrity: "Memory integrity",

  // Form factors.
  desktop: "Desktop",
  portable: "Portable",
  allInOne: "All-in-one",
  server: "Server",

  // The Policy section. Labels fit the 200px label column on one line.
  managed: "Managed by your organization",
  wuDrivers: "Windows Update drivers",
  wsusServer: "WSUS server",
  wuOnline: "Online Windows Update",
  driversFrom: "Driver update source",
  searchOrder: "Driver search order",
  installRestrictions: "Device install restrictions",
  attestationSigned: "Attestation-signed packages",
  notSet: "Not set",
  set: "Set",
  allowed: "Allowed",
  notAllowed: "Not allowed",
  excluded: "Excluded",
  blocked: "Blocked",
  adminOnly: "Read-only. Only an administrator can change it.",
  // The "Specify search order for device driver source locations" policy value.
  orderNever: "Windows Update is never searched",
  orderAlways: "Windows Update is always searched",
  orderIfNeeded: "Windows Update is searched only if needed",
  orderValue: (value: number) => `Value ${value}`,

  // The last search's report.
  lastSearch: "Last search",
  lastSearchFor: (device: string) => `Last search: ${device}`,
  noReport: "No report: the search ended before this source finished.",
  devices: "Devices",
  results: "Results",
  resultsFound: (results: number, candidates: number) =>
    `${count(results, "result")} found, ${count(candidates, "candidate")} left after screening`,
  catalogQueries: "Catalog queries",
  queriesSent: (n: number) => `${formatCount(n)} sent`,
  queriesCached: (n: number) => `, ${formatCount(n)} answered from the cache`,
  queriesCapped: (n: number) => `, ${formatCount(n)} capped at ${formatCount(1000)} rows`,
  time: "Time",
  dataAsOf: "Data as of",
  notReported: "Not reported",
  wentBack: "Older than data this source gave before. The results are shown as the source gave them.",
  asked: (n: number) => `Asked about ${count(n, "device")}`,
  allComplete: "all complete",
  newestOnly: (n: number) =>
    `${count(n, "device")} over the Catalog's ${formatCount(1000)}-result cap; the newest results were checked`,
  countComplete: "complete",
  countIncomplete: "incomplete",
  countFailed: "failed",
  countNotReached: "not reached",
  countCheckedWhenOpened: "checked when opened",
} as const;
