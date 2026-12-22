// @vitest-environment jsdom
import { describe, expect, it, vi } from 'vitest';
import {
  CP_DETECT_OPEN_EVENT,
  isCpDetectCanvasImageDetail,
  isCpDetectImageFileDetail,
  openCpDetectWithImageFile,
} from './cpDetectEntry';

const file = {
  bytes: new Uint8Array([1, 2, 3]),
  name: 'page-1.png',
  path: null,
  mimeType: 'image/png',
};

describe('handing Detect an image', () => {
  it('opens the dialog with the file, as the event the dialog listens for', () => {
    const heard = vi.fn<(event: Event) => void>();
    window.addEventListener(CP_DETECT_OPEN_EVENT, heard);
    try {
      openCpDetectWithImageFile(file);
      const detail = (heard.mock.calls[0][0] as CustomEvent<unknown>).detail;
      expect(isCpDetectImageFileDetail(detail)).toBe(true);
      expect(isCpDetectCanvasImageDetail(detail)).toBe(false);
      expect(detail).toMatchObject({ source: 'import-dialog', file });
    } finally {
      window.removeEventListener(CP_DETECT_OPEN_EVENT, heard);
    }
  });

  it('refuses a detail that is not a file', () => {
    expect(isCpDetectImageFileDetail(null)).toBe(false);
    expect(isCpDetectImageFileDetail({ source: 'import-dialog' })).toBe(false);
    expect(isCpDetectImageFileDetail({ source: 'import-dialog', file: { bytes: [1] } })).toBe(
      false
    );
    expect(isCpDetectImageFileDetail({ source: 'canvas-suggestion', file })).toBe(false);
  });
});
