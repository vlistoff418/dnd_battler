import { Container, Graphics, WebGLRenderer } from "pixi.js";
import "pixi.js/unsafe-eval";

const GRID_COLUMNS = 100;
const GRID_ROWS = 100;
const TOKEN_COUNT = 100;
const CELL_SIZE = 12;
const MAP_WIDTH = GRID_COLUMNS * CELL_SIZE;
const MAP_HEIGHT = GRID_ROWS * CELL_SIZE;
const MIN_SCALE = 0.2;
const MAX_SCALE = 4;

let nextMountId = 1;

export type SpikeMapDiagnostics = {
  mountId: number;
  backend: "WebGL";
  contextVersion: 1 | 2;
  contextLost: boolean;
  version: string | null;
  vendor: string | null;
  renderer: string | null;
  vendorSource: "unmasked" | "standard" | "unavailable";
  rendererSource: "unmasked" | "standard" | "unavailable";
  maxTextureSize: number | null;
  unavailableFields: string[];
  devicePixelRatio: number;
  windowDevicePixelRatio: number;
  windowWidth: number;
  windowHeight: number;
  viewportWidth: number;
  viewportHeight: number;
  canvasPixelWidth: number;
  canvasPixelHeight: number;
  gridColumns: number;
  gridRows: number;
  tokenCount: number;
  cameraScale: number;
  cameraX: number;
  cameraY: number;
};

export type SpikeMapController = {
  zoomBy: (factor: number) => void;
  resetCamera: () => void;
  setLabel: (label: string) => void;
  focus: () => void;
  getDiagnostics: () => SpikeMapDiagnostics;
  destroy: () => void;
};

type SpikeMapOptions = {
  label: string;
  onDiagnostics: (diagnostics: SpikeMapDiagnostics) => void;
  onFailure: (code: "WEBGL_CONTEXT_LOST") => void;
};

export async function createSpikeMap(
  host: HTMLElement,
  options: SpikeMapOptions,
): Promise<SpikeMapController> {
  const mountId = nextMountId++;
  const renderer = new WebGLRenderer();
  let initialized = false;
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
    initialized = true;
  } catch {
    throw new Error("WEBGL_INITIALIZATION_FAILED");
  }

  const canvas = renderer.canvas;
  const gl = renderer.gl;
  if (!canvas || !gl || renderer.context.webGLVersion < 1) {
    renderer.destroy({ removeView: true });
    throw new Error("WEBGL_INITIALIZATION_FAILED");
  }

  const stage = new Container();
  const world = new Container();
  const grid = new Graphics();
  const tokens = new Graphics();
  const border = new Graphics();
  stage.addChild(world);
  world.addChild(grid, tokens, border);

  for (let column = 0; column <= GRID_COLUMNS; column += 1) {
    const x = column * CELL_SIZE;
    grid.moveTo(x, 0).lineTo(x, MAP_HEIGHT);
  }
  for (let row = 0; row <= GRID_ROWS; row += 1) {
    const y = row * CELL_SIZE;
    grid.moveTo(0, y).lineTo(MAP_WIDTH, y);
  }
  grid.stroke({ color: 0x34465a, width: 1, alpha: 0.72 });

  for (let index = 0; index < TOKEN_COUNT; index += 1) {
    const column = (index * 37) % GRID_COLUMNS;
    const row = (index * 61) % GRID_ROWS;
    const x = column * CELL_SIZE + CELL_SIZE / 2;
    const y = row * CELL_SIZE + CELL_SIZE / 2;
    tokens.circle(x, y, CELL_SIZE * 0.34).fill(index % 2 === 0 ? 0x55c2ff : 0xffc857);
  }
  border.rect(0, 0, MAP_WIDTH, MAP_HEIGHT).stroke({ color: 0x9ab5cb, width: 2 });

  canvas.tabIndex = 0;
  canvas.setAttribute("role", "img");
  canvas.setAttribute("aria-label", options.label);
  canvas.className = "spike-map-canvas";
  host.appendChild(canvas);

  let destroyed = false;
  let activePointer: number | null = null;
  let lastPointerX = 0;
  let lastPointerY = 0;
  let scale = 1;

  const emitDiagnostics = (): void => {
    if (!destroyed) {
      options.onDiagnostics(readDiagnostics());
    }
  };

  const render = (): void => {
    if (!destroyed && !gl.isContextLost()) {
      renderer.render(stage);
    }
  };

  const panBy = (deltaX: number, deltaY: number, emit = true): void => {
    world.position.x += deltaX;
    world.position.y += deltaY;
    render();
    if (emit) {
      emitDiagnostics();
    }
  };

  const zoomAt = (factor: number, screenX: number, screenY: number): void => {
    const nextScale = Math.min(MAX_SCALE, Math.max(MIN_SCALE, scale * factor));
    const worldX = (screenX - world.position.x) / scale;
    const worldY = (screenY - world.position.y) / scale;
    scale = nextScale;
    world.scale.set(scale);
    world.position.set(screenX - worldX * scale, screenY - worldY * scale);
    render();
    emitDiagnostics();
  };

  const resetCamera = (): void => {
    const viewportWidth = Math.max(1, host.clientWidth);
    const viewportHeight = Math.max(1, host.clientHeight);
    scale = Math.min(MAX_SCALE, Math.max(MIN_SCALE, Math.min(
      viewportWidth / MAP_WIDTH,
      viewportHeight / MAP_HEIGHT,
    ) * 0.9));
    world.scale.set(scale);
    world.position.set(
      (viewportWidth - MAP_WIDTH * scale) / 2,
      (viewportHeight - MAP_HEIGHT * scale) / 2,
    );
    render();
    emitDiagnostics();
  };

  const resize = (): void => {
    if (destroyed) {
      return;
    }
    const width = Math.max(1, host.clientWidth);
    const height = Math.max(1, host.clientHeight);
    renderer.resize(width, height, window.devicePixelRatio || 1);
    render();
    emitDiagnostics();
  };

  const pointFromEvent = (event: PointerEvent | WheelEvent): { x: number; y: number } => {
    const bounds = canvas.getBoundingClientRect();
    return { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
  };

  const onPointerDown = (event: PointerEvent): void => {
    if (event.button !== 0 || activePointer !== null) {
      return;
    }
    activePointer = event.pointerId;
    lastPointerX = event.clientX;
    lastPointerY = event.clientY;
    canvas.setPointerCapture(event.pointerId);
    canvas.focus();
  };

  const onPointerMove = (event: PointerEvent): void => {
    if (event.pointerId !== activePointer) {
      return;
    }
    const deltaX = event.clientX - lastPointerX;
    const deltaY = event.clientY - lastPointerY;
    lastPointerX = event.clientX;
    lastPointerY = event.clientY;
    panBy(deltaX, deltaY, false);
  };

  const endPointer = (event: PointerEvent): void => {
    if (event.pointerId !== activePointer) {
      return;
    }
    activePointer = null;
    if (canvas.hasPointerCapture(event.pointerId)) {
      canvas.releasePointerCapture(event.pointerId);
    }
    emitDiagnostics();
  };

  const cancelPointer = (): void => {
    if (activePointer !== null && canvas.hasPointerCapture(activePointer)) {
      canvas.releasePointerCapture(activePointer);
    }
    activePointer = null;
  };

  const onWheel = (event: WheelEvent): void => {
    event.preventDefault();
    const point = pointFromEvent(event);
    zoomAt(Math.exp(-event.deltaY * 0.001), point.x, point.y);
  };

  const onKeyDown = (event: KeyboardEvent): void => {
    const panStep = 40;
    const actions: Record<string, () => void> = {
      ArrowLeft: () => panBy(panStep, 0),
      ArrowRight: () => panBy(-panStep, 0),
      ArrowUp: () => panBy(0, panStep),
      ArrowDown: () => panBy(0, -panStep),
      "+": () => zoomAt(1.2, host.clientWidth / 2, host.clientHeight / 2),
      "=": () => zoomAt(1.2, host.clientWidth / 2, host.clientHeight / 2),
      "-": () => zoomAt(1 / 1.2, host.clientWidth / 2, host.clientHeight / 2),
      _: () => zoomAt(1 / 1.2, host.clientWidth / 2, host.clientHeight / 2),
      "0": resetCamera,
    };
    const action = actions[event.key];
    if (action) {
      event.preventDefault();
      action();
    }
  };

  const onContextLost = (event: Event): void => {
    event.preventDefault();
    options.onFailure("WEBGL_CONTEXT_LOST");
    emitDiagnostics();
  };

  const readDiagnostics = (): SpikeMapDiagnostics => {
    const debugInfo = gl.getExtension("WEBGL_debug_renderer_info");
    const version = stringParameter(gl, gl.VERSION);
    const standardVendor = stringParameter(gl, gl.VENDOR);
    const standardRenderer = stringParameter(gl, gl.RENDERER);
    const unmaskedVendor = debugInfo
      ? stringParameter(gl, debugInfo.UNMASKED_VENDOR_WEBGL)
      : null;
    const unmaskedRenderer = debugInfo
      ? stringParameter(gl, debugInfo.UNMASKED_RENDERER_WEBGL)
      : null;
    const maxTextureSizeValue: unknown = gl.getParameter(gl.MAX_TEXTURE_SIZE);
    const maxTextureSize = typeof maxTextureSizeValue === "number" ? maxTextureSizeValue : null;
    const unavailableFields: string[] = [];
    if (!version) unavailableFields.push("version");
    if (!standardVendor && !unmaskedVendor) unavailableFields.push("vendor");
    if (!standardRenderer && !unmaskedRenderer) unavailableFields.push("renderer");
    if (!unmaskedVendor) unavailableFields.push("unmaskedVendor");
    if (!unmaskedRenderer) unavailableFields.push("unmaskedRenderer");
    if (maxTextureSize === null) unavailableFields.push("maxTextureSize");

    return {
      mountId,
      backend: "WebGL",
      contextVersion: renderer.context.webGLVersion,
      contextLost: gl.isContextLost(),
      version,
      vendor: unmaskedVendor ?? standardVendor,
      renderer: unmaskedRenderer ?? standardRenderer,
      vendorSource: unmaskedVendor ? "unmasked" : standardVendor ? "standard" : "unavailable",
      rendererSource: unmaskedRenderer
        ? "unmasked"
        : standardRenderer
          ? "standard"
          : "unavailable",
      maxTextureSize,
      unavailableFields,
      devicePixelRatio: renderer.resolution,
      windowDevicePixelRatio: window.devicePixelRatio || 1,
      windowWidth: window.innerWidth,
      windowHeight: window.innerHeight,
      viewportWidth: host.clientWidth,
      viewportHeight: host.clientHeight,
      canvasPixelWidth: canvas.width,
      canvasPixelHeight: canvas.height,
      gridColumns: GRID_COLUMNS,
      gridRows: GRID_ROWS,
      tokenCount: TOKEN_COUNT,
      cameraScale: scale,
      cameraX: world.position.x,
      cameraY: world.position.y,
    };
  };

  const resizeObserver = new ResizeObserver(resize);
  resizeObserver.observe(host);
  window.addEventListener("resize", resize);
  window.addEventListener("blur", cancelPointer);
  canvas.addEventListener("pointerdown", onPointerDown);
  canvas.addEventListener("pointermove", onPointerMove);
  canvas.addEventListener("pointerup", endPointer);
  canvas.addEventListener("pointercancel", endPointer);
  canvas.addEventListener("lostpointercapture", cancelPointer);
  canvas.addEventListener("wheel", onWheel, { passive: false });
  canvas.addEventListener("keydown", onKeyDown);
  canvas.addEventListener("webglcontextlost", onContextLost);

  resetCamera();
  resize();

  return {
    zoomBy(factor) {
      if (!destroyed) {
        zoomAt(factor, host.clientWidth / 2, host.clientHeight / 2);
      }
    },
    resetCamera,
    setLabel(label) {
      if (!destroyed) {
        canvas.setAttribute("aria-label", label);
      }
    },
    focus() {
      if (!destroyed) {
        canvas.focus();
      }
    },
    getDiagnostics: readDiagnostics,
    destroy() {
      if (destroyed) {
        return;
      }
      destroyed = true;
      resizeObserver.disconnect();
      window.removeEventListener("resize", resize);
      window.removeEventListener("blur", cancelPointer);
      canvas.removeEventListener("pointerdown", onPointerDown);
      canvas.removeEventListener("pointermove", onPointerMove);
      canvas.removeEventListener("pointerup", endPointer);
      canvas.removeEventListener("pointercancel", endPointer);
      canvas.removeEventListener("lostpointercapture", cancelPointer);
      canvas.removeEventListener("wheel", onWheel);
      canvas.removeEventListener("keydown", onKeyDown);
      canvas.removeEventListener("webglcontextlost", onContextLost);
      stage.destroy({ children: true, context: true });
      if (initialized) {
        renderer.destroy({ removeView: true });
      }
      canvas.remove();
    },
  };
}

function stringParameter(gl: WebGL2RenderingContext, parameter: number): string | null {
  const value: unknown = gl.getParameter(parameter);
  return typeof value === "string" && value.length > 0 ? value : null;
}
