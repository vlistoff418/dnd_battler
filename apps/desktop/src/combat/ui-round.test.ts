import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { CommandEnvelope } from "../generated/combat/CommandEnvelope";
import {
  buildCommand,
  LOCAL_OPERATOR_CONTROLLER,
  newCommandId,
  newCorrelationId,
} from "./commands";

const FIXTURE_URL = new URL(
  "../../../../packages/contracts/combat/v1/fixtures/ui-round-commands.json",
  import.meta.url,
);

function fixtureCommands(): CommandEnvelope[] {
  return JSON.parse(readFileSync(FIXTURE_URL, "utf8")) as CommandEnvelope[];
}

describe("ui-round command envelopes", () => {
  it("rebuilds the canonical fixture envelopes field for field", () => {
    const fixture = fixtureCommands();
    expect(fixture).toHaveLength(19);

    const rebuilt = fixture.map((command) =>
      buildCommand({
        commandId: command.commandId,
        encounterId: command.encounterId,
        expectedRevision: command.expectedRevision,
        actor: command.actor,
        correlationId: command.correlationId,
        payload: command.payload,
      }),
    );

    // The UI gateway client must emit exactly the envelopes the Rust
    // exporter committed as the canonical UI-path scenario.
    expect(rebuilt).toEqual(fixture);
    expect(
      rebuilt.every(
        (command) =>
          command.source.kind === "human" &&
          command.source.controllerId === LOCAL_OPERATOR_CONTROLLER,
      ),
    ).toBe(true);
  });

  it("survives the IPC JSON round trip unchanged", () => {
    const fixture = fixtureCommands();
    for (const command of fixture) {
      expect(JSON.parse(JSON.stringify(command))).toEqual(command);
    }
  });

  it("generates unique, contract-valid IDs at runtime", () => {
    const ids = new Set([newCommandId(), newCommandId(), newCorrelationId()]);
    expect(ids.size).toBe(3);
    for (const id of ids) {
      expect(id.length).toBeGreaterThan(0);
      expect(id.length).toBeLessThanOrEqual(128);
      expect([...id].every((char) => char > "\u001f")).toBe(true);
    }
  });
});
