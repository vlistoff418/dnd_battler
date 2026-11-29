import { invoke, isTauri } from "@tauri-apps/api/core";
import type { S0ErrorCode } from "../generated/s0/S0ErrorCode";
import type { S0Request } from "../generated/s0/S0Request";
import type { S0Response } from "../generated/s0/S0Response";
import {
  asS0Error,
  loadRequest,
  saveRawRequest,
  saveRequest,
  serializeS0Request,
} from "./ipc";

export const S0_SMOKE_REQUEST_ID = "s0-native-smoke-v1";

const S0_SMOKE_MISSING_REQUEST_ID = "s0-native-smoke-missing-v1";
const EXPECTED_REQUEST: S0Request = {
  contractVersion: 1,
  requestId: S0_SMOKE_REQUEST_ID,
  payload: {
    kind: "echo",
    text: "Привет, 世界 🧭",
    safeInteger: 42,
  },
};

type SmokeCheck = {
  id: string;
  status: "passed" | "failed" | "not_verified";
  code: string;
};

export type S0SmokeReport = {
  reportVersion: 1;
  native: boolean;
  status: "passed" | "failed" | "not_verified";
  checks: SmokeCheck[];
};

class SmokeAssertion extends Error {}

function assertSmoke(condition: unknown, code: string): asserts condition {
  if (!condition) {
    throw new SmokeAssertion(code);
  }
}

function errorCode(error: unknown): string {
  if (error instanceof SmokeAssertion) {
    return error.message;
  }
  return asS0Error(error)?.code ?? "IPC_TRANSPORT_FAILURE";
}

async function runCheck(
  id: string,
  operation: () => Promise<string>,
): Promise<SmokeCheck> {
  try {
    return { id, status: "passed", code: await operation() };
  } catch (error) {
    return { id, status: "failed", code: errorCode(error) };
  }
}

async function expectError(
  id: string,
  expectedCode: S0ErrorCode,
  operation: () => Promise<unknown>,
): Promise<SmokeCheck> {
  return runCheck(id, async () => {
    try {
      await operation();
    } catch (error) {
      const actualCode = asS0Error(error)?.code;
      assertSmoke(actualCode === expectedCode, actualCode ?? "IPC_TRANSPORT_FAILURE");
      return actualCode;
    }
    throw new SmokeAssertion(`EXPECTED_${expectedCode}`);
  });
}

function assertRequest(actual: S0Request): void {
  assertSmoke(actual.contractVersion === EXPECTED_REQUEST.contractVersion, "CONTRACT_MISMATCH");
  assertSmoke(actual.requestId === EXPECTED_REQUEST.requestId, "REQUEST_ID_MISMATCH");
  assertSmoke(actual.payload.kind === "echo", "PAYLOAD_TAG_MISMATCH");
  assertSmoke(actual.payload.text === EXPECTED_REQUEST.payload.text, "UNICODE_MISMATCH");
  assertSmoke(
    actual.payload.safeInteger === EXPECTED_REQUEST.payload.safeInteger,
    "SAFE_INTEGER_MISMATCH",
  );
}

function assertResponse(response: S0Response): void {
  assertSmoke(response.contractVersion === 1, "CONTRACT_MISMATCH");
  assertSmoke(response.requestId === S0_SMOKE_REQUEST_ID, "REQUEST_ID_MISMATCH");
  assertSmoke(response.committed, "MISSING_COMMIT_ACK");
  assertSmoke(response.payload.kind === "echo", "PAYLOAD_TAG_MISMATCH");
  assertSmoke(response.payload.text === EXPECTED_REQUEST.payload.text, "UNICODE_MISMATCH");
  assertSmoke(
    response.payload.safeInteger === EXPECTED_REQUEST.payload.safeInteger,
    "SAFE_INTEGER_MISMATCH",
  );
}

async function roundtripCheck(): Promise<SmokeCheck> {
  return runCheck("unicode-tagged-roundtrip", async () => {
    let resultCode = "COMMITTED_AND_LOADED";
    try {
      const existing = await loadRequest(S0_SMOKE_REQUEST_ID);
      assertRequest(existing);
      resultCode = "LOADED_EXISTING";
    } catch (error) {
      if (asS0Error(error)?.code !== "REQUEST_NOT_FOUND") {
        throw error;
      }
    }

    if (resultCode === "COMMITTED_AND_LOADED") {
      assertResponse(await saveRequest(EXPECTED_REQUEST));
    }
    assertRequest(await loadRequest(S0_SMOKE_REQUEST_ID));
    return resultCode;
  });
}

async function commandRejectionCheck(id: string, command: string): Promise<SmokeCheck> {
  return runCheck(id, async () => {
    try {
      await invoke(command);
    } catch {
      return "REJECTED";
    }
    throw new SmokeAssertion("UNDECLARED_COMMAND_RESOLVED");
  });
}

async function remoteFetchCheck(): Promise<SmokeCheck> {
  return runCheck("remote-fetch-rejected", async () => {
    const probeUrl = "https://s0-remote-probe.invalid/";

    let violationDetected = false;

    const onViolation = (event: SecurityPolicyViolationEvent) => {
      if (
        event.effectiveDirective === "connect-src" &&
        event.disposition === "enforce" &&
        event.blockedURI === probeUrl
      ) {
        violationDetected = true;
      }
    };

    document.addEventListener("securitypolicyviolation", onViolation);

    try {
      let rejected = false;

      try {
        await fetch(probeUrl, {
          cache: "no-store",
          mode: "cors",
          signal: AbortSignal.timeout(3_000),
        });
      } catch {
        rejected = true;
      }

      assertSmoke(rejected, "REMOTE_FETCH_RESOLVED");

      await new Promise<void>((resolve) => setTimeout(resolve, 500));

      assertSmoke(violationDetected, "CSP_ATTRIBUTION_NOT_VERIFIED");

      return "REJECTED_BY_CSP";
    } finally {
      document.removeEventListener("securitypolicyviolation", onViolation);
    }
  });
}

export async function runNativeS0Smoke(): Promise<S0SmokeReport> {
  if (!isTauri()) {
    return {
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
    };
  }

  const oversizedPayload: S0Request = {
    contractVersion: 1,
    requestId: "s0-smoke-payload-limit-v1",
    payload: { kind: "echo", text: "x".repeat(4_097), safeInteger: 0 },
  };
  const checks = await Promise.all([
    roundtripCheck(),
    expectError("malformed-raw-rejected", "MALFORMED_REQUEST", () =>
      saveRawRequest("{not-json"),
    ),
    expectError("unsupported-version-rejected", "UNSUPPORTED_CONTRACT_VERSION", () =>
      saveRawRequest(
        serializeS0Request({
          ...EXPECTED_REQUEST,
          contractVersion: 2,
          requestId: "s0-smoke-version-v1",
        }),
      ),
    ),
    expectError("oversized-payload-rejected", "PAYLOAD_TOO_LARGE", () =>
      saveRequest(oversizedPayload),
    ),
    expectError("oversized-raw-rejected", "REQUEST_TOO_LARGE", () =>
      saveRawRequest(" ".repeat(65_537)),
    ),
    expectError("missing-load-rejected", "REQUEST_NOT_FOUND", () =>
      loadRequest(S0_SMOKE_MISSING_REQUEST_ID),
    ),
    commandRejectionCheck("undeclared-command-rejected", "s0_undeclared_command"),
    commandRejectionCheck("shell-api-unavailable", "plugin:shell|execute"),
    commandRejectionCheck("sql-api-unavailable", "plugin:sql|execute"),
    remoteFetchCheck(),
  ]);

  return {
    reportVersion: 1,
    native: true,
    status: checks.every((check) => check.status === "passed") ? "passed" : "failed",
    checks,
  };
}
