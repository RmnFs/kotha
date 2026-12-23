import React, { useState } from "react";
import { ChevronDown } from "lucide-react";

interface DisclosureProps {
  label: string;
  children: React.ReactNode;
}

/** A "More options" button that shows or hides the rows under it. */
export const Disclosure: React.FC<DisclosureProps> = ({ label, children }) => {
  const [open, setOpen] = useState(false);
  return (
    <section className="flex flex-col">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex min-h-9 cursor-pointer items-center gap-2.5 self-start rounded-lg bg-control px-4 py-1 text-base font-semibold transition-colors hover:bg-logo-primary/25"
      >
        {label}
        <ChevronDown
          aria-hidden="true"
          className={`h-4 w-4 transition-transform ${open ? "rotate-180" : ""}`}
        />
      </button>
      {open && <div className="flex flex-col">{children}</div>}
    </section>
  );
};
