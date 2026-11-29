import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

type TauriConfig = {
  app: {
    withGlobalTauri: boolean;
    windows: Array<{ label: string; url?: string }>;
    security: {
      capabilities: string[];
      csp: string;
      devCsp: string;
    };
  };
  plugins?: Record<string, unknown>;
};

type Capability = {
  identifier: string;
  windows: string[];
  permissions: string[];
  remote?: unknown;
};

type DesktopManifest = {
  dependencies: Record<string, string>;
  devDependencies: Record<string, string>;
};

function readText(relativePath: string): string {
  return readFileSync(new URL(relativePath, import.meta.url), "utf8");
}

function readJson<T>(relativePath: string): T {
  return JSON.parse(readText(relativePath)) as T;
}

function parseCsp(csp: string): Map<string, string[]> {
  const directives = new Map<string, string[]>();
  for (const rawDirective of csp.split(";")) {
    const [name, ...sources] = rawDirective.trim().split(/\s+/).filter(Boolean);
    if (name) {
      directives.set(name, sources);
    }
  }
  return directives;
}

const config = readJson<TauriConfig>("../src-tauri/tauri.conf.json");
const capability = readJson<Capability>("../src-tauri/capabilities/s0.json");

describe("S0 static Tauri security configuration", () => {
  it("keeps the production window local and confines development CSP exceptions", () => {
    const productionCsp = config.app.security.csp;
    const production = parseCsp(productionCsp);

    expect(config.app.windows).toHaveLength(1);
    expect(config.app.windows[0]).toMatchObject({ label: "main" });
    expect(config.app.windows[0]).not.toHaveProperty("url");
    expect(production.get("default-src")).toEqual(["'self'"]);
    expect(production.get("connect-src")).toEqual([
      "'self'",
      "ipc:",
      "http://ipc.localhost",
    ]);
    for (const directive of ["object-src", "base-uri", "form-action", "frame-ancestors"]) {
      expect(production.get(directive)).toEqual(["'none'"]);
    }

    const networkSources = [...production.values()]
      .flat()
      .filter((source) => /^(?:https?|wss?):/i.test(source));
    expect(networkSources).toEqual(["http://ipc.localhost"]);
    expect(productionCsp).not.toMatch(/'unsafe-(?:eval|inline)'/);
    expect(productionCsp).not.toMatch(/(?:^|\s)\*(?:\s|;|$)/);
    for (const developmentOnlySource of [
      "ws://localhost:1420",
      "ws://127.0.0.1:1420",
      "'unsafe-inline'",
    ]) {
      expect(config.app.security.devCsp).toContain(developmentOnlySource);
      expect(productionCsp).not.toContain(developmentOnlySource);
    }
  });

  it("grants no permissions or remote origins to the sole main-window capability", () => {
    expect(config.app.security.capabilities).toEqual(["s0"]);
    expect(capability).toMatchObject({
      identifier: "s0",
      windows: ["main"],
      permissions: [],
    });
    expect(capability).not.toHaveProperty("remote");
  });

  it("declares no Tauri plugins and exposes no global Tauri object", () => {
    const manifest = readJson<DesktopManifest>("../package.json");
    const dependencyNames = Object.keys({
      ...manifest.dependencies,
      ...manifest.devDependencies,
    });

    expect(config.plugins ?? {}).toEqual({});
    expect(config.app.withGlobalTauri).toBe(false);
    expect(dependencyNames.filter((name) => name.startsWith("@tauri-apps/plugin-"))).toEqual([]);
    expect(readText("../src-tauri/Cargo.toml")).not.toMatch(/tauri-plugin-/i);
  });

  it("registers only the two typed S0 application commands", () => {
    const mainSource = readText("../src-tauri/src/main.rs");
    const handler = mainSource.match(/generate_handler!\[([^\]]*)\]/);
    const commands = (handler?.[1] ?? "")
      .split(",")
      .map((command) => command.trim())
      .filter(Boolean);

    expect(commands).toEqual(["s0_ipc::s0_commit", "s0_ipc::s0_load"]);
    expect(mainSource).not.toMatch(/\.plugin\s*\(/);
  });
});
