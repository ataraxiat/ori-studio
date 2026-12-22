import { describe, expect, it, vi } from 'vitest';
import type { FoldImportView } from '../../fold/io/foldImportLayerOrder';
import type { LayerOrderDialogOutcome } from '../../layer-order/dialog/layerOrderDialogGateway';
import type { LayerOrderRequest } from '../../lib/layerOrder/layerOrderRequest';
import { fakePort, ONE_FORM, refusal, THREE_FORMS } from './fakeSessionPort';
import type { LayerOpening } from './instructionsPort';
import {
  formChooser,
  instructionsLayerOrderRequest,
  type FormChoiceDeps,
} from './layerOrderChoice';

const OPENING = {
  source: {
    segments: [],
    starting_face_id: 3,
    aux_segments: [],
    digest: 'digest-1',
  },
  shown: null,
  look: { side: 'back', turn_deg: 90 },
  held: { spot: null, rest_turn_deg: 0, rest_side: 'front' },
} as unknown as LayerOpening;

const VIEW = {
  lineStyle: 'plain',
  lineWidth: 1,
  foldAngleDisplay: 'off',
} as unknown as FoldImportView;

function deps(outcome: LayerOrderDialogOutcome, list: number | 'cancelled' = 1) {
  const requests: LayerOrderRequest[] = [];
  const chooseFromList = vi.fn(async () => list);
  const value: FormChoiceDeps = {
    openLayerOrder: async (request) => {
      requests.push(request);
      return outcome;
    },
    view: () => VIEW,
    chooseFromList,
  };
  return { value, requests, chooseFromList };
}

function portWithOpening(opening: LayerOpening | ReturnType<typeof refusal> = OPENING) {
  const port = fakePort({ forms: THREE_FORMS });
  port.layerOpening = async () => {
    port.calls.push('layerOpening');
    return opening;
  };
  return port;
}

const applied = (relations: number[]): LayerOrderDialogOutcome => ({
  kind: 'applied',
  applied: {
    record: {} as never,
    relations: new Uint32Array(relations),
    source: { digest: 'digest-1' } as never,
  },
});

describe('the Layer order request for a session', () => {
  const request = instructionsLayerOrderRequest(OPENING, VIEW);

  it('leaves out the surface', () => {
    expect('surface' in request).toBe(false);
  });

  it('takes the opening in Fold’s look, with no record, no pin and no Rotate', () => {
    expect(request).toMatchObject({
      record: null,
      rotate: false,
      source: { startingFaceId: 3, digest: 'digest-1' },
      look: { side: 'back', turnDeg: 90 },
    });
    expect('held' in request).toBe(false);
  });
});

describe('choosing a form', () => {
  it('takes the only form as it is', async () => {
    const port = fakePort({ forms: ONE_FORM });
    const { value, requests } = deps({ kind: 'cancelled' });
    const result = await formChooser(value, new AbortController().signal)(port, ONE_FORM);
    expect(result).toBe('picked');
    expect(port.calls).toEqual(['pickListed:0']);
    expect(requests).toHaveLength(0);
  });

  it('answers the session with the digest and relations the dialog applied', async () => {
    const port = portWithOpening();
    const pick = vi.spyOn(port, 'pickFromDialog');
    const { value, requests } = deps(applied([4, 2, 5, 2]));
    const result = await formChooser(value, new AbortController().signal)(port, THREE_FORMS);
    expect(result).toBe('picked');
    expect(requests).toHaveLength(1);
    expect(pick).toHaveBeenCalledWith('digest-1', new Uint32Array([4, 2, 5, 2]));
  });

  it('keeps the first listed form when Apply changes nothing', async () => {
    const port = portWithOpening();
    const { value } = deps({ kind: 'unchanged' });
    await expect(formChooser(value, new AbortController().signal)(port, THREE_FORMS)).resolves.toBe(
      'picked'
    );
    expect(port.calls).toContain('pickListed:0');
  });

  it('ends the run when the dialog is cancelled', async () => {
    const port = portWithOpening();
    const { value } = deps({ kind: 'cancelled' });
    await expect(formChooser(value, new AbortController().signal)(port, THREE_FORMS)).resolves.toBe(
      'cancelled'
    );
  });

  it('passes the run’s signal to the dialog so Cancel withdraws it', async () => {
    const port = portWithOpening();
    const seen: (AbortSignal | undefined)[] = [];
    const signal = new AbortController().signal;
    const { value } = deps({ kind: 'cancelled' });
    const open = value.openLayerOrder;
    const watching: FormChoiceDeps = {
      ...value,
      openLayerOrder: async (request, options) => {
        seen.push(options.signal);
        return open(request, options);
      },
    };
    await formChooser(watching, signal)(port, THREE_FORMS);
    expect(seen).toEqual([signal]);
  });

  it.each([['busy' as const], ['unavailable' as const]])(
    'shows the numbered list when the dialog is %s',
    async (kind) => {
      const port = portWithOpening();
      const { value, chooseFromList } = deps({ kind }, 2);
      const result = await formChooser(value, new AbortController().signal)(port, THREE_FORMS);
      expect(result).toBe('picked');
      expect(chooseFromList).toHaveBeenCalledOnce();
      expect(port.calls).toContain('pickListed:2');
    }
  );

  describe('when the opening is refused with import_layer_unavailable', () => {
    it('shows the numbered list with a way to load each form’s pictures', async () => {
      const port = portWithOpening(refusal('import_layer_unavailable', 'No dialog for this one.'));
      const { value, chooseFromList, requests } = deps({ kind: 'cancelled' }, 1);
      const result = await formChooser(value, new AbortController().signal)(port, THREE_FORMS);
      expect(result).toBe('picked');
      expect(requests).toHaveLength(0);
      const [ask] = chooseFromList.mock.calls[0] as unknown as [
        { forms: unknown; pictures: (i: number) => Promise<unknown> },
      ];
      expect(ask.forms).toEqual(THREE_FORMS);
      await ask.pictures(1);
      expect(port.calls).toContain('formPictures:1');
      expect(port.calls).toContain('pickListed:1');
    });

    it('ends the run when the list is cancelled', async () => {
      const port = portWithOpening(refusal('import_layer_unavailable', 'No dialog for this one.'));
      const { value } = deps({ kind: 'cancelled' }, 'cancelled');
      await expect(
        formChooser(value, new AbortController().signal)(port, THREE_FORMS)
      ).resolves.toBe('cancelled');
    });
  });

  it('ends the run with any other refusal of the opening', async () => {
    const port = portWithOpening(refusal('import_no_order', 'No order fits.'));
    const { value, chooseFromList } = deps({ kind: 'cancelled' });
    await expect(
      formChooser(value, new AbortController().signal)(port, THREE_FORMS)
    ).resolves.toEqual(refusal('import_no_order', 'No order fits.'));
    expect(chooseFromList).not.toHaveBeenCalled();
  });

  it('ends the run when the session refuses the dialog’s pick', async () => {
    const port = portWithOpening();
    port.pickFromDialog = async () => refusal('pick_digest_mismatch', 'The faces changed.');
    const { value } = deps(applied([1, 2]));
    await expect(
      formChooser(value, new AbortController().signal)(port, THREE_FORMS)
    ).resolves.toEqual(refusal('pick_digest_mismatch', 'The faces changed.'));
  });
});
