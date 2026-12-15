import { afterEach, describe, expect, it } from "vitest";
import { enMessages } from "./en";
import { currentLanguage, formatCount, formatDecimal, locale, months, setLanguage, tr } from "./index";
import { trMessages } from "./tr";

afterEach(() => setLanguage("tr"));

/** Every leaf's path and kind ("string", "function", "array:3", "number"). */
function shape(value: unknown, path = ""): string[] {
  if (Array.isArray(value)) return [`${path}: array:${value.length}`];
  if (typeof value === "object" && value !== null) {
    return Object.keys(value)
      .sort()
      .flatMap((key) => shape((value as Record<string, unknown>)[key], `${path}.${key}`));
  }
  return [`${path}: ${typeof value}`];
}

describe("i18n", () => {
  it("starts in Turkish", () => {
    expect(currentLanguage()).toBe("tr");
    expect(tr.assistant.send).toBe("Gönder");
    expect(locale()).toBe("tr-TR");
  });

  it("switches every text, also through a section captured before the switch", () => {
    const T = tr.assistant;
    const stage = tr.job.stage;
    setLanguage("en");
    expect(currentLanguage()).toBe("en");
    expect(T.send).toBe("Send");
    expect(tr.job.stage).toBe(stage);
    expect(stage.installing).toBe("Installing");
    expect(tr.assistant.examples[0]).toMatch(/^Why/);
    expect(tr.devices.summaryUpdates(1)).toBe("Updates for 1 device.");
  });

  it("formats numbers and months for the language", () => {
    expect(formatCount(11000)).toBe("11.000");
    expect(formatDecimal(12.4, 1)).toBe("12,4");
    expect(months()[2]).toBe("Mart");
    setLanguage("en");
    expect(formatCount(11000)).toBe("11,000");
    expect(formatDecimal(12.4, 1)).toBe("12.4");
    expect(months()[2]).toBe("March");
    expect(locale()).toBe("en-GB");
  });

  it("switches back to Turkish", () => {
    setLanguage("en");
    setLanguage("tr");
    expect(tr.assistant.send).toBe("Gönder");
    expect(tr.assistant.examples).toEqual(trMessages.assistant.examples);
    expect(tr.devices.summaryUpdates(2)).toBe("2 cihaz için güncelleme var.");
  });

  it("never changes the dictionaries themselves", () => {
    setLanguage("en");
    expect(trMessages.assistant.send).toBe("Gönder");
  });

  it("has the same keys, kinds and list lengths in both languages", () => {
    expect(shape(enMessages)).toEqual(shape(trMessages));
  });
});
