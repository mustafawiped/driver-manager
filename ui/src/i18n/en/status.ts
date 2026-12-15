// English text: device status badges, driver origin, signatures, Device Manager problem
// codes and the condition markers. See ./index.ts.

export const status = {
  // Status badges (DeviceStatus). The labels are also filter text, so no label may contain
  // another finding's filter ("Update available", "Missing driver").
  noDriverNeeded: "No driver needed",
  noDriverNeededDescription: "There is nothing to install. Windows runs this device with its own driver or without one.",
  updateAvailable: "Update available",
  missingDriver: "Missing driver",
  missingDriverDescription: "No working driver is installed.",
  upToDate: "Up to date",
  upToDateInbox: "Up to date (ships with Windows)",
  unknown: "Unknown",
  unknownDescription: "Whether a better driver exists is not known yet.",

  // Where the installed driver package came from (D31).
  originThirdParty: "Third-party package",
  originDeviceSpecific: "Ships with Windows",
  originGeneric: "Uses Windows' built-in class driver",
  originBasicDisplay: "Basic display driver: limited resolution, no acceleration",

  // Signature kinds.
  signatureInbox: "Ships with Windows",
  signatureWhql: "WHQL, signed by Microsoft",
  signatureAttestation: "Microsoft attestation-signed",
  signatureTrustedPublisher: "Trusted publisher",
  signatureUntrusted: "Signed by its publisher, not Microsoft",
  signatureUnsigned: "Unsigned",
  signatureUnknown: "Could not be verified",
  signatureNotChecked: "Not checked",

  // Enhanced key usage names, as a Windows certificate dialog words them.
  ekuCodeSigning: "Code Signing",
  ekuDriverVerification: "Windows Hardware Driver Verification",
  ekuDriverAttestedVerification: "Windows Hardware Driver Attested Verification",
  ekuSystemComponent: "Windows System Component Verification",
  ekuEvWhql: "EV WHQL signing",

  // Device Manager problem codes: the short meaning after "Code 10:".
  problems: {
    1: "Not configured",
    10: "Cannot start",
    18: "Needs to be reinstalled",
    22: "Disabled",
    24: "Not present or not working",
    28: "Drivers are not installed",
    31: "Not working: Windows cannot load the drivers",
    37: "The driver failed to start",
    39: "The driver is corrupt or missing",
    43: "Stopped after it reported problems",
    52: "The signature cannot be verified",
  } as Readonly<Record<number, string>>,
  problemCode: (code: number, meaning: string) => `Code ${code}: ${meaning}`,
  problemCodeBare: (code: number) => `Problem code ${code}`,

  // Condition markers next to a row's badge; also the summary's filter text.
  conditionFailed: "Driver error",
  conditionSignature: "Signature problem",
  conditionDisabled: "Disabled",
  conditionDisconnected: "Not connected",
  // The detail must not repeat its label.
  disabledDetail: "Turned off in Device Manager or by a policy.",
  disconnectedDetail: "Installed, but not plugged in right now.",
} as const;
