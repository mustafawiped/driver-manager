import { useEffect, useRef, useState } from "react";
import type { CandidateId } from "../bindings/CandidateId";
import type { DeviceId } from "../bindings/DeviceId";
import type { DriverCandidate } from "../bindings/DriverCandidate";
import { api } from "./api";

/** Detail reads at a time: enough to fill the list at once, without a burst of forty. */
const PARALLEL = 4;

/** `null`: the backend does not have it. Not in the map: still being read. */
export type Candidates = ReadonlyMap<CandidateId, DriverCandidate | null>;

export interface WantedCandidate {
  device: DeviceId;
  candidate: CandidateId;
}

/**
 * The candidates a list shows. A `DeviceView` carries only its best candidate's ID; version,
 * date and source are in the device's detail, which this reads once per candidate. A new
 * `epoch` (another scan, the end of a search) reads them again and shows the old ones until
 * the answers arrive.
 */
export function useCandidates(wanted: readonly WantedCandidate[], epoch: string): Candidates {
  const [known, setKnown] = useState<Candidates>(() => new Map());
  const asked = useRef({ epoch, ids: new Set<CandidateId>() });

  useEffect(() => {
    if (asked.current.epoch !== epoch) asked.current = { epoch, ids: new Set() };
    const { ids } = asked.current;
    const queue = wanted.filter((w) => !ids.has(w.candidate));
    for (const w of queue) ids.add(w.candidate);
    const work = async () => {
      for (let next = queue.shift(); next !== undefined; next = queue.shift()) {
        const { device, candidate } = next;
        const found = await api.getDeviceDetail(device).then(
          (detail) => detail.candidates.find((c) => c.id === candidate) ?? null,
          () => null,
        );
        // An answer from before the epoch changed is out of date.
        if (asked.current.ids === ids) setKnown((prev) => new Map(prev).set(candidate, found));
      }
    };
    for (let i = Math.min(PARALLEL, queue.length); i > 0; i--) void work();
  }, [wanted, epoch]);

  return known;
}
