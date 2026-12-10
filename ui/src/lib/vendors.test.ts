import { describe, expect, it } from "vitest";
import { shortProviderName, vendorName } from "./vendors";

describe("vendorName", () => {
  it("keys PCI and USB vendor IDs by namespace", () => {
    expect(vendorName("pci", "8086")).toBe("Intel");
    expect(vendorName("usb", "8087")).toBe("Intel");
    expect(vendorName("usb", "8086")).toBeNull();
    expect(vendorName("pci", "10de")).toBe("NVIDIA");
  });
});

describe("shortProviderName", () => {
  it("drops the legal form and (R), and uses the brand for long names", () => {
    expect(shortProviderName("Intel Corporation")).toBe("Intel");
    expect(shortProviderName("Intel(R) Corporation")).toBe("Intel");
    expect(shortProviderName("INTEL")).toBe("Intel");
    expect(shortProviderName("Realtek Semiconductor Corp.")).toBe("Realtek");
    expect(shortProviderName("Advanced Micro Devices, Inc.")).toBe("AMD");
    expect(shortProviderName("Dell Inc.")).toBe("Dell");
    expect(shortProviderName("Samsung Electronics Co., Ltd.")).toBe("Samsung Electronics");
  });

  it("keeps names that are already short, and never returns nothing", () => {
    expect(shortProviderName("Microsoft")).toBe("Microsoft");
    expect(shortProviderName("Goodix")).toBe("Goodix");
    expect(shortProviderName("Alps Alpine")).toBe("Alps Alpine");
    expect(shortProviderName("  Inc. ")).toBe("Inc.");
  });
});
