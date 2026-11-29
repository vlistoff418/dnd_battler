import { invoke, isTauri } from "@tauri-apps/api/core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { runNativeS0Smoke } from "./s0/smoke";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: vi.fn(),
}));

describe("S0 native smoke environment boundary", () => {
  afterEach(() => {
    vi.clearAllMocks();
    vi.unstubAllGlobals();
  });

  it("returns not_verified in a non-Tauri host without IPC or remote fetch", async () => {
    vi.mocked(isTauri).mockReturnValue(false);
    const fetchMock = vi.fn();
    vi.stubGlobal("fetch", fetchMock);

    const report = await runNativeS0Smoke();

    expect(report).toEqual({
      reportVersion: 1,
      native: false,
      status: "not_verified",
      checks: [
        {
          id: "native-webview-required",
          status: "not_verified",
          code: "BROWSER_IS_NOT_NATIVE_EVIDENCE",
        },
      ],
    });
    expect(invoke).not.toHaveBeenCalled();
    expect(fetchMock).not.toHaveBeenCalled();
  });
});
