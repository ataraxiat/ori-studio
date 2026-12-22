import { describe, expect, it } from 'vitest';
import { chooseRoute, MIN_USABLE_LINES } from './route';
import { kabutoReference, page, stroke } from './testSupport';

const lines = (count: number) =>
  Array.from({ length: count }, (_, i) => stroke([20, 20 + i * 20], [300, 40 + i * 20]));

describe('chooseRoute', () => {
  it('reads a page with enough lines as vector', () => {
    expect(chooseRoute(page(lines(MIN_USABLE_LINES)))).toEqual({
      route: 'vector',
      reason: 'enough-lines',
      usableLines: MIN_USABLE_LINES,
    });
  });

  it('sends a page with too few lines to the raster route, and says whether an image is the reason', () => {
    const few = page(lines(MIN_USABLE_LINES - 1));
    expect(chooseRoute(few)).toMatchObject({
      route: 'raster',
      reason: 'too-few-lines',
      usableLines: MIN_USABLE_LINES - 1,
    });
    expect(chooseRoute({ ...few, images: 1 })).toMatchObject({
      route: 'raster',
      reason: 'image-only',
    });
    expect(chooseRoute({ ...page([]), images: 3 })).toMatchObject({
      route: 'raster',
      reason: 'image-only',
      usableLines: 0,
    });
  });

  it('keeps a page with many lines and a logo on the vector route', () => {
    expect(chooseRoute({ ...page(lines(40)), images: 2 }).route).toBe('vector');
  });

  it('does not count specks or what lies outside the box', () => {
    const strokes = [...lines(MIN_USABLE_LINES - 1), stroke([100, 100], [100.5, 100])];
    expect(chooseRoute(page(strokes)).route).toBe('raster');
    const box: [[number, number], [number, number], [number, number], [number, number]] = [
      [0, 0],
      [320, 0],
      [320, 320],
      [0, 320],
    ];
    expect(
      chooseRoute(page([...lines(MIN_USABLE_LINES), stroke([400, 400], [450, 450])]), box)
        .usableLines
    ).toBe(MIN_USABLE_LINES);
  });

  it('lets a crease pattern through at the smallest size worth sequencing', () => {
    const waterbomb = [
      [
        [0, 0],
        [1, 0],
      ],
      [
        [1, 0],
        [1, 1],
      ],
      [
        [1, 1],
        [0, 1],
      ],
      [
        [0, 1],
        [0, 0],
      ],
      [
        [0, 0],
        [1, 1],
      ],
      [
        [1, 0],
        [0, 1],
      ],
      [
        [0.5, 0],
        [0.5, 1],
      ],
      [
        [0, 0.5],
        [1, 0.5],
      ],
    ].map(([a, b]) =>
      stroke([a[0] * 200 + 50, a[1] * 200 + 50], [b[0] * 200 + 50, b[1] * 200 + 50])
    );
    expect(chooseRoute(page(waterbomb)).route).toBe('vector');
    expect(
      chooseRoute(
        page(
          kabutoReference().map((s) =>
            stroke([s.a[0] * 300, s.a[1] * 300], [s.b[0] * 300, s.b[1] * 300])
          )
        )
      ).route
    ).toBe('vector');
  });
});
