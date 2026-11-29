import { describe, expect, it } from "vitest";
import type { S0Request } from "./generated/s0/S0Request";
import { asS0Error, serializeS0Request } from "./s0/ipc";

describe("S0 IPC adapter", () => {
  it("serializes a generated Unicode tagged request as raw JSON", () => {
    const request: S0Request = {
      contractVersion: 1,
      requestId: "request-🧭",
      payload: { kind: "echo", text: "Привет, 世界", safeInteger: 42 },
    };

    const raw = serializeS0Request(request);

    expect(JSON.parse(raw)).toEqual(request);
    expect(raw).toContain('"kind":"echo"');
  });

  it("recognizes structured application errors without accepting transport strings", () => {
    const error = {
      contractVersion: 1,
      requestId: null,
      code: "REQUEST_TOO_LARGE",
      message: "Safe boundary message.",
    };

    expect(asS0Error(error)).toEqual(error);
    expect(asS0Error("request failed with an internal path")).toBeNull();
    expect(asS0Error({ ...error, code: "UNDECLARED_CODE" })).toBeNull();
  });
});
