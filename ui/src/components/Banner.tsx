import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

/** A calm, full-width note under the header for facts about the whole PC. */
export function Banner({ icon: Icon, children }: { icon: LucideIcon; children: ReactNode }) {
  return (
    <div className="banner" role="note">
      <Icon size={16} />
      <p>{children}</p>
    </div>
  );
}
