import React from "react";
import KothaMark from "./KothaMark";

/** The mark and the name, for the onboarding pages. */
const KothaWordmark: React.FC = () => (
  <div className="flex items-center gap-3">
    <KothaMark size={48} className="text-mark" />
    {/* eslint-disable-next-line i18next/no-literal-string */}
    <span className="text-[34px] font-bold leading-10">Kotha</span>
  </div>
);

export default KothaWordmark;
