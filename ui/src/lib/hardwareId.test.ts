import { describe, expect, it } from "vitest";
import { parseHardwareId, type DecodedHardwareId } from "./hardwareId";

/** [label, value, meaning] per segment. */
function fields(decoded: DecodedHardwareId | null) {
  return decoded?.segments.map((s) => [s.label, s.value, s.meaning]);
}

describe("parseHardwareId", () => {
  it("decodes a PCI ID, including the subsystem vendor", () => {
    const decoded = parseHardwareId("PCI\\VEN_8086&DEV_A0F0&SUBSYS_00748086&REV_20");
    expect(decoded?.bus).toBe("pci");
    expect(fields(decoded)).toEqual([
      ["Veri yolu", "PCI", null],
      ["Üretici", "8086", "Intel"],
      ["Cihaz", "A0F0", null],
      ["Alt sistem", "00748086", "Intel"],
      ["Revizyon", "20", null],
    ]);
  });

  it("records where each segment sits in the original string", () => {
    const id = "PCI\\VEN_8086&DEV_A0F0&SUBSYS_00748086&REV_20";
    const decoded = parseHardwareId(id);
    expect(decoded?.segments.map((s) => id.slice(s.start, s.end))).toEqual([
      "PCI", "VEN_8086", "DEV_A0F0", "SUBSYS_00748086", "REV_20",
    ]);
  });

  it("decodes a USB ID with the USB vendor namespace", () => {
    expect(fields(parseHardwareId("USB\\VID_046D&PID_C52B&REV_2410"))).toEqual([
      ["Veri yolu", "USB", null],
      ["Üretici", "046D", "Logitech"],
      ["Ürün", "C52B", null],
      ["Revizyon", "2410", null],
    ]);
    // 8087 is Intel on USB; 8086 is Intel on PCI and unknown on USB.
    expect(parseHardwareId("USB\\VID_8087&PID_0033")?.segments[1]?.meaning).toBe("Intel");
    expect(parseHardwareId("USB\\VID_8086&PID_0033")?.segments[1]?.meaning).toBeNull();
  });

  it("decodes a HID ID with interface and collection", () => {
    const decoded = parseHardwareId("HID\\VID_046D&PID_C52B&REV_1211&MI_01&Col01");
    expect(decoded?.bus).toBe("hid");
    expect(fields(decoded)).toEqual([
      ["Veri yolu", "HID", null],
      ["Üretici", "046D", "Logitech"],
      ["Ürün", "C52B", null],
      ["Revizyon", "1211", null],
      ["Arabirim", "01", null],
      ["Koleksiyon", "01", null],
    ]);
  });

  it("decodes an HD Audio ID, where the subsystem vendor comes first", () => {
    expect(fields(parseHardwareId("HDAUDIO\\FUNC_01&VEN_10EC&DEV_0257&SUBSYS_17AA2258&REV_1000"))).toEqual([
      ["Veri yolu", "HDAUDIO", null],
      ["İşlev", "01", "Ses"],
      ["Üretici", "10EC", "Realtek"],
      ["Cihaz", "0257", null],
      ["Alt sistem", "17AA2258", "Lenovo"],
      ["Revizyon", "1000", null],
    ]);
    expect(parseHardwareId("INTELAUDIO\\FUNC_01&VEN_10EC&DEV_0236&SUBSYS_10280B0B&REV_1000")?.bus).toBe("hdaudio");
  });

  it("keeps an ACPI ID without keys as one segment", () => {
    expect(fields(parseHardwareId("ACPI\\INT33A1"))).toEqual([
      ["Veri yolu", "ACPI", null],
      ["Kimlik", "INT33A1", null],
    ]);
  });

  it("keeps the rest of an unknown bus as one segment, labelled by its enumerator", () => {
    const id = "SWD\\MMDEVAPI\\{0.0.0.00000000}.{8f2a7c41-58d3-4b62-9b7e-2f6c1d0a9e35}";
    const decoded = parseHardwareId(id);
    expect(decoded?.bus).toBe("other");
    expect(fields(decoded)).toEqual([
      ["Numaralandırıcı", "SWD", null],
      ["Kimlik", "MMDEVAPI\\{0.0.0.00000000}.{8f2a7c41-58d3-4b62-9b7e-2f6c1d0a9e35}", null],
    ]);
    expect(parseHardwareId("ROOT\\NET\\0000")?.segments[0]?.label).toBe("Numaralandırıcı");
    expect(parseHardwareId("{5d624f94-8850-40c3-a3fa-a4fd2080baf3}\\vwifimp_wfd")?.segments[0]?.label).toBe("Numaralandırıcı");
    // Real buses keep "Bus", ACPI included.
    expect(parseHardwareId("ACPI\\INT33A1")?.segments[0]?.label).toBe("Veri yolu");
  });

  it("falls back to one segment when a known bus carries an unknown key", () => {
    expect(fields(parseHardwareId("USB\\ROOT_HUB30&VID8086&PID51ED&REV0001"))).toEqual([
      ["Veri yolu", "USB", null],
      ["Kimlik", "ROOT_HUB30&VID8086&PID51ED&REV0001", null],
    ]);
  });

  it("decodes lowercase input and shows values as written", () => {
    expect(fields(parseHardwareId("pci\\ven_10de&dev_1f9f&subsys_0b0b1028&rev_a1"))).toEqual([
      ["Veri yolu", "pci", null],
      ["Üretici", "10de", "NVIDIA"],
      ["Cihaz", "1f9f", null],
      ["Alt sistem", "0b0b1028", "Dell"],
      ["Revizyon", "a1", null],
    ]);
  });

  it("returns null for an empty ID", () => {
    expect(parseHardwareId("")).toBeNull();
    expect(parseHardwareId("   ")).toBeNull();
  });

  it("treats an ID without a bus as one segment", () => {
    expect(fields(parseHardwareId("GenDisk"))).toEqual([["Kimlik", "GenDisk", null]]);
  });
});
