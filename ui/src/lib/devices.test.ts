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
import { tr } from "../i18n";
import { driver, state, view } from "./testing";

const t = tr.devices;

describe("groupHeading", () => {
  it("prefers the class description, then the class name, then Diğer cihazlar", () => {
    expect(groupHeading(view().device)).toBe("System devices");
    expect(groupHeading(view({ classDescription: null, className: "SoftwareComponent" }).device)).toBe("SoftwareComponent");
    expect(groupHeading(view({ classDescription: " ", className: null, classGuid: null }).device)).toBe(t.otherDevices);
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
      t.otherDevices,
    ]);
  });

  it("puts the catch-all Diğer cihazlar last in its category", () => {
    const other = [
      view({ name: "Port", className: "Ports", classDescription: "Ports (COM & LPT)", category: "other" }),
      view({ name: "Thing", className: null, classDescription: null, classGuid: null, category: "other" }),
      view({ name: "Battery", className: "Battery", classDescription: "Batteries", category: "other" }),
      view({ name: "TPM", className: "SecurityDevices", classDescription: "Security devices", category: "other" }),
    ];
    expect(groupDevices(other).map((g) => g.heading)).toEqual(["Batteries", "Ports (COM & LPT)", "Security devices", t.otherDevices]);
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
    const thirdParty = view({ name: "Touchpad", driver: driver({ inbox: null }) });
    expect(matchesFilter(failing, "sürücü hatası")).toBe(true);
    expect(matchesFilter(failing, "kod 10")).toBe(true);
    expect(matchesFilter(disabled, "devre dışı")).toBe(true);
    expect(matchesFilter(missing, "sürücü kurulu değil")).toBe(true);
    expect(matchesFilter(missing, "sürücü eksik")).toBe(true);
    expect(matchesFilter(keyboard, "sürücü gerekmiyor")).toBe(true);
    expect(matchesFilter(thirdParty, "üçüncü taraf")).toBe(true);
    expect(matchesFilter(view(), "üçüncü taraf")).toBe(false);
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
        inbox: null,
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
    const inbox = view({ name: "Kernel Debug Adapter", driver: driver({ inbox: "deviceSpecific", infName: "kdnic.inf", signature: null }) });
    for (const q of ["9.0.11903", "dtt ui", "microsoft değil", "sectigo", "intel corporation", "üçüncü taraf paketi"]) {
      expect(matchesFilter(intel, q), q).toBe(true);
    }
    expect(matchesFilter(inbox, "windows ile gelir")).toBe(true);
    expect(matchesFilter(inbox, "denetlenmedi")).toBe(true);
    expect(matchesFilter(inbox, "üçüncü taraf")).toBe(false);
  });

  it("does not match every device on Bilinmiyor, the status all of them have before a search", () => {
    const unknown = tr.status.unknown;
    expect(matchesFilter(view({ name: "PCI Express Root Port" }), unknown)).toBe(false);
    expect(matchesFilter(view({ name: `${unknown} cihaz` }), unknown)).toBe(true);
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
    expect(texts([view({}, searched), view({ name: "b" }, searched)])).toEqual(["1 sınıfta 2 cihaz."]);
    expect(
      texts([
        view({ name: "a", driver: null }, { status: "missingDriver" }),
        view({ name: "b", driver: null }, { status: "missingDriver" }),
        view({ name: "c", state: state({ started: false, problem: 10 }) }, searched),
        view({ name: "d", className: "Net", driver: driver({ inbox: null }) }, searched),
      ]),
    ).toEqual([
      "2 sınıfta 4 cihaz.",
      "2 cihazın çalışan sürücüsü yok.",
      "1 sürücü başlatılamadı.",
      "1 cihaz üçüncü taraf sürücü kullanıyor.",
    ]);
  });

  it("keeps the noun singular after a number, as Turkish does", () => {
    const failing = state({ started: false, problem: 43 });
    expect(
      texts([
        view({ name: "a", state: failing, driver: driver({ inbox: null }) }, searched),
        view({ name: "b", state: failing, driver: driver({ inbox: null }) }, searched),
        view({ name: "c", driver: null }, { status: "missingDriver" }),
      ]),
    ).toEqual([
      "1 sınıfta 3 cihaz.",
      "1 cihazın çalışan sürücüsü yok.",
      "2 sürücü başlatılamadı.",
      "2 cihaz üçüncü taraf sürücü kullanıyor.",
    ]);
  });

  it("gives each finding the filter that lists exactly its devices", () => {
    const views = [
      view({ name: "a", driver: null }, { status: "missingDriver" }),
      view({ name: "b", state: state({ started: false, problem: 43 }) }),
      view({ name: "c", driver: driver({ inbox: null }) }),
      view({ name: "d" }),
    ];
    const sentences = inventorySummary(views);
    expect(sentences.map((s) => s.kind)).toEqual(["count", "finding", "finding", "finding", "note"]);
    expect(sentences.map((s) => s.filter)).toEqual([null, tr.status.missingDriver, tr.status.conditionFailed, t.thirdPartyFilter, null]);
    const counts = sentences.map((s) => (s.filter === null ? null : views.filter((v) => matchesFilter(v, s.filter ?? "")).length));
    expect(counts).toEqual([null, 1, 1, 1, null]);
  });

  it("says once, at the end, that no update search has run", () => {
    expect(texts([view(), view({ name: "b" })])).toEqual(["1 sınıfta 2 cihaz.", t.noSearchYet]);
    expect(searchHasRun([view(), view({ name: "b" }, { status: "noDriverNeeded" })])).toBe(false);
    expect(searchHasRun([view(), view({ name: "b" }, { status: "updateAvailable" })])).toBe(true);
  });

  it("says so when Windows reported nothing", () => {
    expect(texts([])).toEqual([t.noneReported]);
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
    expect(statusNote(view())).toBe(t.noSearchYet);
    expect(statusNote(view({}, { status: "noDriverNeeded" }))).toBe(t.noteInbox);
    expect(statusNote(view({ driver: null }, { status: "noDriverNeeded" }))).toBe(t.noteRawMode);
    expect(statusNote(view({}, { status: "missingDriver" }))).toBeNull();
  });

  it("says a device the Catalog has not reached yet is checked there when opened, with no warning", () => {
    const pending = view({ name: "gpu" }, { status: "unknown", check: "catalogPending" });
    expect(statusNote(pending)).toBe(tr.results.check.catalogPendingDetail);
    const summary = inventorySummary([pending, view({ name: "x" }, { status: "upToDate", check: "complete" })]);
    expect(summary.map((s) => s.text)).toContain(t.summaryCatalogPending(1));
    expect(summary.some((s) => s.kind === "finding")).toBe(false);
  });

  it("explains why a touchpad's in-box mouse collection is not Sürücü gerekmiyor", () => {
    const parent = "ACPI\\MSNB0001\\4&38b8bff3&0";
    const pad = view({ name: "HID touch pad", className: "HIDClass", parent, hardwareIds: ["HID\\VID_06CB&UP:000D_U:0005", "HID_DEVICE_UP:000D_U:0005"] });
    const mouse = view({ name: "HID mouse", className: "Mouse", parent: parent.toLowerCase(), driver: driver({ inbox: "deviceSpecific" }) });
    const usbMouse = view({ name: "USB mouse", className: "Mouse", parent: "USB\\VID_17EF&PID_60D1\\5&2f69f432&0&8" });
    const parents = touchpadParents([pad, mouse, usbMouse]);
    expect(isTouchpadPart(pad.device, parents)).toBe(true);
    expect(isTouchpadPart(mouse.device, parents)).toBe(true);
    expect(isTouchpadPart(usbMouse.device, parents)).toBe(false);
    expect(statusNote(mouse, true)).toBe(t.noteTouchpad(tr.status.noDriverNeeded));
    expect(statusNote(pad, true)).toBe(t.noSearchYet);
  });

  it("explains categories the app never updates", () => {
    expect(categoryNote("firmware")).toBe(t.noteFirmware);
    expect(categoryNote("software")).toBe(t.noteSoftware);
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
    expect(inventorySummary(listedViews(views, false))[0]?.text).toBe("1 sınıfta 1 cihaz.");
  });

  it("leaves devices the search left out off the list unless asked", () => {
    const views = [view({ name: "a" }, { check: "complete" }), view({ name: "b" }, { check: "leftOut" })];
    expect(listedViews(views, false, false).map((v) => v.device.name)).toEqual(["a"]);
    expect(listedViews(views, false, true)).toHaveLength(2);
  });
});
