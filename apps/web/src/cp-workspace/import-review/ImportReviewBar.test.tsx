import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { TooltipProvider } from '../../components/ui/Tooltip';
import type { OristudioCpDiagnosticEntry } from '../../engine/oristudioCpTypes';
import { createSourceUnderlay } from '../images/sourceUnderlay';

const mocks = vi.hoisted(() => ({
  handleMenuAction: vi.fn(async () => true),
  select: vi.fn(),
  list: {
    entries: [] as unknown[],
    activeId: null as string | null,
  },
}));

vi.mock('../../commands/menuActions', () => ({ handleMenuAction: mocks.handleMenuAction }));
vi.mock('../diagnostics/useCpDiagnosticList', () => ({
  useCpDiagnosticList: () => ({
    entries: mocks.list.entries,
    activeId: mocks.list.activeId,
    selectDiagnostic: mocks.select,
    status: null,
    hiddenCount: 0,
  }),
}));

const { useWorkspaceStore } = await import('../../store/workspaceStore');
const { ImportReviewBar } = await import('./ImportReviewBar');
const { useImportReviewStore } = await import('./importReviewStore');

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const entry = (id: string, severity: string): OristudioCpDiagnosticEntry =>
  ({ id, severity, rule: 'kawasaki', message: id }) as unknown as OristudioCpDiagnosticEntry;
const line = (color: string) => ({ a: { x: 0, y: 0 }, b: { x: 1, y: 1 }, color });
const underlay = createSourceUnderlay({
  src: 'data:image/jpeg;base64,AA',
  naturalWidth: 10,
  naturalHeight: 10,
  center: { x: 0, y: 0 },
  width: 100,
  height: 100,
  bottomZ: 0,
});

function seed(
  options: { lines?: string[]; errors?: number; checked?: boolean; stale?: boolean } = {}
) {
  const errors = Array.from({ length: options.errors ?? 0 }, (_, i) => entry(`e${i}`, 'error'));
  mocks.list.entries = errors;
  useWorkspaceStore.setState({
    oristudioCpDocument: {
      loadSerial: 7,
      document: {
        crease_pattern: { line_segments: (options.lines ?? ['Black0', 'Red1']).map(line) },
      },
    } as never,
    oristudioCpAnnotations: [underlay],
    oristudioCpCamvResult:
      options.checked === false ? null : ({ diagnostic_entries: errors } as never),
    oristudioCpCamvStale: options.stale ?? false,
  });
  useImportReviewStore.setState({
    review: { sourceName: 'kabuto.pdf', underlayId: underlay.id, loadSerial: 7 },
  });
}

let root: Root;
let host: HTMLDivElement;
const button = (name: string) =>
  [...document.querySelectorAll('button')].find(
    (b) => b.getAttribute('aria-label') === name || b.textContent === name
  ) as HTMLButtonElement | undefined;
const render = async () => {
  await act(async () =>
    root.render(
      <TooltipProvider>
        <ImportReviewBar />
      </TooltipProvider>
    )
  );
};

beforeEach(() => {
  vi.clearAllMocks();
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
  );
  mocks.list.activeId = null;
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  useImportReviewStore.getState().end();
  vi.unstubAllGlobals();
});

describe('the import review bar', () => {
  it('is not there until an import began a review of this document', async () => {
    seed();
    useImportReviewStore.getState().end();
    await render();
    expect(document.querySelector('[data-import-review]')).toBeNull();
  });

  it('goes when another document is loaded in its place', async () => {
    seed();
    await render();
    expect(document.querySelector('[data-import-review]')).not.toBeNull();
    await act(async () =>
      useWorkspaceStore.setState({
        oristudioCpDocument: {
          ...useWorkspaceStore.getState().oristudioCpDocument!,
          loadSerial: 8,
        },
      })
    );
    expect(document.querySelector('[data-import-review]')).toBeNull();
  });

  it('hides and shows the source picture, and sets how opaque it is', async () => {
    seed();
    await render();
    const picture = () => useWorkspaceStore.getState().oristudioCpAnnotations[0] as typeof underlay;
    expect(picture().hidden).toBe(false);

    await act(async () => button('Hide the source picture')!.click());
    expect(picture().hidden).toBe(true);
    expect(button('Show the source picture')).toBeDefined();

    await act(async () => button('Show the source picture')!.click());
    expect(picture().hidden).toBe(false);

    const slider = document.querySelector('input[type="range"]') as HTMLInputElement;
    expect(slider.value).toBe('50');
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
    await act(async () => {
      set.call(slider, '20');
      slider.dispatchEvent(new Event('input', { bubbles: true }));
    });
    expect(picture().opacity).toBeCloseTo(0.2, 6);
  });

  it('steps through the foldability problems, wrapping', async () => {
    seed({ errors: 2 });
    await render();
    expect(document.body.textContent).toContain('2 problems');
    await act(async () => button('Next problem')!.click());
    expect(mocks.select).toHaveBeenLastCalledWith('e0');
    mocks.list.activeId = 'e1';
    await render();
    await act(async () => button('Next problem')!.click());
    expect(mocks.select).toHaveBeenLastCalledWith('e0');
    await act(async () => button('Previous problem')!.click());
    expect(mocks.select).toHaveBeenLastCalledWith('e0');
    expect(document.body.textContent).toContain('2 of 2');
  });

  it('blocks Continue with the reason while the pattern cannot fold flat', async () => {
    seed({ errors: 2 });
    await render();
    expect(button('Continue')!.disabled).toBe(true);
    expect(document.querySelector('[data-part="continue-reasons"]')?.textContent).toBe(
      'The pattern cannot fold flat: 2 foldability errors.'
    );
  });

  it('blocks Continue while any crease is unassigned', async () => {
    seed({ lines: ['Black0', 'None', 'None', 'Red1'] });
    await render();
    expect(button('Continue')!.disabled).toBe(true);
    expect(document.querySelector('[data-part="continue-reasons"]')?.textContent).toContain(
      '2 creases are unassigned'
    );
  });

  it('waits for the foldability check before it lets Continue through', async () => {
    seed({ checked: false });
    await render();
    expect(button('Continue')!.disabled).toBe(true);
    expect(document.querySelector('[data-part="continue-reasons"]')?.textContent).toContain(
      'Checking that the pattern folds flat'
    );
  });

  it('waits for the check of the current lines when the result is from before an edit', async () => {
    seed({ stale: true });
    await render();
    expect(button('Continue')!.disabled).toBe(true);
    expect(document.querySelector('[data-part="continue-reasons"]')?.textContent).toBe(
      'Checking that the pattern folds flat…'
    );
    expect(document.body.textContent).not.toContain('No problems');
    expect(document.body.textContent).toContain('Checking…');
  });

  it('dispatches Make instructions from Continue when nothing blocks it', async () => {
    seed();
    await render();
    expect(document.querySelector('[data-part="continue-reasons"]')).toBeNull();
    await act(async () => button('Continue')!.click());
    expect(mocks.handleMenuAction).toHaveBeenCalledWith('cp.makeInstructions');
  });

  it('closes the review, leaving the picture where it is', async () => {
    seed();
    await render();
    await act(async () => button('Close the review')!.click());
    expect(document.querySelector('[data-import-review]')).toBeNull();
    expect(useWorkspaceStore.getState().oristudioCpAnnotations).toHaveLength(1);
  });
});
