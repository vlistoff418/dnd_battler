import { Container, Graphics, Text, WebGLRenderer } from "pixi.js";
import "pixi.js/unsafe-eval";
import type { GridPosition } from "../generated/combat/GridPosition";
import type { MapDefinition } from "../generated/combat/MapDefinition";
import { cellAtPoint, keyboardStep, PointerRoute, type GridPoint } from "./mapInput";

const CELL_SIZE = 48;
const MIN_SCALE = 0.4;
const MAX_SCALE = 3;

export type MapToken = {
  id: string;
  position: GridPosition;
  label: string;
  color: string;
  hpCurrent: number;
  hpMaximum: number;
  active: boolean;
  targeted: boolean;
  draggable: boolean;
};

export type MapScene = {
  map: MapDefinition | null;
  tokens: MapToken[];
  reachable: GridPosition[];
  previewPath: GridPosition[];
  previewValid: boolean;
  cursor: GridPosition | null;
  dragGhost: GridPosition | null;
  movementActive: boolean;
};

export type CombatMapCallbacks = {
  onCellClick: (cell: GridPosition) => void;
  onCellHover: (cell: GridPosition) => void;
  onKeyboardStep: (delta: GridPosition) => void;
  onKeyboardSelect: () => void;
  onTokenDrop: (tokenId: string, cell: GridPosition) => void;
  onCancel: () => void;
};

export type CombatMapController = {
  setScene: (scene: MapScene) => void;
  setLabel: (label: string) => void;
  zoomBy: (factor: number) => void;
  resetCamera: () => void;
  focus: () => void;
  destroy: () => void;
};

const EMPTY_SCENE: MapScene = {
  map: null,
  tokens: [],
  reachable: [],
  previewPath: [],
  previewValid: true,
  cursor: null,
  dragGhost: null,
  movementActive: false,
};

function parseColor(color: string): number {
  const parsed = Number.parseInt(color.replace("#", ""), 16);
  return Number.isNaN(parsed) ? 0x888888 : parsed;
}

/**
 * Pure projection renderer: it draws the snapshot-derived scene and reports
 * pointer/keyboard intentions. It never computes movement legality, costs,
 * or any other rule — those stay behind the Rust gateway.
 */
export async function createCombatMap(
  host: HTMLElement,
  label: string,
  callbacks: CombatMapCallbacks,
): Promise<CombatMapController> {
  const renderer = new WebGLRenderer();
  try {
    await renderer.init({
      width: Math.max(1, host.clientWidth),
      height: Math.max(1, host.clientHeight),
      resolution: window.devicePixelRatio || 1,
      autoDensity: true,
      antialias: true,
      backgroundColor: 0x101722,
      powerPreference: "high-performance",
    });
  } catch {
    throw new Error("WEBGL_INITIALIZATION_FAILED");
  }
  const canvas = renderer.canvas;
  if (!canvas || renderer.context.webGLVersion < 1) {
    renderer.destroy({ removeView: true });
    throw new Error("WEBGL_INITIALIZATION_FAILED");
  }

  const stage = new Container();
  const world = new Container();
  const terrainLayer = new Graphics();
  const highlightLayer = new Graphics();
  const pathLayer = new Graphics();
  const gridLayer = new Graphics();
  const tokenLayer = new Container();
  const cursorLayer = new Graphics();
  stage.addChild(world);
  world.addChild(
    terrainLayer,
    highlightLayer,
    pathLayer,
    gridLayer,
    tokenLayer,
    cursorLayer,
  );

  canvas.tabIndex = 0;
  canvas.setAttribute("role", "application");
  canvas.setAttribute("aria-label", label);
  canvas.className = "combat-map-canvas";
  host.appendChild(canvas);

  let scene: MapScene = EMPTY_SCENE;
  let destroyed = false;
  let scale = 1;
  const camera = { x: 24, y: 24 };
  let panning: { pointerId: number; startX: number; startY: number; cameraX: number; cameraY: number; moved: boolean } | null =
    null;
  let draggingToken: { id: string; pointerId: number } | null = null;
  const pointerRoute = new PointerRoute();

  function applyCamera(): void {
    world.scale.set(scale);
    world.position.set(camera.x, camera.y);
  }

  function pointerToGrid(event: PointerEvent): GridPoint {
    const rect = canvas.getBoundingClientRect();
    return {
      x: (event.clientX - rect.left - camera.x) / scale / CELL_SIZE,
      y: (event.clientY - rect.top - camera.y) / scale / CELL_SIZE,
    };
  }

  function pointerToCell(event: PointerEvent): GridPosition | null {
    return scene.map ? cellAtPoint(pointerToGrid(event), scene.map.grid) : null;
  }

  function reportPointerMotion(event: PointerEvent): void {
    if (!scene.map) return;
    for (const cell of pointerRoute.move(
      { x: event.clientX, y: event.clientY }, pointerToGrid(event), scene.map.grid, scene.movementActive,
    )) {
      callbacks.onCellHover(cell);
    }
  }

  function tokenAt(cell: GridPosition | null): MapToken | null {
    if (!cell) {
      return null;
    }
    return (
      scene.tokens.find(
        (token) => token.position.x === cell.x && token.position.y === cell.y,
      ) ?? null
    );
  }

  function redraw(): void {
    terrainLayer.clear();
    highlightLayer.clear();
    pathLayer.clear();
    gridLayer.clear();
    cursorLayer.clear();
    tokenLayer.removeChildren().forEach((child) => child.destroy());

    if (scene.map) {
      const map = scene.map;
      const width = map.grid.widthCells;
      const height = map.grid.heightCells;
      terrainLayer
        .rect(0, 0, width * CELL_SIZE, height * CELL_SIZE)
        .fill(0x18283a);
      for (const cell of map.difficultCells) {
        terrainLayer
          .rect(
            cell.x * CELL_SIZE,
            cell.y * CELL_SIZE,
            CELL_SIZE,
            CELL_SIZE,
          )
          .fill({ color: 0x4a4327, alpha: 0.7 });
      }
      for (const cell of map.blockedCells) {
        terrainLayer
          .rect(
            cell.x * CELL_SIZE,
            cell.y * CELL_SIZE,
            CELL_SIZE,
            CELL_SIZE,
          )
          .fill({ color: 0x05070a, alpha: 0.95 });
      }
      for (const edge of map.blockedEdges) {
        // A wall is drawn on the shared boundary of its two cells.
        if (edge.a.x === edge.b.x) {
          const y = Math.max(edge.a.y, edge.b.y) * CELL_SIZE;
          terrainLayer
            .moveTo(edge.a.x * CELL_SIZE, y)
            .lineTo((edge.a.x + 1) * CELL_SIZE, y);
        } else {
          const x = Math.max(edge.a.x, edge.b.x) * CELL_SIZE;
          terrainLayer
            .moveTo(x, edge.a.y * CELL_SIZE)
            .lineTo(x, (edge.a.y + 1) * CELL_SIZE);
        }
      }
      terrainLayer.stroke({ color: 0xd9dee6, width: 4, alpha: 0.9 });

      for (const cell of scene.reachable) {
        highlightLayer
          .rect(
            cell.x * CELL_SIZE + 1,
            cell.y * CELL_SIZE + 1,
            CELL_SIZE - 2,
            CELL_SIZE - 2,
          )
          .fill({ color: 0x2f7fbf, alpha: 0.35 });
      }

      for (let column = 0; column <= width; column += 1) {
        gridLayer
          .moveTo(column * CELL_SIZE, 0)
          .lineTo(column * CELL_SIZE, height * CELL_SIZE);
      }
      for (let row = 0; row <= height; row += 1) {
        gridLayer
          .moveTo(0, row * CELL_SIZE)
          .lineTo(width * CELL_SIZE, row * CELL_SIZE);
      }
      gridLayer.stroke({ color: 0x3a4d63, width: 1, alpha: 0.7 });
      gridLayer
        .rect(0, 0, width * CELL_SIZE, height * CELL_SIZE)
        .stroke({ color: 0x9ab5cb, width: 2 });
    }

    const firstPathCell = scene.previewPath.at(0);
    const lastPathCell = scene.previewPath.at(-1);
    if (firstPathCell && lastPathCell) {
      const color = scene.previewValid ? 0x7fe0a8 : 0xff8290;
      pathLayer.moveTo(
        firstPathCell.x * CELL_SIZE + CELL_SIZE / 2,
        firstPathCell.y * CELL_SIZE + CELL_SIZE / 2,
      );
      for (const cell of scene.previewPath) {
        pathLayer.lineTo(
          cell.x * CELL_SIZE + CELL_SIZE / 2,
          cell.y * CELL_SIZE + CELL_SIZE / 2,
        );
      }
      pathLayer.stroke({ color, width: 4, alpha: 0.9 });
      pathLayer
        .circle(
          lastPathCell.x * CELL_SIZE + CELL_SIZE / 2,
          lastPathCell.y * CELL_SIZE + CELL_SIZE / 2,
          6,
        )
        .fill(color);
    }

    for (const token of scene.tokens) {
      const centerX = token.position.x * CELL_SIZE + CELL_SIZE / 2;
      const centerY = token.position.y * CELL_SIZE + CELL_SIZE / 2;
      const radius = CELL_SIZE * 0.36;
      const graphics = new Graphics();
      graphics
        .circle(centerX, centerY, radius)
        .fill(parseColor(token.color))
        .stroke({
          color: token.active ? 0xffc857 : token.targeted ? 0xff8290 : 0xd9dee6,
          width: token.active || token.targeted ? 4 : 2,
        });
      const hpRatio =
        token.hpMaximum > 0
          ? Math.max(0, Math.min(1, token.hpCurrent / token.hpMaximum))
          : 0;
      const barWidth = CELL_SIZE * 0.8;
      const barX = centerX - barWidth / 2;
      const barY = token.position.y * CELL_SIZE + CELL_SIZE - 6;
      graphics
        .rect(barX, barY, barWidth, 4)
        .fill(0x40171d)
        .rect(barX, barY, barWidth * hpRatio, 4)
        .fill(0x57c785);
      const caption = new Text({
        text: token.label,
        style: { fill: 0xffffff, fontSize: 11, fontWeight: "600" },
      });
      caption.anchor.set(0.5, 0.5);
      caption.position.set(centerX, centerY);
      tokenLayer.addChild(graphics, caption);
    }

    if (scene.dragGhost) {
      cursorLayer
        .circle(
          scene.dragGhost.x * CELL_SIZE + CELL_SIZE / 2,
          scene.dragGhost.y * CELL_SIZE + CELL_SIZE / 2,
          CELL_SIZE * 0.36,
        )
        .stroke({ color: 0x7fe0a8, width: 3, alpha: 0.8 });
    }
    if (scene.cursor) {
      cursorLayer
        .rect(
          scene.cursor.x * CELL_SIZE + 2,
          scene.cursor.y * CELL_SIZE + 2,
          CELL_SIZE - 4,
          CELL_SIZE - 4,
        )
        .stroke({ color: 0xffc857, width: 3 });
    }

    applyCamera();
    renderer.render(stage);
  }

  function resize(): void {
    if (destroyed) {
      return;
    }
    pointerRoute.resetSegment();
    renderer.resize(Math.max(1, host.clientWidth), Math.max(1, host.clientHeight));
    renderer.render(stage);
  }

  const resizeObserver = new ResizeObserver(resize);
  resizeObserver.observe(host);

  function onPointerDown(event: PointerEvent): void {
    if (event.button !== 0 || panning || draggingToken) return;
    canvas.focus();
    pointerRoute.resetSegment();
    const cell = pointerToCell(event);
    const token = tokenAt(cell);
    if (token?.draggable) {
      draggingToken = { id: token.id, pointerId: event.pointerId };
      callbacks.onCellHover(token.position);
      pointerRoute.begin({ x: event.clientX, y: event.clientY }, pointerToGrid(event));
      canvas.setPointerCapture(event.pointerId);
      return;
    }
    panning = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      cameraX: camera.x,
      cameraY: camera.y,
      moved: false,
    };
    canvas.setPointerCapture(event.pointerId);
  }

  function onPointerMove(event: PointerEvent): void {
    if (draggingToken && draggingToken.pointerId === event.pointerId) {
      reportPointerMotion(event);
      return;
    }
    if (panning && panning.pointerId === event.pointerId) {
      const deltaX = event.clientX - panning.startX;
      const deltaY = event.clientY - panning.startY;
      if (Math.abs(deltaX) + Math.abs(deltaY) > 4) {
        panning.moved = true;
      }
      camera.x = panning.cameraX + deltaX;
      camera.y = panning.cameraY + deltaY;
      applyCamera();
      renderer.render(stage);
      return;
    }
    if (!draggingToken && !panning) reportPointerMotion(event);
  }

  function onPointerUp(event: PointerEvent): void {
    if (draggingToken && draggingToken.pointerId === event.pointerId) {
      const token = draggingToken;
      reportPointerMotion(event);
      draggingToken = null;
      pointerRoute.resetSegment();
      const cell = pointerToCell(event);
      if (cell) {
        callbacks.onTokenDrop(token.id, cell);
      } else {
        callbacks.onCancel();
      }
      return;
    }
    if (panning && panning.pointerId === event.pointerId) {
      const wasClick = !panning.moved;
      panning = null;
      pointerRoute.resetSegment();
      if (wasClick) {
        const cell = pointerToCell(event);
        if (cell) {
          callbacks.onCellClick(cell);
        }
      }
    }
  }

  function onPointerCancel(event: PointerEvent): void {
    pointerRoute.resetSegment();
    if (draggingToken?.pointerId === event.pointerId) {
      draggingToken = null;
      callbacks.onCancel();
    }
    if (panning?.pointerId === event.pointerId) panning = null;
  }

  function onPointerLeave(): void {
    pointerRoute.resetSegment();
  }

  function onWheel(event: WheelEvent): void {
    event.preventDefault();
    const factor = event.deltaY < 0 ? 1.15 : 1 / 1.15;
    zoomAt(factor, event.clientX, event.clientY);
  }

  function zoomAt(factor: number, clientX: number, clientY: number): void {
    pointerRoute.resetSegment();
    const next = Math.min(MAX_SCALE, Math.max(MIN_SCALE, scale * factor));
    if (next === scale) {
      return;
    }
    const rect = canvas.getBoundingClientRect();
    const anchorX = clientX - rect.left;
    const anchorY = clientY - rect.top;
    camera.x = anchorX - ((anchorX - camera.x) / scale) * next;
    camera.y = anchorY - ((anchorY - camera.y) / scale) * next;
    scale = next;
    applyCamera();
    renderer.render(stage);
  }

  function onKeyDown(event: KeyboardEvent): void {
    if (!scene.map || event.ctrlKey || event.altKey || event.metaKey) return;
    const delta = keyboardStep(event.key, event.code);
    if (delta) {
      pointerRoute.resetSegment();
      callbacks.onKeyboardStep(delta);
      event.preventDefault();
      return;
    }
    switch (event.key) {
      case "Enter":
      case " ":
        pointerRoute.resetSegment();
        callbacks.onKeyboardSelect();
        event.preventDefault();
        break;
      case "Escape":
        pointerRoute.resetSegment();
        callbacks.onCancel();
        event.preventDefault();
        break;
      case "+":
        zoomAt(1.2, canvas.clientWidth / 2, canvas.clientHeight / 2);
        event.preventDefault();
        break;
      case "-":
        zoomAt(1 / 1.2, canvas.clientWidth / 2, canvas.clientHeight / 2);
        event.preventDefault();
        break;
    }
  }

  function onContextLost(event: Event): void {
    event.preventDefault();
  }

  canvas.addEventListener("pointerdown", onPointerDown);
  canvas.addEventListener("pointermove", onPointerMove);
  canvas.addEventListener("pointerup", onPointerUp);
  canvas.addEventListener("pointercancel", onPointerCancel);
  canvas.addEventListener("lostpointercapture", onPointerCancel);
  canvas.addEventListener("pointerleave", onPointerLeave);
  canvas.addEventListener("wheel", onWheel, { passive: false });
  canvas.addEventListener("keydown", onKeyDown);
  canvas.addEventListener("webglcontextlost", onContextLost);

  redraw();

  return {
    setScene(nextScene: MapScene): void {
      if (scene.movementActive !== nextScene.movementActive || scene.map !== nextScene.map) {
        pointerRoute.resetSegment();
      }
      scene = nextScene;
      if (!destroyed) {
        redraw();
      }
    },
    setLabel(nextLabel: string): void {
      canvas.setAttribute("aria-label", nextLabel);
    },
    zoomBy(factor: number): void {
      zoomAt(factor, canvas.clientWidth / 2, canvas.clientHeight / 2);
    },
    resetCamera(): void {
      pointerRoute.resetSegment();
      scale = 1;
      camera.x = 24;
      camera.y = 24;
      applyCamera();
      renderer.render(stage);
    },
    focus(): void {
      canvas.focus();
    },
    destroy(): void {
      if (destroyed) {
        return;
      }
      destroyed = true;
      resizeObserver.disconnect();
      canvas.removeEventListener("pointerdown", onPointerDown);
      canvas.removeEventListener("pointermove", onPointerMove);
      canvas.removeEventListener("pointerup", onPointerUp);
      canvas.removeEventListener("pointercancel", onPointerCancel);
      canvas.removeEventListener("lostpointercapture", onPointerCancel);
      canvas.removeEventListener("pointerleave", onPointerLeave);
      canvas.removeEventListener("wheel", onWheel);
      canvas.removeEventListener("keydown", onKeyDown);
      canvas.removeEventListener("webglcontextlost", onContextLost);
      tokenLayer.removeChildren().forEach((child) => child.destroy());
      renderer.destroy({ removeView: true });
    },
  };
}
