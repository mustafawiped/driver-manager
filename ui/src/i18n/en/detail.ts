// English text: the device detail panel (views/DeviceDetail.tsx). The search results in it are
// in ./results, the decoders in ./decoders. See ./index.ts.

export const detail = {
  paneLabel: "Device details",
  changedByWindows: "Changed by Windows: the device no longer uses the driver this app installed.",
  showHistory: "Show history",
  scanAgain: "Scan again",

  hardwareId: "Hardware ID",
  noHardwareIds: "Windows reported no hardware ID for this device.",
  hardwareIds: "Hardware IDs",
  hardwareIdNoun: "hardware ID",
  compatibleIds: "Compatible IDs",
  compatibleIdNoun: "compatible ID",

  driver: "Driver",
  noDriver: "No driver installed.",
  provider: "Provider",
  version: "Version",
  date: "Date",
  infFile: "INF file",
  infSection: "INF section",
  description: "Description",
  signature: "Signature",
  rank: "Driver rank",
  noRank: "Windows reported no rank for this driver.",

  removeDriver: "Remove driver",
  removeTitle: "Plans the removal and shows it for your confirmation",
  reinstallDriver: "Reinstall driver",
  reinstallTitle: "Plans installing the same driver again and shows it for your confirmation",
  refusedNotPresent: "The device is not connected, so its driver cannot be changed.",
  refusedFirmware: "The app does not change firmware.",
  refusedInbox: "This driver is part of Windows, so it cannot be removed.",
  refusedNoVersion: "Windows does not report this driver's version and date, so it cannot be reinstalled.",

  signatureType: "Type",
  signer: "Signer",
  issuer: "Issuer",
  certSha256: "Certificate SHA-256",
  certSha256Copy: "certificate SHA-256 value",
  timestamp: "Timestamp",
  eku: "Enhanced key usage",

  vendorPages: "Vendor pages",
  notAllowed: "Not on the allow-list, so the app does not open it.",
  companionSoftware: "Optional companion software.",
  driverPage: "The vendor's driver page.",

  changesByApp: "Changes made by this app",
  showAllHistory: "Show all history",

  location: "Location",
  parent: "Parent device",
  none: "None",
  instanceId: "Device instance ID",
  instanceIdCopy: "device instance ID",
  classGuid: "Class GUID",

  state: "State",
  connected: "Connected",
  started: "Started",
  disabled: "Disabled",
  hiddenByDeviceManager: "Hidden in Device Manager",
  problem: "Problem",
  problemStatus: "Problem status",
} as const;
