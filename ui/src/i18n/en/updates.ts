// English text: the Updates page, where the app opens. See ./index.ts.
import { count } from "./util";

export const updates = {
  name: "Updates",
  /** The tab's number, for screen readers. */
  tabCount: (n: number) => `, ${count(n, "driver")}`,

  // The page's title, by what is known so far.
  titleReading: "Reading devices",
  titleIdle: "Drivers have not been checked yet",
  titleSearching: "Searching for updates",
  titleFound: (n: number) => `${count(n, "driver")} can be updated`,
  titleNone: "No newer drivers found",
  titleReadOnly: "Only the device list is available on this PC",

  leadIdle: (n: number) =>
    `See whether newer drivers exist for the ${count(n, "device")} in this PC. A check downloads and installs nothing.`,
  quickNote: "Graphics, audio, network, Bluetooth, camera and vendor system drivers. Takes up to 5 minutes.",
  detailedNote: "Every device. It has no time limit; you can stop it at any time.",
  startQuick: "Start Quick check",
  startDetailed: "Start Detailed check",
  showDevices: "Show devices",

  // The table.
  listLabel: "Drivers you can install",
  selectAll: "Select all",
  device: "Device",
  installed: "Installed",
  available: "New",
  installedVersion: "Installed version: ",
  newVersion: "New version: ",
  noDriver: "No driver",
  versionUnknown: "Version not reported",

  windowsUpdateTitle: "Installed through Windows Update",
  windowsUpdateLead: "These drivers have no public download link. Install them in Settings > Windows Update.",
  troubleTitle: "Devices without a working driver",
  troubleLead: "The driver of these devices is missing or fails to start. Open a device to see why.",

  // The footer.
  selected: (n: number) => `${count(n, "driver")} selected`,
  noneSelected: "No driver selected",
  reviewFirst: "You see the install plan first, then confirm it.",
  selectFirst: "Select drivers in the list to install them.",
  install: (n: number) => `Install ${count(n, "driver")}`,
  installNone: "Install drivers",
} as const;
