// English text: a device's driver search results, the verdicts, trust tiers, risks and the
// reasons no driver is offered (lib/search.ts, components/SearchResults.tsx). See ./index.ts.
import { formatCount, formatDecimal } from "../locale";
import { count } from "./util";

function ordinal(n: number): string {
  const tens = n % 100;
  const suffix = tens >= 11 && tens <= 13 ? "th" : (["th", "st", "nd", "rd"][n % 10] ?? "th");
  return `${formatCount(n)}${suffix}`;
}

export const results = {
  // How far the search got for a device (D37).
  check: {
    notSearchedDetail: "No update search yet.",
    notCheckedYet: "Not checked yet",
    notCheckedYetDetail: "The search has not reached this device yet.",
    catalogPendingDetail:
      "The Quick check's Microsoft Update Catalog search did not reach this device; opening it checks it in the Catalog alone.",
    leftOut: "Not searched",
    leftOutDetail:
      "Left out of the search: it needs no driver, is a software device, or none of the enabled sources covers it.",
    leftOutWhy: {
      root: "A virtual device Windows creates itself; it has no driver from a manufacturer.",
      software: "A software device Windows creates; its driver comes with Windows and is updated through Windows Update.",
      hid: "An input (HID) device such as a keyboard, mouse or touchpad; Windows' own driver is enough and manufacturers publish no separate driver.",
      noDriverNeeded: "This device needs no driver; Windows runs it without one.",
      noSource: "None of the enabled sources covers this device. You can turn on other sources in Settings.",
    },
    partial: "Partly checked",
    partialDetail: "Not every source finished for this device, so this is not a final answer.",
    completeDetail: "Every source planned for this device finished.",
  },

  windowsUpdateOnly: "Available through Windows Update",
  windowsUpdateInstruction: "There is no public download link. Install it from Settings > Windows Update.",
  windowsUpdateOptionalInstruction:
    "There is no public download link. Install it from Settings > Windows Update > Advanced options > Optional updates.",
  optionalUpdate: "Optional update from Windows Update",

  verdict: {
    fillsMissing: "Fills in a missing driver",
    betterRank: "Ranks better than the installed driver",
    newer: "Newer than the installed driver",
    needsPackage: "Possible update, to be confirmed",
    same: "Same as the installed driver",
    older: "Older than the installed driver",
    lowerRank: "Windows keeps the installed driver",
    notApplicable: "Does not apply to this device",
  },

  certainty: {
    definitive: "Windows ranked it on this PC.",
    checked: "Checked on this PC: Windows ranked the downloaded package.",
    estimate: "Estimated from the source's data; confirmed when the package is checked.",
    pending: "The source's data does not say. Checking the package will show.",
  },

  trust: {
    officialApi: "Official service",
    officialCatalog: "Official catalog",
    fragileScrape: "From an undocumented source",
    linkOnly: "Link to the vendor's page",
    localCopy: "Already on this PC",
  },

  risk: {
    bootCritical: "Needed for Windows to start",
    displayFlicker: "The screen may flicker",
    networkDrop: "The network drops briefly",
    affectsOtherDevices: "Also updates other devices",
    rebootLikely: "Most likely needs a restart",
    runsVendorCode: "Runs the vendor's setup program",
    attestationSigned: "Attestation-signed",
    notOfferedByWindowsUpdate: "Not offered by Windows Update",
    replacesOemDriver: "Replaces the PC maker's driver",
    builtForOlderWindows: "Built for older Windows",
    possiblyWithdrawn: "May have been withdrawn",
    madeForOtherMaker: "Most likely made for another maker's PCs",
    noOtherDriver: "Leaves a device without a driver",
    mayLoseInput: "The keyboard or mouse may stop working",
    mayLoseNetwork: "The network may be lost",
  },

  olderWindows:
    "Built for Windows 7/8.1, signed by Microsoft. Windows Update does not offer it for this Windows version.",
  possiblyWithdrawn:
    "Windows Update offered this driver before and no longer does; Microsoft may have withdrawn it.",

  osLabel: {
    current: "Windows 10 or 11",
    smode: "Windows 10 or 11 in S mode",
    legacy81: "Windows 8.1",
    legacy7: "Windows 7 or 8",
    preVista: "Windows XP or older",
    excluded: "A release the app never offers",
  },

  notApplicable: {
    infClass: "A firmware, extension or software component package; this app does not install these.",
    architecture: "Not built for x64.",
    osLabel: "Published only for Windows versions this app never offers.",
    detailsGate: "The Catalog details do not list this device's IDs, or their languages do not match.",
    noMatch: "Windows found no match between the package and this device.",
    noX64Package: "The package has no x64 driver.",
    noX64Binary: "A driver file in the package is not x64 code.",
    osExcluded: "The package excludes this Windows version.",
    driverModelRemoved: "It uses a driver model Windows no longer supports.",
    packageDefective: "The package is defective.",
  },

  // Why no driver is offered (D30).
  noDriver: {
    inboxIsBest: "The best of those found is the driver that ships with Windows.",
    noX64Package: "None of the packages found has an x64 driver.",
    osExcluded: "Every package found excludes this Windows version.",
    driverModelRemoved: "The packages found use a driver model Windows no longer supports.",
    signatureNotAccepted: "None of the packages found has a signature this app accepts.",
    blockedVulnerable: "The packages found are drivers with known vulnerabilities.",
    blockedHvci: "The packages found do not load while memory integrity is on.",
    managedByPolicy: "Your organization manages driver updates on this PC.",
    oemTargetedOnly: "The packages found were most likely made only for another maker's PCs.",
    vendorArchiveGone: "The vendor no longer publishes drivers for this device.",
    noOfficialSource: "None of the official sources this app uses has a driver for this device.",
    packageDefective: "The only package found is defective.",
    unidentified: "Windows reports no usable ID for this device, so no source can be asked.",
  },
  noDriverProvisional: {
    osExcluded: "Only packages labelled for Windows versions this app never offers were found.",
  },
  officialOnly: "This app uses only official sources. It does not use unofficial download sites.",

  screenStep: {
    infClass: "Package type",
    osLabel: "Windows version label",
    detailsGate: "Catalog details",
    architecture: "Architecture",
    possiblyWithdrawn: "May have been withdrawn",
    olderWindows: "Built for older Windows",
    rank: "Windows' ranking",
    package: "Package check",
    signature: "Signature",
    vulnerable: "Driver with a known vulnerability",
    memoryIntegrity: "Memory integrity",
  },

  coverage: {
    complete: "Complete",
    partial: "Incomplete",
    failed: "Failed",
    notReached: "Not reached",
  },

  idLevel: {
    mostSpecific: "Most specific ID",
    withoutRevision: "Without revision",
    vendorDevice: "Vendor and device",
    printQueue: "Print queue",
  },

  stop: {
    cancelled: "Stopped: the search was cancelled.",
    outOfTime: "Stopped: out of time.",
  },

  driverPolicy2026: "Driver policy note",
  driverPolicy2026Text:
    "If it contains a kernel driver, it may stop loading under Windows' 2026 driver policy.",

  memoryIntegrityOn: "On",
  memoryIntegrityOff: "Off",
  memoryIntegrityUnknownNote: "Windows did not report whether it is on.",

  /** "13 December 2026 14:02". */
  dateTime: (date: string, time: string) => `${date} ${time}`,
  /** "41 s", "2 min 5 s". */
  seconds: (s: number) => `${formatCount(s)} s`,
  minutes: (m: number) => `${formatCount(m)} min`,
  minutesSeconds: (m: number, s: number) => `${formatCount(m)} min ${formatCount(s)} s`,

  // The results section of the detail panel.
  title: "Driver search",
  reading: "Reading the results…",
  best: "Best candidate",
  candidates: "Candidates",
  otherCandidates: "Other candidates",
  noOther: "The search found no other driver for this device.",
  showOlder: (n: number) => `Show drivers built for older Windows (${formatCount(n)})`,
  showAll: (n: number) => `Show all candidates (${formatCount(n)})`,
  olderTitle: "Built for older Windows",
  notOffered: "Not offered",
  notOfferedLead: "Listed for completeness; why each was screened out is shown beside it.",
  coverageTitle: "What each source covered",
  tooManyResults:
    "The Catalog has more than 1000 results for this device, even narrowed by Windows version, and shows no more. It lists the most recently updated packages first: the app checked those and could not read the older ones.",
  deeperText:
    "A deeper search asks the Microsoft Update Catalog about this device at every ID level and for every Windows version, going past where the normal search stops. It takes longer.",
  deeper: "Search deeper",
  deeperRunning: "Searching deeper…",
  catalogChecking: "Checking the Microsoft Update Catalog…",

  selected: "Selected for install",
  notes: "Notes",
  source: "Source",
  provider: "Provider",
  version: "Version",
  date: "Date",
  signature: "Signature",
  matchedId: "Matched ID",
  catalogLabel: "Catalog label",
  package: "Package",
  dataAsOf: "Data as of",
  notReported: "Not reported",
  toBeConfirmed: "To be confirmed",
  /** "Hardware ID, 2nd in the device's list". */
  matchedWhere: (hardware: boolean, position: number) =>
    `${hardware ? "Hardware ID" : "Compatible ID"}, ${ordinal(Math.round(position))} in the device's list`,
  why: "Why this driver",

  select: "Select for install",
  selectedNote: "Install it with the button under the list on the left.",
  selectNote: "One driver can be selected per device.",
  checkAction: "Check",
  checkNote: "Downloads and verifies the package and asks Windows how it ranks it. Nothing changes.",
  kilobytes: (kb: number) => `${formatCount(kb)} KB`,
  megabytes: (mb: number) => `${formatDecimal(mb, 1)} MB`,

  searchIncomplete: "The search did not finish",
  whyNoDriver: "Why no driver is offered",
  soFar: (text: string) => `So far: ${text}`,
  provisionalNote: "This is based on the sources' data. Checking a package could change it.",
  evidenceTitle: (n: number) => `Found and screened out (${formatCount(n)})`,

  beforeScreening: (n: number) => `${count(n, "result")} before screening.`,
  checkedAt: (when: string) => ` Checked: ${when}.`,
  dataAsOfAt: (when: string) => ` Data as of: ${when}.`,
  showQueries: (n: number) => `Show ${count(n, "Catalog query", "Catalog queries")}`,
  hideQueries: (n: number) => `Hide ${count(n, "Catalog query", "Catalog queries")}`,
  capped: (n: number) =>
    `${count(n, "response")} capped at ${formatCount(1000)} rows, so some rows were not read.`,
  rows: (n: number) => count(n, "row"),
  rowsOf: (n: number, total: number) => `${formatCount(n)} / ${formatCount(total)} rows`,
  cappedTag: ", capped",
  fromCache: ", from the cache",
} as const;
