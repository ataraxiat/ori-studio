import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { TooltipProvider } from '../ui/Tooltip';
import { CP_DETECT_OPEN_EVENT, isCpDetectImageFileDetail } from '../../lib/cpDetectEntry';
import { openImportCreasePattern } from '../../lib/importCreasePatternEntry';
import type { CleanSegment } from '../../cp-workspace/vector-import/cleanUp';
import type { ExactnessVerdict } from '../../cp-workspace/vector-import/exactness';
import type { OpenBinaryFileResult } from '../../platform/fileService';

const mocks = vi.hoisted(() => ({
  pick: vi.fn(),
  exactness: vi.fn(),
  importIntoEdit: vi.fn(async () => undefined),
  renderPagePicture: vi.fn(),
  loadGate: null as Promise<void> | null,
  loaded: [] as { close: () => Promise<void> }[],
}));

vi.mock('../../platform/fileService', async (original) => ({
  ...(await original<typeof import('../../platform/fileService')>()),
  getFileService: () => ({ openBinaryFile: mocks.pick }),
}));
vi.mock('../../cp-workspace/vector-import/exactness', () => ({
  checkExactness: mocks.exactness,
}));
vi.mock('./importIntoEdit', () => ({ importIntoEdit: mocks.importIntoEdit }));
vi.mock('../../cp-workspace/vector-import/pdfReader', async (original) => {
  const real = await original<typeof import('../../cp-workspace/vector-import/pdfReader')>();
  return {
    ...real,
    loadPdf: async (data: Uint8Array) => {
      await mocks.loadGate;
      const doc = await real.loadPdf(data);
      const close = vi.fn(doc.close);
      const watched = { ...doc, close };
      mocks.loaded.push(watched);
      return watched;
    },
  };
});
vi.mock('../../cp-workspace/vector-import/pageRender', () => ({
  renderPagePicture: mocks.renderPagePicture,
  renderUnderlay: async () => ({ src: 'data:image/jpeg;base64,AA', width: 10, height: 10 }),
  renderPdfThumbnail: async () => 'data:image/png;base64,AA',
  renderPageFile: async (
    _s: unknown,
    _p: unknown,
    name: string
  ): Promise<OpenBinaryFileResult> => ({
    bytes: new Uint8Array([9, 9]),
    name,
    path: null,
    mimeType: 'image/png',
  }),
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const fixtures = join(import.meta.dirname, '../../cp-workspace/vector-import/__fixtures__');
const fixture = (name: string, mimeType: string): OpenBinaryFileResult => ({
  bytes: new Uint8Array(readFileSync(join(fixtures, name))),
  name,
  path: null,
  mimeType,
});

let root: Root;
let host: HTMLDivElement;

const text = () => document.body.textContent ?? '';
const button = (name: string | RegExp) =>
  [...document.querySelectorAll('button')].find((b) =>
    typeof name === 'string'
      ? (b.getAttribute('aria-label') ?? b.textContent) === name
      : name.test(b.getAttribute('aria-label') ?? b.textContent ?? '')
  ) as HTMLButtonElement | undefined;
const settle = async () => {
  for (let i = 0; i < 6; i += 1) {
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 15));
    });
  }
};
const press = async (name: string | RegExp) => {
  const target = button(name);
  if (!target) throw new Error(`no button ${String(name)}`);
  await act(async () => target.click());
  await settle();
};
const checkbox = () => document.querySelector('input[type="checkbox"]') as HTMLInputElement;

/** Open the dialog and pick `file` in it. */
async function openWith(file: OpenBinaryFileResult) {
  mocks.pick.mockResolvedValueOnce(file);
  await act(async () => openImportCreasePattern());
  await press(/^Choose (another )?file…$/);
}

beforeEach(async () => {
  vi.clearAllMocks();
  mocks.exactness.mockResolvedValue({ kind: 'exact' } satisfies ExactnessVerdict);
  mocks.renderPagePicture.mockResolvedValue({
    src: 'data:image/png;base64,AA',
    width: 10,
    height: 10,
  });
  mocks.loadGate = null;
  mocks.loaded = [];
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
  );
  URL.createObjectURL = vi.fn(() => 'blob:picture');
  URL.revokeObjectURL = vi.fn();
  const { ImportCreasePatternDialog } = await import('./ImportCreasePatternDialog');
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
  await act(async () =>
    root.render(
      <TooltipProvider>
        <ImportCreasePatternDialog />
      </TooltipProvider>
    )
  );
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.unstubAllGlobals();
});

describe('Import crease pattern', () => {
  it('opens on the menu action’s event, empty, asking for a file', async () => {
    expect(document.querySelector('[role="dialog"]')).toBeNull();
    await act(async () => openImportCreasePattern());
    expect(document.querySelector('[role="dialog"]')?.getAttribute('aria-label')).toBe(
      'Import crease pattern'
    );
    expect(text()).toContain('Drop a PDF, an SVG');
    expect(button('Import')?.disabled).toBe(true);
  });

  it('reads an SVG as vectors, lists its line groups, and says why that route', async () => {
    await openWith(fixture('kabuto-styled.svg', 'image/svg+xml'));
    expect(
      document.querySelectorAll('[aria-label="Line groups"] li'),
      'three groups: border, mountain, valley'
    ).toHaveLength(3);
    expect(document.querySelector('[data-part="route-reason"]')?.textContent).toMatch(
      /read as vectors/
    );
    expect(document.querySelector('[data-part="clean-up-report"]')?.textContent).toMatch(
      /No point was moved\.|largest point movement/
    );
    expect(document.querySelectorAll('[data-corner]')).toHaveLength(4);
  });

  it('holds Import until the meanings are confirmed, then imports what was cleaned', async () => {
    await openWith(fixture('kabuto-styled.svg', 'image/svg+xml'));
    expect(button('Import')?.disabled).toBe(true);
    expect(text()).toContain('then confirm, to import');

    await act(async () => checkbox().click());
    await settle();
    expect(button('Import')?.disabled).toBe(false);

    await press('Import');
    expect(mocks.importIntoEdit).toHaveBeenCalledTimes(1);
    const request = (
      mocks.importIntoEdit.mock.calls[0] as unknown as [Record<string, unknown>]
    )[0] as {
      segments: unknown[];
      filename: string;
      sourceName: string;
    };
    expect(request.segments).toHaveLength(36);
    expect(request).toMatchObject({
      filename: 'kabuto-styled.fold',
      sourceName: 'kabuto-styled.svg',
    });
    expect(document.querySelector('[role="dialog"]')).toBeNull();
  });

  it('lights a group on the page when its row is pressed', async () => {
    await openWith(fixture('kabuto-styled.svg', 'image/svg+xml'));
    expect(document.querySelectorAll('[data-part="highlight"]')).toHaveLength(0);
    const pick = document.querySelector(
      '[aria-label="Line groups"] li button'
    ) as HTMLButtonElement;
    await act(async () => pick.click());
    expect(document.querySelectorAll('[data-part="highlight"]').length).toBeGreaterThan(0);
    expect(pick.getAttribute('aria-pressed')).toBe('true');
  });

  it('asks before it snaps, never moves a point on its own, and imports what was chosen', async () => {
    const snapped: CleanSegment[] = [{ a: [0, 0], b: [1, 0], meaning: 'border' }];
    mocks.exactness.mockResolvedValue({
      kind: 'snappable',
      segments: snapped,
      largestMove: 0.0123,
    } satisfies ExactnessVerdict);
    await openWith(fixture('kabuto-styled.svg', 'image/svg+xml'));
    await act(async () => checkbox().click());
    await settle();

    expect(document.querySelector('[data-part="exactness"]')?.textContent).toContain(
      'up to 1.2% of the paper’s longer side'
    );
    expect(button('Import')?.disabled).toBe(true);
    expect(text()).toContain('Choose whether to snap the points');

    await press('Keep as drawn');
    expect(button('Import')?.disabled).toBe(false);
    await press('Import');
    const kept = (mocks.importIntoEdit.mock.calls[0] as unknown as [{ segments: unknown[] }])[0];
    expect(kept.segments).toHaveLength(36);

    await act(async () => openImportCreasePattern());
    mocks.pick.mockResolvedValueOnce(fixture('kabuto-styled.svg', 'image/svg+xml'));
    await press('Choose file…');
    await act(async () => checkbox().click());
    await settle();
    await press('Snap points');
    await press('Import');
    const snappedCall = (
      mocks.importIntoEdit.mock.calls[1] as unknown as [{ segments: unknown[] }]
    )[0];
    expect(snappedCall.segments).toBe(snapped);
  });

  it('says that creases must be assigned when mountain and valley cannot be told apart', async () => {
    const creases = Array.from({ length: 8 }, (_, i) => {
      const v = 40 + i * 40;
      return `<line x1="${v}" y1="20" x2="${v}" y2="380" stroke="#e00000" stroke-width="1"/>`;
    }).join('');
    const svg =
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400">' +
      '<rect x="20" y="20" width="360" height="360" fill="none" stroke="#000" stroke-width="2"/>' +
      creases +
      '</svg>';
    await openWith({
      bytes: new TextEncoder().encode(svg),
      name: 'lone-colour.svg',
      path: null,
      mimeType: 'image/svg+xml',
    });
    expect(text()).toContain('cannot be told apart in this drawing');
    expect(text()).toContain('Assign each one in Edit before you make instructions');
    expect(document.querySelector('[data-part="clean-up-report"]')?.textContent).toMatch(
      /creases will import unassigned/
    );
  });

  it('hands the page to Detect as an image when the route is switched, and closes', async () => {
    const heard = vi.fn<(event: Event) => void>();
    window.addEventListener(CP_DETECT_OPEN_EVENT, heard);
    try {
      await openWith(fixture('kabuto-styled.svg', 'image/svg+xml'));
      await press('Detect from the picture');
      expect(document.querySelector('[data-part="route-reason"]')?.textContent).toMatch(
        /You chose/
      );
      await press('Open in Detect CP from Image');
      const detail = (heard.mock.calls[0][0] as CustomEvent<unknown>).detail;
      expect(isCpDetectImageFileDetail(detail)).toBe(true);
      expect(detail).toMatchObject({
        source: 'import-dialog',
        file: { name: 'kabuto-styled.png', mimeType: 'image/png' },
      });
      expect(mocks.importIntoEdit).not.toHaveBeenCalled();
      expect(document.querySelector('[role="dialog"]')).toBeNull();
    } finally {
      window.removeEventListener(CP_DETECT_OPEN_EVENT, heard);
    }
  });

  it('sends a picture-only SVG and a PNG to Detect on its own route', async () => {
    const heard = vi.fn<(event: Event) => void>();
    window.addEventListener(CP_DETECT_OPEN_EVENT, heard);
    try {
      await openWith(fixture('image-only.svg', 'image/svg+xml'));
      expect(document.querySelector('[data-part="route-reason"]')?.textContent).toMatch(
        /picture with no lines to read/
      );
      await press('Open in Detect CP from Image');
      expect(heard).toHaveBeenCalledTimes(1);

      await act(async () => openImportCreasePattern());
      const png = {
        bytes: new Uint8Array([137, 80, 78, 71]),
        name: 'photo.png',
        path: null,
        mimeType: 'image/png',
      };
      mocks.pick.mockResolvedValueOnce(png);
      await press('Choose file…');
      expect(document.querySelector('[data-part="route-reason"]')?.textContent).toMatch(
        /This is a picture/
      );
      await press('Open in Detect CP from Image');
      const detail = (heard.mock.calls[1][0] as CustomEvent<{ file: OpenBinaryFileResult }>).detail;
      expect(detail.file.bytes).toEqual(png.bytes);
      expect(detail.file.name).toBe('photo.png');
    } finally {
      window.removeEventListener(CP_DETECT_OPEN_EVENT, heard);
    }
  });

  it('sends a scanned PDF page to Detect with a rendered page', async () => {
    const heard = vi.fn<(event: Event) => void>();
    window.addEventListener(CP_DETECT_OPEN_EVENT, heard);
    try {
      await openWith(fixture('scan.pdf', 'application/pdf'));
      expect(document.querySelector('[data-part="route-reason"]')?.textContent).toMatch(
        /treated as a picture/
      );
      await press('Open in Detect CP from Image');
      expect(heard.mock.calls[0]?.[0]).toBeDefined();
      const detail = (heard.mock.calls[0][0] as CustomEvent<{ file: OpenBinaryFileResult }>).detail;
      expect(detail.file.name).toBe('scan-page-1.png');
    } finally {
      window.removeEventListener(CP_DETECT_OPEN_EVENT, heard);
    }
  });

  it('shows the pages of a PDF and reads the one chosen', async () => {
    await openWith(fixture('multipage.pdf', 'application/pdf'));
    const pages = document.querySelectorAll('[aria-label="Pages"] button');
    expect(pages.length).toBeGreaterThan(1);
    expect(pages[0].getAttribute('aria-pressed')).toBe('true');
    await press('Page 2');
    expect(button('Page 2')?.getAttribute('aria-pressed')).toBe('true');
  });

  it('shows no error from the first file’s preview when a second file replaces it', async () => {
    mocks.renderPagePicture.mockImplementationOnce(
      (source: { doc: { close: () => Promise<void> } }) =>
        new Promise((_, reject) => {
          const close = source.doc.close;
          source.doc.close = async () => {
            reject(new Error('Worker was destroyed'));
            await close();
          };
        })
    );
    await openWith(fixture('multipage.pdf', 'application/pdf'));
    await openWith(fixture('kabuto-rgb.pdf', 'application/pdf'));
    expect(document.querySelector('[role="alert"]')).toBeNull();
    expect(document.querySelectorAll('[aria-label="Line groups"] li').length).toBeGreaterThan(0);
  });

  it('clears the error of a file that failed when the next one opens', async () => {
    await openWith(fixture('encrypted.pdf', 'application/pdf'));
    expect(document.querySelector('[role="alert"]')).not.toBeNull();
    await openWith(fixture('kabuto-styled.svg', 'image/svg+xml'));
    expect(document.querySelector('[role="alert"]')).toBeNull();
  });

  it('closes a PDF that finishes loading after the dialog has closed', async () => {
    let release: () => void = () => undefined;
    mocks.loadGate = new Promise((resolve) => (release = resolve));
    mocks.pick.mockResolvedValueOnce(fixture('kabuto-rgb.pdf', 'application/pdf'));
    await act(async () => openImportCreasePattern());
    await press('Choose file…');
    await press('Cancel');
    expect(document.querySelector('[role="dialog"]')).toBeNull();
    release();
    await settle();
    expect(mocks.loaded).toHaveLength(1);
    expect(mocks.loaded[0].close).toHaveBeenCalled();
  });

  it('puts an encrypted PDF in plain words', async () => {
    await openWith(fixture('encrypted.pdf', 'application/pdf'));
    expect(document.querySelector('[role="alert"]')?.textContent).toMatch(
      /protected by a password/
    );
    expect(button('Choose file…')).toBeDefined();
  });

  it('refuses a file it cannot use', async () => {
    await openWith({
      bytes: new Uint8Array([1]),
      name: 'notes.txt',
      path: null,
      mimeType: 'text/plain',
    });
    expect(document.querySelector('[role="alert"]')?.textContent).toMatch(
      /Use a PDF, an SVG, or a PNG/
    );
  });

  it('takes a dropped file', async () => {
    await act(async () => openImportCreasePattern());
    const dropped = new File([readFileSync(join(fixtures, 'kabuto-styled.svg'))], 'dropped.svg', {
      type: 'image/svg+xml',
    });
    const dialog = document.querySelector('[role="dialog"]')!;
    const event = new Event('drop', { bubbles: true, cancelable: true });
    Object.defineProperty(event, 'dataTransfer', { value: { files: [dropped] } });
    await act(async () => void dialog.dispatchEvent(event));
    await settle();
    expect(document.querySelectorAll('[aria-label="Line groups"] li')).toHaveLength(3);
  });
});
