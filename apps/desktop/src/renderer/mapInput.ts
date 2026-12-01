import type { GridPosition } from "../generated/combat/GridPosition";
import type { MapGrid } from "../generated/combat/MapGrid";

// Coordinates are measured in grid cells, independently of zoom and DPI.
export type GridPoint = { x: number; y: number };
const CENTER_MARGIN = 0.25;

export function cellAtPoint(point: GridPoint, grid: MapGrid): GridPosition | null {
  const x = Math.floor(point.x);
  const y = Math.floor(point.y);
  return Number.isFinite(x) && Number.isFinite(y) && x >= 0 && y >= 0 &&
    x < grid.widthCells && y < grid.heightCells ? { x, y } : null;
}

// The central 50% square is the deliberate hover target. Clip the pointer
// segment against these squares rather than sampling event endpoints, so a
// fast diagonal cannot invent an orthogonal step or skip a crossed center.
function bandInterval(start: number, delta: number, cell: number): [number, number] | null {
  const lo = cell + CENTER_MARGIN;
  const hi = cell + 1 - CENTER_MARGIN;
  if (delta === 0) return start >= lo && start <= hi ? [0, 1] : null;
  const a = (lo - start) / delta;
  const b = (hi - start) / delta;
  const enter = Math.max(0, Math.min(a, b));
  const leave = Math.min(1, Math.max(a, b));
  return enter <= leave ? [enter, leave] : null;
}

export function crossedCellCenters(from: GridPoint, to: GridPoint, grid: MapGrid): GridPosition[] {
  if (![from.x, from.y, to.x, to.y].every(Number.isFinite)) return [];
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const hits: { cell: GridPosition; time: number }[] = [];
  // Visit only columns crossed by the segment and rows crossed within each
  // column's central band. Work is bounded by the map dimensions.
  const minX = Math.max(0, Math.floor(Math.min(from.x, to.x)));
  const maxX = Math.min(grid.widthCells - 1, Math.floor(Math.max(from.x, to.x)));
  for (let x = minX; x <= maxX; x++) {
    const interval = bandInterval(from.x, dx, x);
    if (!interval) continue;
    const a = from.y + dy * interval[0];
    const b = from.y + dy * interval[1];
    const minY = Math.max(0, Math.floor(Math.min(a, b)));
    const maxY = Math.min(grid.heightCells - 1, Math.floor(Math.max(a, b)));
    for (let y = minY; y <= maxY; y++) {
      const vertical = bandInterval(from.y, dy, y);
      if (!vertical) continue;
      const enter = Math.max(interval[0], vertical[0]);
      const leave = Math.min(interval[1], vertical[1]);
      if (enter <= leave) hits.push({ cell: { x, y }, time: enter });
    }
  }
  return hits.sort((a, b) => a.time - b.time).map(({ cell }) => cell);
}

export function keyboardStep(key: string, code: string): GridPosition | null {
  // Physical letter keys work with both RU and EN layouts. Numpad codes
  // work with Num Lock either on or off (when the browser supplies a code).
  switch (code) {
    case "KeyQ": case "Numpad7": return { x: -1, y: -1 };
    case "KeyE": case "Numpad9": return { x: 1, y: -1 };
    case "KeyZ": case "Numpad1": return { x: -1, y: 1 };
    case "KeyC": case "Numpad3": return { x: 1, y: 1 };
    case "Numpad8": return { x: 0, y: -1 };
    case "Numpad2": return { x: 0, y: 1 };
    case "Numpad4": return { x: -1, y: 0 };
    case "Numpad6": return { x: 1, y: 0 };
  }
  switch (key) {
    case "ArrowUp": return { x: 0, y: -1 };
    case "ArrowDown": return { x: 0, y: 1 };
    case "ArrowLeft": return { x: -1, y: 0 };
    case "ArrowRight": return { x: 1, y: 0 };
    default: return null;
  }
}

export function stepCursor(cursor: GridPosition, delta: GridPosition, grid: MapGrid): GridPosition {
  const target = { x: cursor.x + delta.x, y: cursor.y + delta.y };
  // Do not turn a diagonal into an orthogonal step at a map boundary.
  return cellAtPoint(target, grid) ?? cursor;
}

/** A keyboard action resets the pointer segment, not the last screen point.
 * Layout-induced pointer events at the same coordinates cannot steal focus. */
export class PointerRoute {
  private lastScreen: GridPoint | null = null;
  private previous: GridPoint | null = null;

  resetSegment(): void { this.previous = null; }

  begin(screen: GridPoint, world: GridPoint): void {
    this.lastScreen = screen;
    this.previous = world;
  }

  move(screen: GridPoint, world: GridPoint, grid: MapGrid, centered: boolean): GridPosition[] {
    if (this.lastScreen?.x === screen.x && this.lastScreen.y === screen.y) return [];
    this.lastScreen = screen;
    if (!centered) {
      this.previous = null;
      const cell = cellAtPoint(world, grid);
      return cell ? [cell] : [];
    }
    const previous = this.previous ?? world;
    this.previous = world;
    return crossedCellCenters(previous, world, grid);
  }
}
