import { useEffect, useRef, type RefObject } from "react";
import {
  createCombatMap,
  type CombatMapCallbacks,
  type CombatMapController,
  type MapScene,
} from "../renderer/combatMap";

type CombatMapViewProps = {
  label: string;
  scene: MapScene;
  callbacks: CombatMapCallbacks;
  controllerRef: RefObject<CombatMapController | null>;
  onFailure: () => void;
};

/** Mounts the Pixi renderer once and forwards scene updates to it. */
export function CombatMapView({
  label,
  scene,
  callbacks,
  controllerRef,
  onFailure,
}: CombatMapViewProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  const sceneRef = useRef(scene);
  sceneRef.current = scene;
  const latest = useRef({ label, callbacks, onFailure });
  latest.current = { label, callbacks, onFailure };

  useEffect(() => {
    const host = hostRef.current;
    if (!host) {
      return;
    }
    let cancelled = false;
    void createCombatMap(host, latest.current.label, {
      onCellClick: (cell) => latest.current.callbacks.onCellClick(cell),
      onCellHover: (cell) => latest.current.callbacks.onCellHover(cell),
      onKeyboardStep: (delta) => latest.current.callbacks.onKeyboardStep(delta),
      onKeyboardSelect: () => latest.current.callbacks.onKeyboardSelect(),
      onTokenDrop: (tokenId, cell) =>
        latest.current.callbacks.onTokenDrop(tokenId, cell),
      onCancel: () => latest.current.callbacks.onCancel(),
    })
      .then((controller) => {
        if (cancelled) {
          controller.destroy();
          return;
        }
        controllerRef.current = controller;
        controller.setScene(sceneRef.current);
      })
      .catch(() => {
        if (!cancelled) {
          latest.current.onFailure();
        }
      });

    return () => {
      cancelled = true;
      controllerRef.current?.destroy();
      controllerRef.current = null;
    };
  }, [controllerRef]);

  useEffect(() => {
    controllerRef.current?.setScene(scene);
  }, [controllerRef, scene]);

  useEffect(() => {
    controllerRef.current?.setLabel(label);
  }, [controllerRef, label]);

  return <div className="map-host" ref={hostRef} />;
}
