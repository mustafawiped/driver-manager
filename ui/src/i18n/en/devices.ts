// English text: the device list, its filter, summary and rows, and the small shared parts
// (copy buttons, ID lists, "Not reported"). See ./index.ts.
import { formatCount } from "../locale";
import { count } from "./util";

export const devices = {
  // The list pane.
  heading: "Devices",
  scanAgain: "Scan again",
  reading: "Reading devices from Windows…",
  noneReported: "Windows reported no devices.",
  onlyHidden: "Windows reported only hidden devices.",
  noMatch: (query: string) => `No device matches “${query}”.`,
  clearFilter: "Clear filter",
  showDisconnected: "Show disconnected devices",
  showHidden: "Show hidden devices",
  showLeftOut: "Show devices left out of the search",
  selected: (n: number) => `${formatCount(n)} selected`,
  clearSelection: "Clear",
  selectable: (n: number) => `Installable updates for ${count(n, "device")}`,
  selectAll: (n: number) => `Select all (${formatCount(n)})`,
  selectAllTitle: "Selects the best candidate of every device with an installable update",
  installSelected: "Install selected",
  installSelectedTitle: "Plans the install and shows it for your confirmation",

  // The filter field.
  filterLabel: "Filter devices",
  filterNoMatch: "No device matches.",
  filterMatches: (shown: number, total: number) => `${formatCount(shown)} of ${count(total, "device")} match.`,
  filterCount: (shown: number, total: number) => `${formatCount(shown)} / ${formatCount(total)}`,
  filterKey: "Press / to filter",

  // Groups and rows.
  groupCount: " devices",
  otherDevices: "Other devices",
  noDriverInstalled: "No driver installed",
  builtInClassDriver: "Built-in class driver",
  basicDisplayDriver: "Basic display driver",
  selectUpdate: (name: string) => `Select the update for ${name}`,

  // The inventory summary.
  showOnlyThese: "Show only these devices",
  summaryCount: (devices: number, classes: number) => `${count(devices, "device")} in ${count(classes, "class", "classes")}.`,
  summaryUpdates: (n: number) => `Updates for ${count(n, "device")}.`,
  summaryMissing: (n: number) => `${count(n, "device")} without a working driver.`,
  summaryFailed: (n: number) => `${count(n, "driver")} failed to start.`,
  summaryThirdParty: (n: number) => `${count(n, "device")} using a third-party driver.`,
  /** Filter text that lists the devices with a third-party driver (`status.originThirdParty`). */
  thirdPartyFilter: "Third-party",
  summarySearching: "Searching for updates.",
  summaryNotChecked: (n: number) => `${count(n, "device")} not checked.`,
  summaryPartial: (n: number) => `${count(n, "device")} only partly checked.`,
  summaryCatalogPending: (n: number) =>
    `${count(n, "device")} not yet checked in the Microsoft Update Catalog; opening one checks it.`,
  noSearchYet: "No update search yet.",

  // Notes under a device's badge.
  noteRawMode: "Windows runs this device in raw mode with its parent device's driver. There is nothing to install.",
  noteInbox: "Runs on a driver that ships with Windows. There is nothing to install.",
  noteToConfirm: "A possible update was found. It is not confirmed yet.",
  noteTouchpad: (noDriverNeeded: string) =>
    `Part of a precision touchpad whose driver can come from the PC's maker, so it is not marked “${noDriverNeeded}”. No update search yet.`,
  noteFirmware: "Firmware is listed for information only. This app never updates firmware.",
  noteSoftware: "Software components are listed but not updated.",

  // Shared small parts.
  none: "None",
  notReported: "Not reported",
  idsNone: "Windows reported nothing.",
  idMatched: "Matched by the installed driver",
  copy: (what: string) => `Copy: ${what}`,
  copied: "Copied",
  copyFailed: "Could not copy",
} as const;
