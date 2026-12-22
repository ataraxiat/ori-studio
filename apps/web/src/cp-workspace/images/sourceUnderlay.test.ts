import { describe, expect, it, vi } from 'vitest';
import type { CanvasAnnotation } from '../annotations/annotation';
import {
  commitAnnotationEdit,
  createSourceUnderlay,
  SOURCE_UNDERLAY_OPACITY,
  type AnnotationEditStore,
} from './sourceUnderlay';

const placement = {
  src: 'data:image/jpeg;base64,AAAA',
  naturalWidth: 640,
  naturalHeight: 480,
  center: { x: 10, y: 20 },
  width: 300,
  height: 225,
};

function fakeStore(): AnnotationEditStore & { calls: string[] } {
  const calls: string[] = [];
  return {
    calls,
    addAnnotation: (a) => calls.push(`add ${a.id}`),
    removeAnnotation: (id) => calls.push(`remove ${id}`),
    recordAnnotationHistory: (_previous, label) => calls.push(`record ${label}`),
  };
}

describe('source underlay', () => {
  it('is a locked half-opaque image below everything already on the canvas', () => {
    const image = createSourceUnderlay({ ...placement, bottomZ: -3 });
    expect(image).toMatchObject({
      kind: 'image',
      locked: true,
      hidden: false,
      opacity: SOURCE_UNDERLAY_OPACITY,
      z: -4,
      rotation: 0,
      center: { x: 10, y: 20 },
    });
  });

  it('records one history entry after the edit it made, with the layer from before', () => {
    const store = fakeStore();
    const previous: CanvasAnnotation[] = [];
    const image = createSourceUnderlay({ ...placement, bottomZ: 0 });
    expect(commitAnnotationEdit(store, previous, { remove: ['old'], add: [image] }, 'Import')).toBe(
      true
    );
    expect(store.calls).toEqual(['remove old', `add ${image.id}`, 'record Import']);
  });

  it('records nothing when nothing changed', () => {
    const store = fakeStore();
    const record = vi.spyOn(store, 'recordAnnotationHistory');
    expect(commitAnnotationEdit(store, [], {}, 'Import')).toBe(false);
    expect(record).not.toHaveBeenCalled();
  });
});
