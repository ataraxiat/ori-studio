import { boxMargin, pageCorners, strokeLength, strokesInBox, type Corners } from './geometry';
import type { VectorPage } from './vectorTypes';

/**
 * Fewest usable lines a box needs for the vector route.
 *
 * The smallest crease patterns worth sequencing, a preliminary or a waterbomb
 * base, have 8 lines (4 edges, 2 diagonals, 2 midlines), so 8 lets them
 * through. On the fixtures the gap is wide: every page with a crease pattern has
 * 36 usable lines, and the pages that have to take the raster route have at most
 * 6 (a page of notes with two rules and a box) or 4 (a scan with a frame). A page of
 * 5 to 7 lines is a judgement call, and it goes to the raster route, where the owner
 * is already looking at a picture, rather than importing a few stray lines. The
 * owner can switch the route, so this is a first guess.
 */
export const MIN_USABLE_LINES = 8;

/** A line shorter than this share of the page diagonal is a speck, not a crease. */
const MIN_LINE = 0.004;

export type RouteReason = 'enough-lines' | 'too-few-lines' | 'image-only';

export interface RouteChoice {
  route: 'vector' | 'raster';
  reason: RouteReason;
  /** The usable straight lines the box holds. */
  usableLines: number;
}

/**
 * Which way to read a page (spec 7.1): its own lines when the box holds enough
 * of them, otherwise render it and detect from the picture. The owner can
 * switch, so this only has to be a good first guess.
 */
export function chooseRoute(page: VectorPage, box: Corners = pageCorners(page)): RouteChoice {
  const diag = Math.hypot(page.width, page.height);
  const usableLines = strokesInBox(page, box, boxMargin(page)).filter(
    (s) => strokeLength(s) >= MIN_LINE * diag
  ).length;
  if (usableLines >= MIN_USABLE_LINES)
    return { route: 'vector', reason: 'enough-lines', usableLines };
  return { route: 'raster', reason: page.images > 0 ? 'image-only' : 'too-few-lines', usableLines };
}
