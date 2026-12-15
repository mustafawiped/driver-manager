// English text: the Settings view (not its assistant section, which is in tr.assistant).
// See ./index.ts.

export const settings = {
  title: "Settings",
  sub: "Where a search looks, what each source receives, how installs start, and every address the app can connect to.",
  saveFailed: (message: string) => `${message} The settings shown are the ones in effect.`,

  // The language. The title names it in both languages, so it can be found in either.
  language: "Language (Dil)",
  languageLead: "The app's language. When you change it, the app reloads in the new language.",
  languageLegend: "The app's language",
  languageWindows: "Follow Windows' language",
  languageWindowsNote: "Turkish if Windows is in Turkish, otherwise English.",

  sources: "Sources",
  readingSources: "Reading the sources…",
  sourcesLead:
    "When you turn a source off, the app asks it nothing more. You can narrow the sources, but you cannot add new ones.",
  locked: "Changes can be made when the search finishes.",
  receives: "Receives: ",

  catalog: "Microsoft Update Catalog requests",
  catalogLead:
    "The Catalog publishes no limit for automated requests, so the app sends one request at a time unless you choose two.",
  catalogLegend: "Catalog requests sent at the same time",
  one: "One at a time",
  oneNote: "The default. Easy on the Catalog; a full search takes longer.",
  two: "Two at a time",
  twoNote: "Finishes sooner and asks the Catalog twice as fast.",

  installing: "Installing",
  dryRunLead:
    "A dry run (no install) downloads and checks each package and asks Windows how it would rank it; it changes nothing. While this is on, every confirmation starts as a dry run; you can still turn it off in the confirmation dialog.",
  dryRunSwitch: "Start every install as a dry run",
  readingRestore: "Reading the restore point status…",
  restoreFailed: (message: string) => `The restore point status could not be read. ${message}`,

  privacy: "Privacy notice",
  status: "Status",
  notRead: "Not read yet",
  accepted: "Accepted",
  notAccepted: "Not accepted",
  shownBefore: "Shown before the first search.",
  showNotice: "Show what a search sends",

  signaturePolicy: "Signature policy",
  attestationAdmin: "Only an administrator can change this, through machine policy.",

  allowlist: "Allow-list",
  allowlistLead:
    "These are the only addresses the app can connect to; each is used only for the stated purposes and over HTTPS. Turning a source off removes its addresses too. The list is built into the app and cannot be extended.",
  readingAllowlist: "Reading the allow-list…",
  companion: ": companion software",
  forSource: (name: string) => `: ${name}`,
  sourceOff: ". Not connected: the source is off.",
  notConfirmed: "Not confirmed by the vendor",

  logs: "Logs",
  logsLead:
    "The app logs every search, download, check and change: one file a day, the newest 14 days. The helper process keeps its own log for 30 days. The Log tab in History reads both.",
} as const;
