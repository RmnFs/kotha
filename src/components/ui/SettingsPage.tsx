import React from "react";
import { TriangleAlert } from "lucide-react";

export interface PageStatus {
  text: string;
  /** A problem also gets a warning sign. Waiting is neither good nor bad. */
  state: "ready" | "waiting" | "problem";
}

interface SettingsPageProps {
  title: string;
  /** Shown beside the title, for pages about something that can be ready. */
  status?: PageStatus;
  children: React.ReactNode;
}

export const SettingsPage: React.FC<SettingsPageProps> = ({
  title,
  status,
  children,
}) => (
  <div className="mx-auto flex w-full max-w-3xl flex-col gap-6">
    <div className="flex flex-wrap items-center justify-between gap-x-5">
      <h1 className="text-[27px] font-bold leading-8 tracking-[-0.01em]">
        {title}
      </h1>
      {status && (
        <p
          role="status"
          className={`flex items-center gap-1.5 text-sm font-semibold ${status.state === "ready" ? "text-logo-primary" : ""}`}
        >
          {status.state === "problem" && (
            <TriangleAlert
              aria-hidden="true"
              className="h-[18px] w-[18px] shrink-0"
            />
          )}
          {status.text}
        </p>
      )}
    </div>
    {children}
  </div>
);
