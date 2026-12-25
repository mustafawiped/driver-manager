// English text: install plans and the confirmation dialog (lib/plan.ts, ConfirmPlan). See ./index.ts.
import { count } from "./util";

export const plan = {
  // Risks: the fallback label, and one sentence under each risk's checkbox.
  riskFallback: "From an undocumented source",
  riskText: {
    bootCritical:
      "Windows needs this device to start. If the new driver does not work, Windows may not start; then you need the restore point or Windows' recovery options.",
    displayFlicker: "The screen may go dark or flicker for a few seconds while the display driver installs.",
    networkDrop: "The network connection drops briefly while the network driver installs.",
    affectsOtherDevices: "This also changes devices you did not choose. They are listed under “Also changes”.",
    rebootLikely:
      "You will most likely need to restart Windows to finish. The app never restarts Windows by itself.",
    fragileSource:
      "Its details come from an undocumented source that can change without notice. The package is still verified before anything is installed.",
    runsVendorCode: "The vendor's own program runs visibly on this PC: a package extractor or an installer.",
    attestationSigned: "Microsoft signed this without running the compatibility tests (an attestation signature).",
    notOfferedByWindowsUpdate:
      "Found only in the Microsoft Update Catalog. Windows Update does not offer it to this PC, and Catalog packages may be meant for other makers' PCs.",
    replacesOemDriver: "A chip maker's generic driver replaces the driver your PC's maker provides.",
    madeForOtherMaker: "The Catalog names a company that is neither your PC's maker nor the chip's maker.",
    noOtherDriver:
      "Windows has no other matching driver for at least one device. That device does not work until a new driver is installed or this change is rolled back from History.",
    mayLoseInput:
      "Your keyboard, mouse or touchpad may depend on this device. If they stop working, you need another input device to roll the change back.",
    mayLoseNetwork:
      "If the driver that takes over does not work, you lose the internet connection and cannot download a new driver. Rolling back from the backup needs no internet.",
  },

  // Restore point.
  restoreDryTitle: "No restore point",
  restoreDryText: "A dry run changes nothing, so no restore point is created.",
  restoreCreateTitle: "A restore point is created first",
  restoreCreateText: "Before the first change, Windows creates a restore point you can go back to.",
  restoreDisabledTitle: "System Protection is off",
  restoreDisabledText:
    "System Protection is off on the system drive (the default on Windows 11), so Windows cannot create a restore point. The app never turns it on. You can turn it on in System Properties > System Protection and plan again.",
  restoreDisabledConsent: "Continue without a new restore point",
  restoreReuseTitle: "Windows may reuse a recent restore point",
  restoreReuseText: (since: string) =>
    `Windows created a restore point on ${since} and creates at most one a day, so it may keep that one instead of creating a new one.`,
  restoreReuseConsent: "Continue even if Windows does not create a new restore point",
  restoreUnknownTitle: "The restore point is not known yet",
  restoreUnknownText:
    "The app cannot know whether Windows can create a restore point; the helper program finds out when it tries. If it cannot, nothing changes unless you allow it here.",
  restoreUnknownConsent: "Continue even if Windows cannot create a new restore point",
  restoreNotNeededTitle: "No restore point needed",
  restoreNotNeededText: "Deleting a backup changes no driver, so no restore point is created.",

  // Why the button is unavailable.
  blockerEmpty: "The plan has nothing to do.",
  blockerRisksAndRestore: "To continue, tick every risk and the restore point choice.",
  blockerRisk: "To continue, tick the risk above.",
  blockerRisks: "To continue, tick every risk above.",
  blockerRestore: "Choose whether to continue without a new restore point.",

  // An item's kind, as its tag.
  kindInstall: "Install",
  kindRollback: "Rollback",
  kindDeleteBackup: "Backup deletion",
  kindRemove: "Removal",
  kindReinstall: "Reinstall",

  // The dialog's title.
  titleCheckRollback: "Check the rollback",
  titleCheckRemove: "Check the removal",
  titleCheckReinstall: "Check the reinstall",
  titleRemove: "Remove the driver",
  titleReinstall: "Reinstall the driver",
  titleCheck: (n: number) => `Check ${count(n, "driver")}`,
  titleInstall: (n: number) => `Install ${count(n, "driver")}`,
  titleRollback: (n: number) => `Roll back ${count(n, "driver")}`,
  titleDeleteBackup: "Delete a backup",
  titleDeleteBackups: (n: number) => `Delete ${count(n, "backup")}`,
  titleMixed: (n: number) => `Make ${count(n, "change")}`,
  // Before the plan arrives.
  titleRollbackPending: "Roll back a driver",
  titleCheckPending: "Check drivers",
  titleInstallPending: "Install drivers",

  // The dialog's primary button.
  confirmCheck: "Run the check",
  confirmInstall: "Install",
  confirmRollback: "Roll back",
  confirmDeleteBackup: "Delete backup",
  confirmDeleteBackups: "Delete backups",
  confirmRemove: "Remove",
  confirmReinstall: "Reinstall",
  confirmContinue: "Continue",

  // The sentence under the title.
  leadDryRun:
    "The app downloads and verifies each package and asks Windows how it ranks it. Nothing changes on this PC and Windows asks for no permission.",
  leadDryRunShow:
    "The app only shows what would change. Nothing changes on this PC and Windows asks for no permission.",
  leadNothingYet: "Nothing has changed yet.",
  leadReview: "Review the changes below.",
  leadElevation:
    "After this, Windows asks for administrator permission, then the app's helper program shows the same changes in its own window. Nothing changes until you confirm there too.",

  // How an item installs.
  methodExtracted: "The vendor's package is first opened with the vendor's own extractor.",
  methodVendorInstaller: "The vendor's installer runs visibly, with its own windows.",
  methodLocal: "From a copy already on this PC.",

  // What to know before a removal or a reinstall.
  removeNote:
    "The driver is backed up first, and you can go back to it from History. Windows Update may later install this driver again by itself.",
  reinstallNote: "The version stays the same and nothing is downloaded. The device may stop working for a moment.",

  // An item's device lists.
  devicesFor: "For",
  devicesDevice: "Device",
  devicesBackupOf: "Backup of",
  alsoChanges: "Also changes",
  alsoChangesSamePackage: "Also changes, because they use the same package",

  // The dialog.
  planning: "Planning…",
  asking: "Asking the app what will change…",
  dryRunInstall: "Dry run: only download and check, change nothing",
  dryRunOther: "Dry run: only check, change nothing",
  lockedNote: "This candidate's package must be checked before it can be installed, so it runs as a dry run.",
  planError: (message: string) => `The app could not create a plan. ${message}`,
  nothingToChange: "There is nothing to change.",
  wouldInvolve: "What the real change would involve",
  tickEach: "Tick each one before you continue",
  restoreSection: "Restore point",
  consentRequired: "Required to continue. The helper program's own window shows this choice again.",
  consentOptional:
    "Optional. If this is not chosen and no restore point can be created, the helper program stops before any change.",
  restartMay: "A restart may be needed to finish. The app never restarts Windows by itself.",
  backedUpDriver: "Backed-up driver",
  notRecorded: "Not recorded",
  installedNow: "Installed now",
  noDriverInstalled: "No driver installed",
  returnsTo: "Goes back to",
  installs: "Installs",
  removes: "Removes",
  replacedBy: "Takes over",
  noOtherDriver: "No other matching driver",
  sameDriver: "Reinstalls",
} as const;
