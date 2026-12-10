import { describe, expect, it } from "vitest";
import {
  categoryNote,
  deviceSubtitle,
  displayName,
  filterGroups,
  foldCase,
  groupDevices,
  groupHeading,
  inventorySummary,
  isTouchpadPart,
  listedViews,
  matchesFilter,
  searchHasRun,
  splitNameSuffix,
  statusNote,
  touchpadParents,
} from "./devices";
import { driver, state, view } from "./testing";

describe("groupHeading", () => {
  it("prefers the class description, then the class name, then Other devices", () => {
    expect(groupHeading(view().device)).toBe("System devices");
    expect(groupHeading(view({ classDescription: null, className: "SoftwareComponent" }).device)).toBe("SoftwareComponent");
    expect(groupHeading(view({ classDescription: " ", className: null, classGuid: null }).device)).toBe("Other devices");
  });
});

describe("groupDevices", () => {
  const views = [
    view({ name: "Intel(R) Core(TM) i7 #10", className: "Processor", classDescription: "Processors", category: "processor" }),
    view({ name: "Intel(R) Core(TM) i7 #2", className: "Processor", classDescription: "Processors", category: "processor" }),
    view({ name: "Speakers", className: "AudioEndpoint", classDescription: "Audio inputs and outputs", category: "audio" }),
    view({ name: "Realtek Audio", className: "MEDIA", classDescription: "Sound, video and game controllers", category: "audio" }),
    view({ name: "Unknown thing", className: null, classDescription: null, classGuid: null, category: "other" }),
    view({ name: "NVIDIA GeForce MX550", className: "Display", classDescription: "Display adapters", category: "display" }),
    view({ name: "Card reader", className: "MTD", classDescription: "Memory technology devices", category: "other" }),
  ];

  it("orders groups by category, then heading", () => {
    expect(groupDevices(views).map((g) => g.heading)).toEqual([
      "Display adapters",
      "Audio inputs and outputs",
      "Sound, video and game controllers",
      "Processors",
      "Memory technology devices",
      "Other devices",
    ]);
  });

  it("puts the catch-all Other devices last in its category", () => {
    const other = [
      view({ name: "Port", className: "Ports", classDescription: "Ports (COM & LPT)", category: "other" }),
      view({ name: "Thing", className: null, classDescription: null, classGuid: null, category: "other" }),
      view({ name: "Battery", className: "Battery", classDescription: "Batteries", category: "other" }),
      view({ name: "TPM", className: "SecurityDevices", classDescription: "Security devices", category: "other" }),
    ];
    expect(groupDevices(other).map((g) => g.heading)).toEqual(["Batteries", "Ports (COM & LPT)", "Security devices", "Other devices"]);
  });

  it("sorts rows by name with numbers in numeric order", () => {
    const processors = groupDevices(views).find((g) => g.heading === "Processors");
    expect(processors?.views.map((v) => v.device.name)).toEqual(["Intel(R) Core(TM) i7 #2", "Intel(R) Core(TM) i7 #10"]);
  });

  it("keeps one group per setup class", () => {
    const twoClasses = [
      view({ name: "A", className: "Keyboard", classDescription: "Keyboards", category: "input" }),
      view({ name: "B", className: "keyboard", classDescription: "Keyboards", category: "input" }),
      view({ name: "C", className: "Mouse", classDescription: "Mice and other pointing devices", category: "input" }),
    ];
    expect(groupDevices(twoClasses).map((g) => [g.heading, g.views.length])).toEqual([
      ["Keyboards", 2],
      ["Mice and other pointing devices", 1],
    ]);
  });
});

describe("matchesFilter", () => {
  const wifi = view({
    id: "PCI\\VEN_8086&DEV_51F0&SUBSYS_00948086&REV_01\\3&11583659&0&A3",
    name: "Intel(R) Wi-Fi 6E AX211 160MHz",
    manufacturer: "Intel Corporation",
    className: "Net",
    classDescription: "Network adapters",
    hardwareIds: ["PCI\\VEN_8086&DEV_51F0&SUBSYS_00948086&REV_01"],
    compatibleIds: ["PCI\\CC_0280"],
    driver: driver({ provider: "Intel", infName: "oem42.inf" }),
  });

  it("matches every searchable field, case-insensitively", () => {
    for (const q of ["wi-fi", "NETWORK ADAPTERS", "net", "intel corp", "OEM42", "11583659", "dev_51f0", "cc_0280"]) {
      expect(matchesFilter(wifi, q), q).toBe(true);
    }
    expect(matchesFilter(wifi, "bluetooth")).toBe(false);
  });

  it("matches the status, condition and problem text the app shows", () => {
    const failing = view({ name: "Card reader", state: state({ started: false, problem: 10 }) });
    const disabled = view({ name: "Wi-Fi Direct", state: state({ started: false, disabled: true, problem: 22 }) });
    const missing = view({ name: "Unknown device", driver: null }, { status: "missingDriver" });
    const keyboard = view({ name: "HID Keyboard Device" }, { status: "noDriverNeeded" });
    const thirdParty = view({ name: "Touchpad", driver: driver({ inbox: false }) });
    expect(matchesFilter(failing, "failed")).toBe(true);
    expect(matchesFilter(failing, "code 10")).toBe(true);
    expect(matchesFilter(disabled, "disabled")).toBe(true);
    expect(matchesFilter(missing, "no driver")).toBe(true);
    expect(matchesFilter(missing, "missing driver")).toBe(true);
    expect(matchesFilter(keyboard, "no driver needed")).toBe(true);
    expect(matchesFilter(thirdParty, "third-party")).toBe(true);
    expect(matchesFilter(view(), "third-party")).toBe(false);
  });

  it("folds Turkish dotted and dotless i in the text and the query alike", () => {
    const cpu = view({ name: "Intel(R) Core(TM) i7", className: "Processor", classDescription: "İşlemciler" });
    const thermal = view({ name: "ACPI Isı Dilimi" });
    const hid = view({ name: "USB Input Device", classDescription: "İnsan Arabirim Aygıtları" });
    for (const q of ["işlemci", "İşlemci", "İŞLEMCİ", "IŞLEMCI"]) expect(matchesFilter(cpu, q), q).toBe(true);
    for (const q of ["ısı", "Isı", "ISI", "isi", "İSİ", "ısı dilimi"]) expect(matchesFilter(thermal, q), q).toBe(true);
    for (const q of ["insan", "İnsan", "INSAN", "İNSAN", "ınsan"]) expect(matchesFilter(hid, q), q).toBe(true);
    for (const q of ["intel", "INTEL", "İNTEL", "İntel", "ıntel"]) expect(matchesFilter(cpu, q), q).toBe(true);
    expect(foldCase("İIıi")).toBe("iiii");
    expect(matchesFilter(cpu, "aygıt")).toBe(false);
  });

  it("matches the driver's version, description, origin and signature as shown", () => {
    const intel = view({
      name: "Intel(R) Dynamic Tuning Technology UI Extension",
      driver: driver({
        version: "9.0.11903.47460",
        description: "DTT UI Extension",
        inbox: false,
        signature: {
          kind: "untrusted",
          signer: "Intel Corporation",
          issuer: "Sectigo RSA Code Signing CA",
          certSha256: null,
          signedAt: null,
          ekus: [],
        },
      }),
    });
    const inbox = view({ name: "Kernel Debug Adapter", driver: driver({ inbox: true, infName: "kdnic.inf", signature: null }) });
    for (const q of ["9.0.11903", "dtt ui", "not by microsoft", "sectigo", "intel corporation", "third-party package"]) {
      expect(matchesFilter(intel, q), q).toBe(true);
    }
    expect(matchesFilter(inbox, "ships with windows")).toBe(true);
    expect(matchesFilter(inbox, "not checked")).toBe(true);
    expect(matchesFilter(inbox, "third-party")).toBe(false);
  });

  it("does not match every device on Unknown, the status all of them have before a search", () => {
    expect(matchesFilter(view({ name: "PCI Express Root Port" }), "unknown")).toBe(false);
    expect(matchesFilter(view({ name: "Unknown device" }), "unknown")).toBe(true);
  });

  it("treats an empty or blank query as no filter", () => {
    expect(matchesFilter(wifi, "")).toBe(true);
    expect(matchesFilter(wifi, "   ")).toBe(true);
  });

  it("drops groups without a match", () => {
    const groups = groupDevices([wifi, view({ name: "PCI Express Root Port" })]);
    expect(filterGroups(groups, "wi-fi").map((g) => g.heading)).toEqual(["Network adapters"]);
    expect(filterGroups(groups, "")).toHaveLength(2);
  });
});

describe("inventorySummary", () => {
  const texts = (views: Parameters<typeof inventorySummary>[0]) => inventorySummary(views).map((s) => s.text);
  const searched = { status: "upToDate" } as const;

  it("states the count, then only non-zero findings", () => {
    expect(texts([view({}, searched), view({ name: "b" }, searched)])).toEqual(["2 devices in 1 class."]);
    expect(
      texts([
        view({ name: "a", driver: null }, { status: "missingDriver" }),
        view({ name: "b", driver: null }, { status: "missingDriver" }),
        view({ name: "c", state: state({ started: false, problem: 10 }) }, searched),
        view({ name: "d", className: "Net", driver: driver({ inbox: false }) }, searched),
      ]),
    ).toEqual([
      "4 devices in 2 classes.",
      "2 have no working driver.",
      "1 driver failed to start.",
      "1 uses a third-party driver.",
    ]);
  });

  it("uses plural forms", () => {
    const failing = state({ started: false, problem: 43 });
    expect(
      texts([
        view({ name: "a", state: failing, driver: driver({ inbox: false }) }, searched),
        view({ name: "b", state: failing, driver: driver({ inbox: false }) }, searched),
        view({ name: "c", driver: null }, { status: "missingDriver" }),
      ]),
    ).toEqual(["3 devices in 1 class.", "1 has no working driver.", "2 drivers failed to start.", "2 use third-party drivers."]);
  });

  it("gives each finding the filter that lists exactly its devices", () => {
    const views = [
      view({ name: "a", driver: null }, { status: "missingDriver" }),
      view({ name: "b", state: state({ started: false, problem: 43 }) }),
      view({ name: "c", driver: driver({ inbox: false }) }),
      view({ name: "d" }),
    ];
    const sentences = inventorySummary(views);
    expect(sentences.map((s) => s.kind)).toEqual(["count", "finding", "finding", "finding", "note"]);
    expect(sentences.map((s) => s.filter)).toEqual([null, "Missing driver", "Driver failed", "Third-party", null]);
    const counts = sentences.map((s) => (s.filter === null ? null : views.filter((v) => matchesFilter(v, s.filter ?? "")).length));
    expect(counts).toEqual([null, 1, 1, 1, null]);
  });

  it("says once, at the end, that no update search has run", () => {
    expect(texts([view(), view({ name: "b" })])).toEqual(["2 devices in 1 class.", "No update search has run yet."]);
    expect(searchHasRun([view(), view({ name: "b" }, { status: "noDriverNeeded" })])).toBe(false);
    expect(searchHasRun([view(), view({ name: "b" }, { status: "updateAvailable" })])).toBe(true);
  });

  it("says so when Windows reported nothing", () => {
    expect(texts([])).toEqual(["Windows reported no devices."]);
  });
});

describe("deviceSubtitle", () => {
  it("joins the class and the manufacturer, and leaves out Windows' generic placeholders", () => {
    expect(deviceSubtitle(view({ classDescription: "Network adapters", manufacturer: "Intel Corporation" }).device)).toBe(
      "Network adapters, Intel Corporation",
    );
    expect(deviceSubtitle(view({ classDescription: "Keyboards", manufacturer: "(Standard keyboards)" }).device)).toBe("Keyboards");
    expect(deviceSubtitle(view({ classDescription: "System devices", manufacturer: " " }).device)).toBe("System devices");
    expect(deviceSubtitle(view({ classDescription: "Display adapters", manufacturer: "Intel(R) Corporation" }).device)).toBe(
      "Display adapters, Intel(R) Corporation",
    );
  });
});

describe("notes", () => {
  it("explains the calm statuses", () => {
    expect(statusNote(view())).toBe("No update search has run yet.");
    expect(statusNote(view({}, { status: "noDriverNeeded" }))).toMatch(/^Works with the driver that ships with Windows/);
    expect(statusNote(view({ driver: null }, { status: "noDriverNeeded" }))).toBe(
      "Windows runs this device in raw mode on its parent's driver. Nothing to install.",
    );
    expect(statusNote(view({}, { status: "missingDriver" }))).toBeNull();
  });

  it("explains why a touchpad's in-box mouse collection is not No driver needed", () => {
    const parent = "ACPI\\MSNB0001\\4&38b8bff3&0";
    const pad = view({ name: "HID touch pad", className: "HIDClass", parent, hardwareIds: ["HID\\VID_06CB&UP:000D_U:0005", "HID_DEVICE_UP:000D_U:0005"] });
    const mouse = view({ name: "HID mouse", className: "Mouse", parent: parent.toLowerCase(), driver: driver({ inbox: true }) });
    const usbMouse = view({ name: "USB mouse", className: "Mouse", parent: "USB\\VID_17EF&PID_60D1\\5&2f69f432&0&8" });
    const parents = touchpadParents([pad, mouse, usbMouse]);
    expect(isTouchpadPart(pad.device, parents)).toBe(true);
    expect(isTouchpadPart(mouse.device, parents)).toBe(true);
    expect(isTouchpadPart(usbMouse.device, parents)).toBe(false);
    expect(statusNote(mouse, true)).toMatch(/^Part of the precision touchpad/);
    expect(statusNote(pad, true)).toBe("No update search has run yet.");
  });

  it("explains categories the app never updates", () => {
    expect(categoryNote("firmware")).toBe("Firmware is listed for reference. This app never updates firmware.");
    expect(categoryNote("software")).toBe("Software components are listed but not updated.");
    expect(categoryNote("display")).toBeNull();
  });
});

describe("displayName", () => {
  it("names a device by its driver's description when Windows gave only the instance ID", () => {
    const id = "ACPI\\PNP0C0C\\2&daba3ff&0";
    expect(displayName(view({ id, name: id, driver: driver({ description: "ACPI Power Button" }) }).device)).toBe("ACPI Power Button");
    expect(displayName(view({ id, name: id, driver: driver({ description: " " }) }).device)).toBe(id);
    expect(displayName(view({ id, name: id, driver: null }).device)).toBe(id);
    expect(displayName(view({ name: "Power button", driver: driver({ description: "ACPI Power Button" }) }).device)).toBe("Power button");
  });
});

describe("splitNameSuffix", () => {
  it("keeps a short trailing parenthesised suffix apart", () => {
    expect(splitNameSuffix("Bluetooth bağlantısı üzerinden Standart Seri (COM3)")).toEqual({
      head: "Bluetooth bağlantısı üzerinden Standart Seri",
      tail: "(COM3)",
    });
    expect(splitNameSuffix("Hoparlör (2- Realtek(R) Audio)")).toEqual({ head: "Hoparlör (2- Realtek(R) Audio)", tail: null });
    expect(splitNameSuffix("Intel(R) Wi-Fi 6E AX211 160MHz")).toEqual({ head: "Intel(R) Wi-Fi 6E AX211 160MHz", tail: null });
    expect(splitNameSuffix("(COM3)")).toEqual({ head: "(COM3)", tail: null });
  });
});

describe("listedViews", () => {
  it("leaves hidden devices out unless asked, and the summary counts what is listed", () => {
    const views = [view({ name: "a" }), view({ name: "b", state: state({ hidden: true }) })];
    expect(listedViews(views, false).map((v) => v.device.name)).toEqual(["a"]);
    expect(listedViews(views, true)).toHaveLength(2);
    expect(inventorySummary(listedViews(views, false))[0]?.text).toBe("1 device in 1 class.");
  });
});
