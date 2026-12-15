import { describe, expect, it } from "vitest";
import { tr } from "../i18n";
import { toAppError } from "./remote";

describe("toAppError", () => {
  it("passes an AppError through unchanged", () => {
    const error = { code: "platform", message: "Windows did not answer.", detail: "CR_FAILURE", retriable: true } as const;
    expect(toAppError(error)).toBe(error);
  });

  it("wraps anything else with its text as the detail", () => {
    expect(toAppError(new Error("IPC closed"))).toEqual({
      code: "internal",
      message: tr.app.requestFailed,
      detail: "IPC closed",
      retriable: true,
    });
    expect(toAppError("boom").detail).toBe("boom");
  });
});
