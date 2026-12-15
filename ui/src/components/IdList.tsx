import { Check } from "lucide-react";
import { tr } from "../i18n";
import { CopyButton } from "./CopyButton";
import { MachineText } from "./MachineText";
import { Subsection } from "./Section";

interface IdListProps {
  title: string;
  /** Noun for copy buttons: "donanım kimliği". */
  noun: string;
  ids: readonly string[];
  /** `driver.matchingDeviceId`; compared without case. */
  matched: string | null;
}

/** One selectable mono line per ID, with a copy button and the matched ID marked. */
export function IdList({ title, noun, ids, matched }: IdListProps) {
  const match = matched?.toLowerCase() ?? null;
  return (
    <Subsection title={title} count={ids.length}>
      {ids.length === 0 ? (
        <p className="empty-note">{tr.devices.idsNone}</p>
      ) : (
        <ul className="idlist">
          {ids.map((id, i) => (
            <li key={`${i}:${id}`}>
              <span className="idlist-value mono">
                <MachineText text={id} />
              </span>
              {match !== null && id.toLowerCase() === match ? (
                <span className="tag">
                  <Check size={14} />
                  {tr.devices.idMatched}
                </span>
              ) : null}
              <CopyButton value={id} label={`${noun} ${i + 1}`} />
            </li>
          ))}
        </ul>
      )}
    </Subsection>
  );
}
