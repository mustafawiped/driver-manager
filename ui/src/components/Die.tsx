import { useEffect, useMemo, useRef, useSyncExternalStore } from "react";
import type { DeviceId } from "../bindings/DeviceId";
import type { DeviceView } from "../bindings/DeviceView";
import { tr } from "../i18n";
import { displayName, groupDevices } from "../lib/devices";
import { DIE_HEIGHT, DIE_WIDTH, layoutDie } from "../lib/die";
import { getDieHover, setDieHover, subscribeDieHover } from "../lib/dieHover";
import { STATUS_META } from "../lib/status";
import { DieRenderer } from "./dieRenderer";

interface DieProps {
  /** The devices the list shows. */
  devices: readonly DeviceView[];
  /** The device to close in on; `null` shows the whole die. */
  focus: DeviceId | null;
  /** How far a search or a job got, 0 to 1; 1 when none runs. */
  progress: number;
  onSelect(id: DeviceId): void;
}

/** A press that travels further than this turns the die instead of opening a block. */
const DRAG_FROM = 5;

/**
 * The PC as a die on its wafer, seen at an angle: a live map of the devices beside the work.
 * The list is the accessible way to the same devices, so the die is one labelled image to
 * assistive technology and never a tab stop. The pointer can open a block, turn the die by
 * dragging, and come closer with the wheel.
 */
export function Die({ devices, focus, progress, onSelect }: DieProps) {
  const host = useRef<HTMLDivElement>(null);
  const labels = useRef(new Map<string, HTMLSpanElement>()).current;
  const tip = useRef<HTMLDivElement>(null);
  const renderer = useRef<DieRenderer | null>(null);
  const press = useRef<{ x: number; y: number; dragged: boolean } | null>(null);
  const hovered = useSyncExternalStore(subscribeDieHover, getDieHover);
  const die = useMemo(() => layoutDie(groupDevices(devices), DIE_WIDTH, DIE_HEIGHT), [devices]);
  const latest = useRef(die);
  latest.current = die;

  useEffect(() => {
    if (host.current === null) return;
    const element = host.current;
    const made = new DieRenderer(element, (frame) => {
      element.classList.toggle("is-busy", frame.busy);
      for (const region of latest.current.regions) {
        const label = labels.get(region.key);
        if (label === undefined) continue;
        const at = frame.region(region);
        // A name that does not fit its region is left to the pointer, never cut short.
        label.style.visibility = at.width < label.offsetWidth + 6 ? "hidden" : "";
        label.style.transform = `translate(${at.x.toFixed(1)}px, ${at.y.toFixed(1)}px) translate(-50%, -50%)`;
      }
      if (tip.current !== null && frame.hovered !== null) {
        tip.current.style.transform = `translate(${frame.hovered.x.toFixed(1)}px, ${frame.hovered.y.toFixed(1)}px) translate(-50%, calc(-100% - 14px))`;
      }
    });
    renderer.current = made;
    // React's wheel listener is passive; this one keeps the page still.
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      made.zoom(e.deltaY);
    };
    element.addEventListener("wheel", wheel, { passive: false });
    return () => {
      element.removeEventListener("wheel", wheel);
      made.dispose();
      renderer.current = null;
    };
  }, [labels]);

  useEffect(() => {
    renderer.current?.show({ die, focus, progress });
  }, [die, focus, progress]);
  useEffect(() => renderer.current?.hover(hovered), [hovered]);

  const pointed = hovered === null || hovered === focus ? undefined : devices.find((v) => v.device.id === hovered);

  return (
    <div
      ref={host}
      className="stage"
      role="img"
      aria-label={tr.die.label(devices.length)}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        press.current = { x: e.clientX, y: e.clientY, dragged: false };
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={(e) => {
        const at = { x: e.clientX, y: e.clientY };
        const held = press.current;
        if (held !== null) {
          if (!held.dragged && Math.hypot(at.x - held.x, at.y - held.y) < DRAG_FROM) return;
          renderer.current?.drag(at.x - held.x, at.y - held.y);
          press.current = { ...at, dragged: true };
          setDieHover(null);
          return;
        }
        renderer.current?.point(at);
        setDieHover(renderer.current?.pick(at)?.id ?? null);
      }}
      onPointerUp={(e) => {
        const held = press.current;
        press.current = null;
        if (held === null || held.dragged) return;
        const cell = renderer.current?.pick({ x: e.clientX, y: e.clientY }) ?? null;
        if (cell !== null && cell.id !== focus) onSelect(cell.id);
      }}
      onPointerCancel={() => {
        press.current = null;
      }}
      onPointerLeave={() => {
        renderer.current?.point(null);
        setDieHover(null);
      }}
    >
      <div className="stage-labels">
        {die.regions.map((r) => (
          <span
            key={r.key}
            className="die-label"
            ref={(element) => {
              if (element === null) return;
              labels.set(r.key, element);
              return () => {
                labels.delete(r.key);
              };
            }}
          >
            {r.heading}
          </span>
        ))}
      </div>
      {pointed === undefined ? null : (
        <div ref={tip} className="die-tip">
          <span className="die-tip-name">{displayName(pointed.device)}</span>
          <span className="die-tip-facts">
            {pointed.device.driver?.version ? <span className="mono">{pointed.device.driver.version}</span> : null}
            {pointed.status === "unknown" ? null : <span>{STATUS_META[pointed.status].label}</span>}
          </span>
        </div>
      )}
    </div>
  );
}
