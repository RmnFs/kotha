import React from "react";

interface KothaMarkProps {
  size?: number;
  /** On the dark green sidebar, use the brighter red in both themes. */
  onDark?: boolean;
  className?: string;
}

/**
 * The ক letterform whose bowl is a speaker, with a red sound wave. Drawn in the
 * text color, so it works on any background; the wave is always red. The same
 * shapes are in `public/brand/` and the app icons.
 */
const KothaMark: React.FC<KothaMarkProps> = ({
  size = 32,
  onDark = false,
  className = "",
}) => (
  <svg
    viewBox="17 17 66 66"
    width={size}
    height={size}
    fill="none"
    strokeWidth={9}
    strokeLinecap="round"
    strokeLinejoin="round"
    aria-hidden="true"
    className={`shrink-0 ${className}`}
  >
    <path
      d="M50 45C63 36 78 43 76.5 57C75.8 62 73 65 69 67"
      stroke={onDark ? "var(--dark-color-listening)" : "var(--color-listening)"}
    />
    <path d="M23 27H77" stroke="currentColor" />
    <path d="M50 27V76" stroke="currentColor" />
    <path d="M50 40L26 57L50 76Z" stroke="currentColor" fill="currentColor" />
  </svg>
);

export default KothaMark;
