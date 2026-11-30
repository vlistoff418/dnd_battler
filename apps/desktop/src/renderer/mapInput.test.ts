import assert from "node:assert/strict";
import { describe, it } from "vitest";
import { cellAtPoint, crossedCellCenters, keyboardStep, PointerRoute, stepCursor } from "./mapInput";
import type { MapGrid } from "../generated/combat/MapGrid";

const grid: MapGrid = { widthCells: 12, heightCells: 12, cellSizeFt: 5 };
const point = (x: number, y: number) => ({ x, y });

describe("map movement intentions (BUG-017/018)", () => {
  it("ignores a briefly crossed side cell on a diagonal", () => {
    const route = new PointerRoute();
    route.begin(point(0, 0), point(0.5, 0.5));
    const cells = [
      ...route.move(point(1, 0), point(1.05, 0.9), grid, true),
      ...route.move(point(2, 1), point(1.5, 1.5), grid, true),
    ];
    assert.deepEqual(cells, [point(0, 0), point(1, 1)]);
  });

  it("collects crossed centers in either direction even across skipped pointer samples", () => {
    const diagonal = [point(0, 0), point(1, 1), point(2, 2), point(3, 3)];
    assert.deepEqual(crossedCellCenters(point(0.5, 0.5), point(3.5, 3.5), grid), diagonal);
    assert.deepEqual(crossedCellCenters(point(3.5, 3.5), point(0.5, 0.5), grid), [...diagonal].reverse());
    assert.deepEqual(crossedCellCenters(point(0.5, 2.5), point(3.5, 2.5), grid),
      [point(0, 2), point(1, 2), point(2, 2), point(3, 2)]);
    assert.deepEqual(crossedCellCenters(point(2.5, 0.5), point(2.5, 3.5), grid),
      [point(2, 0), point(2, 1), point(2, 2), point(2, 3)]);
  });

  it("uses cell boundaries only for deliberate clicks and drops, not hover", () => {
    const edge = point(1.02, 0.98);
    assert.deepEqual(cellAtPoint(edge, grid), point(1, 0));
    assert.deepEqual(crossedCellCenters(edge, edge, grid), []);
    assert.deepEqual(crossedCellCenters(point(-4, 0.5), point(0.5, 0.5), grid), [point(0, 0)]);
    assert.deepEqual(crossedCellCenters(point(-4, -4), point(-1, -1), grid), []);
    assert.equal(cellAtPoint(point(12, 0), grid), null);
  });

  it("supports eight keyboard directions independent of language and Num Lock", () => {
    for (const [key, code, dx, dy] of [
      ["ArrowUp", "ArrowUp", 0, -1], ["ArrowDown", "ArrowDown", 0, 1],
      ["ArrowLeft", "ArrowLeft", -1, 0], ["ArrowRight", "ArrowRight", 1, 0],
      ["й", "KeyQ", -1, -1], ["у", "KeyE", 1, -1],
      ["я", "KeyZ", -1, 1], ["с", "KeyC", 1, 1],
      ["Home", "Numpad7", -1, -1], ["9", "Numpad9", 1, -1],
      ["End", "Numpad1", -1, 1], ["3", "Numpad3", 1, 1],
      ["2", "Numpad2", 0, 1], ["4", "Numpad4", -1, 0],
      ["6", "Numpad6", 1, 0], ["8", "Numpad8", 0, -1],
    ] as const) assert.deepEqual(keyboardStep(key, code), point(dx, dy));
    assert.equal(keyboardStep("a", "KeyA"), null);
    assert.deepEqual(stepCursor(point(0, 2), point(-1, -1), grid), point(0, 2));
    assert.deepEqual(stepCursor(point(1, 2), point(-1, -1), grid), point(0, 1));
  });

  it("ignores stationary pointer events after keyboard control and starts a fresh segment", () => {
    const route = new PointerRoute();
    route.move(point(1, 1), point(0.5, 0.5), grid, true);
    route.resetSegment();
    assert.deepEqual(route.move(point(1, 1), point(0.5, 0.5), grid, true), []);
    assert.deepEqual(route.move(point(2, 2), point(3.5, 3.5), grid, true), [point(3, 3)]);
  });
});
