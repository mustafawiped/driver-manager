import { useId, type ReactNode } from "react";

export function Section({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <section className="section" aria-labelledby={id}>
      <h2 id={id} className="section-title">
        {title}
      </h2>
      {children}
    </section>
  );
}

interface SubsectionProps {
  title: string;
  /** Shown after the title in a lighter weight, e.g. the number of items. */
  count?: number;
  children: ReactNode;
}

export function Subsection({ title, count, children }: SubsectionProps) {
  const id = useId();
  return (
    <section className="subsection" aria-labelledby={id}>
      <h3 id={id} className="subsection-title">
        {title}
        {count === undefined ? null : <span className="subsection-count num"> ({count})</span>}
      </h3>
      {children}
    </section>
  );
}
