import { useEffect, useState } from "react";

/** Where a language is turned into text. */
export type Place = "on_device" | "online";

/**
 * The place shown on a language page. Choosing the other place only shows what
 * it needs at first. The language moves there once it can work, so it never
 * stops while a key or a download is still missing.
 *
 * `ready` tells whether the language may move to each place now.
 */
export const usePlace = (
  current: Place | null,
  ready: Record<Place, boolean>,
  moveTo: (place: Place) => Promise<unknown>,
) => {
  const [viewed, setViewed] = useState<Place | null>(null);
  const waiting = viewed !== null && viewed !== current;
  const target = waiting && ready[viewed] ? viewed : null;

  useEffect(() => {
    // Forget the choice afterwards. If it was kept, a later change from the
    // menu bar would be undone here, which could send audio online.
    if (target) void moveTo(target).finally(() => setViewed(null));
  }, [target]);

  return {
    place: viewed ?? current,
    /** The place on screen is not the one in use yet. */
    waiting,
    choose: (place: Place) => setViewed(place === current ? null : place),
  };
};
