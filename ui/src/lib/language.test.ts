import { describe, expect, it } from "vitest";
import type { Settings } from "../bindings/Settings";
import { LANGUAGE_CHOICES, languageChoice, languageLabel, withLanguageChoice } from "./language";

const base: Settings = {
  sources: [],
  privacyNoticeAccepted: true,
  defaultDryRun: false,
  catalogConcurrency: 1,
  assistant: { enabled: false, webResearch: true },
  language: null,
  autoUpdate: true,
};

describe("language choice", () => {
  it("offers Windows' language first, then each language", () => {
    expect(LANGUAGE_CHOICES).toEqual(["windows", "tr", "en"]);
  });

  it("reads no stored language as following Windows", () => {
    expect(languageChoice(base)).toBe("windows");
    expect(languageChoice({ ...base, language: "en" })).toBe("en");
  });

  it("stores following Windows as no language", () => {
    expect(withLanguageChoice(base, "en").language).toBe("en");
    expect(withLanguageChoice({ ...base, language: "en" }, "windows").language).toBeNull();
    expect(withLanguageChoice(base, "tr")).not.toBe(base);
  });

  it("names each language in that language, whatever the app's language", () => {
    expect(languageLabel("tr")).toBe("Türkçe");
    expect(languageLabel("en")).toBe("English");
  });
});
