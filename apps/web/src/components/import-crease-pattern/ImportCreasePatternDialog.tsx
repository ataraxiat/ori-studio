/**
 * Import crease pattern (spec 7.1 to 7.5): one dialog for a PDF, an SVG or a
 * picture. A page with lines of its own is read as vectors, with the owner
 * outlining the pattern and saying what each kind of line means; a scan, a
 * picture-only SVG or a picture file goes to Detect CP from Image. The route is
 * suggested, shown with its reason, and can be switched.
 *
 * What the owner decides lives in `cp-workspace/vector-import/importSession`,
 * and what the decisions lead to in `useImportCreasePattern`. This file is the
 * layout and the words.
 */
import { useEffect, useState, type DragEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { FileUp, Loader2 } from 'lucide-react';
import { IMPORT_CP_OPEN_EVENT } from '../../lib/importCreasePatternEntry';
import { cleanUpSentences, paperShare } from '../../cp-workspace/vector-import/cleanUpWords';
import { unassignedGroups } from '../../cp-workspace/vector-import/meaningChoices';
import type { ImportBlock, ImportRoute } from '../../cp-workspace/vector-import/importSession';
import { Button } from '../ui/Button';
import { ModalFrame } from '../ui/ModalFrame';
import { Notice } from '../ui/Notice';
import { Pager } from '../ui/Pager';
import { SegmentedControl } from '../ui/SegmentedControl';
import { LineGroupList } from './LineGroupList';
import { PagePreview } from './PagePreview';
import { PdfPagePicker } from './PdfPagePicker';
import { useImportCreasePattern } from './useImportCreasePattern';
import styles from './ImportCreasePatternDialog.module.css';

export function ImportCreasePatternDialog() {
  const [opener, setOpener] = useState<{ element: HTMLElement | null } | null>(null);
  useEffect(() => {
    const onOpen = () =>
      setOpener({
        element: document.activeElement instanceof HTMLElement ? document.activeElement : null,
      });
    window.addEventListener(IMPORT_CP_OPEN_EVENT, onOpen);
    return () => window.removeEventListener(IMPORT_CP_OPEN_EVENT, onOpen);
  }, []);
  return opener ? (
    <ImportCreasePatternBody returnFocus={opener.element} onClose={() => setOpener(null)} />
  ) : null;
}

function blockText(t: TFunction, block: ImportBlock): string {
  switch (block) {
    case 'no-lines':
      return t('dialogs:importCreasePattern.block.noLines', 'No lines are chosen to import.');
    case 'zero-extent':
      return t(
        'dialogs:importCreasePattern.block.zeroExtent',
        'The chosen lines all lie on one straight line, so they describe no paper. Choose more lines to import.'
      );
    case 'confirm-meanings':
      return t(
        'dialogs:importCreasePattern.block.confirm',
        'Check what each group of lines means, then confirm, to import.'
      );
    case 'choose-snap':
      return t(
        'dialogs:importCreasePattern.block.snap',
        'Choose whether to snap the points, to import.'
      );
    case 'raster-unavailable':
      return t(
        'dialogs:importCreasePattern.block.raster',
        'Detecting from a picture is not available here.'
      );
  }
}

function routeReason(
  t: TFunction,
  kind: 'pdf' | 'svg' | 'image',
  suggested: { reason: string; usableLines: number } | null,
  route: ImportRoute,
  suggestedRoute: ImportRoute | null
): string {
  if (kind === 'image') {
    return t(
      'dialogs:importCreasePattern.route.picture',
      'This is a picture, so its lines are found by Detect CP from Image.'
    );
  }
  if (!suggested) return '';
  if (suggestedRoute !== null && route !== suggestedRoute) {
    return t(
      'dialogs:importCreasePattern.route.switched',
      'You chose this route. The suggestion was the other one.'
    );
  }
  switch (suggested.reason) {
    case 'enough-lines':
      return t('dialogs:importCreasePattern.route.enough', {
        count: suggested.usableLines,
        defaultValue_one: 'The page draws 1 line that can be read, so it is read as vectors.',
        defaultValue_other:
          'The page draws {{count}} lines that can be read, so they are read as vectors.',
      });
    case 'too-few-lines':
      return t('dialogs:importCreasePattern.route.few', {
        count: suggested.usableLines,
        defaultValue_one:
          'The page draws only 1 line that can be read, so it is treated as a picture.',
        defaultValue_other:
          'The page draws only {{count}} lines that can be read, so it is treated as a picture.',
      });
    default:
      return t(
        'dialogs:importCreasePattern.route.imageOnly',
        'The page is a picture with no lines to read, so it is treated as a picture.'
      );
  }
}

function ImportCreasePatternBody({
  returnFocus,
  onClose,
}: {
  returnFocus: HTMLElement | null;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const m = useImportCreasePattern(onClose);
  const { file, page, view, choices, dispatch } = m;
  const [dropActive, setDropActive] = useState(false);
  const busy = m.busy !== null;
  const [pictureFile, setPictureFile] = useState<string | null>(null);
  useEffect(() => {
    if (file?.kind !== 'image') {
      setPictureFile(null);
      return undefined;
    }
    const url = URL.createObjectURL(
      new Blob([new Uint8Array(file.bytes)], { type: file.mimeType })
    );
    setPictureFile(url);
    return () => URL.revokeObjectURL(url);
  }, [file]);

  const onDrop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    setDropActive(false);
    const dropped = event.dataTransfer.files?.[0];
    if (dropped && !busy) void m.drop(dropped);
  };

  const route: ImportRoute = file?.kind === 'image' ? 'raster' : (view?.route ?? 'vector');
  const lit = view?.groups.find((g) => g.id === choices.highlight)?.strokes ?? [];
  const vectorWorking = route === 'vector' && m.working;
  const primaryDisabled = !file || busy || m.block !== null || vectorWorking;

  const footer = file ? (
    <span className={styles.footnote}>
      {m.block
        ? blockText(t, m.block)
        : route === 'raster'
          ? t(
              'dialogs:importCreasePattern.footer.raster',
              'The page opens in Detect CP from Image, which asks before it uses the picture.'
            )
          : t(
              'dialogs:importCreasePattern.footer.vector',
              'The creases are added to Edit with the page picture under them.'
            )}
    </span>
  ) : undefined;

  return (
    <ModalFrame
      title={t('dialogs:importCreasePattern.title', 'Import crease pattern')}
      detail={file?.name}
      size="workspace"
      layout="fill"
      returnFocus={returnFocus}
      onClose={onClose}
      closeOnBackdrop={false}
      onDragOver={(event) => {
        event.preventDefault();
        setDropActive(true);
      }}
      onDragLeave={() => setDropActive(false)}
      onDrop={onDrop}
      footer={footer}
      actions={
        <>
          <Button variant="ghost" onClick={onClose}>
            {t('dialogs:common.cancel', 'Cancel')}
          </Button>
          <Button
            variant="primary"
            disabled={primaryDisabled}
            onClick={() => void (route === 'raster' ? m.sendToDetector() : m.importVector())}
          >
            {m.busy === 'importing' ? <Loader2 size={14} className={styles.spin} /> : null}
            {route === 'raster'
              ? t('dialogs:importCreasePattern.detect', 'Open in Detect CP from Image')
              : t('dialogs:importCreasePattern.import', 'Import')}
          </Button>
        </>
      }
    >
      <div className={styles.body} data-drop={dropActive || undefined}>
        {m.error && <Notice tone="danger">{m.error}</Notice>}
        {!file ? (
          <div className={styles.empty}>
            <FileUp size={28} aria-hidden="true" />
            <p>
              {t(
                'dialogs:importCreasePattern.drop',
                'Drop a PDF, an SVG, or a PNG, JPEG or WebP image here.'
              )}
            </p>
            <Button variant="primary" disabled={busy} onClick={() => void m.choose()}>
              {m.busy === 'reading' ? <Loader2 size={14} className={styles.spin} /> : null}
              {t('dialogs:importCreasePattern.choose', 'Choose file…')}
            </Button>
          </div>
        ) : (
          <div className={styles.layout}>
            <div className={styles.preview}>
              {pictureFile ? (
                <img
                  className={styles.photo}
                  src={pictureFile}
                  alt={t('dialogs:importCreasePattern.picture', 'The picture to detect from')}
                />
              ) : page && view ? (
                <PagePreview
                  picture={m.picture}
                  page={page}
                  box={view.box}
                  highlight={lit}
                  editable={route === 'vector' && !busy}
                  onBox={(box) => dispatch({ type: 'set-box', box })}
                />
              ) : null}
            </div>
            <div className={styles.controls}>
              <Button variant="ghost" size="sm" disabled={busy} onClick={() => void m.choose()}>
                {t('dialogs:importCreasePattern.another', 'Choose another file…')}
              </Button>
              {file.doc && file.doc.pageCount > 1 && (
                <PdfPagePicker
                  doc={file.doc}
                  current={file.pageNumber}
                  disabled={busy}
                  onSelect={(n) => void m.selectPage(n)}
                />
              )}
              <section className={styles.section}>
                <h3 className={styles.heading}>
                  {t('dialogs:importCreasePattern.routeHeading', 'How to read it')}
                </h3>
                {file.kind !== 'image' && (
                  <SegmentedControl<ImportRoute>
                    aria-label={t('dialogs:importCreasePattern.routeLabel', 'How to read the page')}
                    value={route}
                    onChange={m.setRoute}
                    options={[
                      {
                        value: 'vector',
                        label: t('dialogs:importCreasePattern.route.vector', 'Read its lines'),
                      },
                      {
                        value: 'raster',
                        label: t(
                          'dialogs:importCreasePattern.route.raster',
                          'Detect from the picture'
                        ),
                      },
                    ]}
                  />
                )}
                <p className={styles.note} data-part="route-reason">
                  {routeReason(
                    t,
                    file.kind,
                    view?.suggested ?? null,
                    route,
                    view?.suggested.route ?? null
                  )}
                </p>
              </section>
              {route === 'vector' && page && view && <VectorSections m={m} />}
            </div>
          </div>
        )}
      </div>
    </ModalFrame>
  );
}

function VectorSections({ m }: { m: ReturnType<typeof useImportCreasePattern> }) {
  const { t } = useTranslation();
  const { view, page, choices, dispatch, cleaned } = m;
  if (!view || !page) return null;
  const count = view.candidates.length;
  const pageOnly =
    view.candidates[Math.min(choices.candidate, count - 1)]?.evidence.kind === 'page';
  const unassigned = unassignedGroups(view.groups, view.meanings);
  const unassignedCreases = cleaned?.segments.filter((s) => s.meaning === 'unassigned').length ?? 0;
  const noBorder = !Object.values(view.meanings).includes('border');
  return (
    <>
      <section className={styles.section}>
        <h3 className={styles.heading}>
          {t('dialogs:importCreasePattern.boxHeading', 'Where the pattern is')}
        </h3>
        <p className={styles.note}>
          {pageOnly
            ? t(
                'dialogs:importCreasePattern.box.none',
                'No outline was found, so the whole page is chosen. Drag the corners to outline the crease pattern.'
              )
            : t(
                'dialogs:importCreasePattern.box.found',
                'The outlined box is the best match. Drag its corners to change it.'
              )}
        </p>
        {count > 1 && (
          <Pager
            label={t('dialogs:importCreasePattern.outlines', 'Outlines found')}
            previous={{
              label: t('dialogs:importCreasePattern.previousOutline', 'Previous outline'),
              disabled: choices.candidate <= 0,
              run: () => dispatch({ type: 'select-candidate', index: choices.candidate - 1 }),
            }}
            next={{
              label: t('dialogs:importCreasePattern.nextOutline', 'Next outline'),
              disabled: choices.candidate >= count - 1,
              run: () => dispatch({ type: 'select-candidate', index: choices.candidate + 1 }),
            }}
          >
            {t('dialogs:importCreasePattern.outlineOf', '{{n}} of {{total}}', {
              n: choices.candidate + 1,
              total: count,
            })}
          </Pager>
        )}
        {page.curves > 0 && (
          <Notice tone="warning">
            {t('dialogs:importCreasePattern.curves', {
              count: page.curves,
              defaultValue_one: '1 curved piece was ignored. Only straight lines are imported.',
              defaultValue_other:
                '{{count}} curved pieces were ignored. Only straight lines are imported.',
            })}
          </Notice>
        )}
      </section>
      <section className={styles.section}>
        <h3 className={styles.heading}>
          {t('dialogs:importCreasePattern.groupsHeading', 'What the lines mean')}
        </h3>
        {view.groups.length === 0 ? (
          <p className={styles.note}>
            {t('dialogs:importCreasePattern.noGroups', 'There are no lines inside the box.')}
          </p>
        ) : (
          <>
            <LineGroupList
              groups={view.groups}
              suggestions={view.suggestions}
              meanings={view.meanings}
              highlight={choices.highlight}
              onHighlight={(group) => dispatch({ type: 'highlight', group })}
              onMeaning={(group, meaning) => dispatch({ type: 'set-meaning', group, meaning })}
            />
            <label className={styles.confirm}>
              <input
                type="checkbox"
                checked={choices.confirmed}
                onChange={(event) => dispatch({ type: 'confirm', confirmed: event.target.checked })}
              />
              <span>
                {t(
                  'dialogs:importCreasePattern.confirm',
                  'I have checked what each group of lines means'
                )}
              </span>
            </label>
            {unassigned.length > 0 && (
              <Notice tone="warning">
                {t(
                  'dialogs:importCreasePattern.unassignedNote',
                  'Mountain and valley cannot be told apart in this drawing, so those creases import unassigned. Assign each one in Edit before you make instructions.'
                )}
              </Notice>
            )}
            {noBorder && (
              <p className={styles.note}>
                {t(
                  'dialogs:importCreasePattern.noBorder',
                  'No group is the border, so the edge of the box is drawn as the paper’s edge.'
                )}
              </p>
            )}
          </>
        )}
      </section>
      {cleaned && (
        <section className={styles.section}>
          <h3 className={styles.heading}>
            {t('dialogs:importCreasePattern.cleanHeading', 'Clean-up')}
          </h3>
          <ul className={styles.report} data-part="clean-up-report">
            {cleanUpSentences(t, cleaned.report).map((sentence) => (
              <li key={sentence}>{sentence}</li>
            ))}
            {unassignedCreases > 0 && (
              <li>
                {t('dialogs:importCreasePattern.report.unassigned', {
                  count: unassignedCreases,
                  defaultValue_one: '1 crease will import unassigned.',
                  defaultValue_other: '{{count}} creases will import unassigned.',
                })}
              </li>
            )}
          </ul>
          <ExactnessAsk m={m} />
        </section>
      )}
    </>
  );
}

function ExactnessAsk({ m }: { m: ReturnType<typeof useImportCreasePattern> }) {
  const { t } = useTranslation();
  const { exactness } = m;
  if (exactness === 'checking') {
    return (
      <p className={styles.note} data-part="exactness">
        {t(
          'dialogs:importCreasePattern.exact.checking',
          'Checking that the lines sit on a grid that can be folded…'
        )}
      </p>
    );
  }
  if (!exactness || exactness.kind === 'unchecked') return null;
  if (exactness.kind === 'exact') {
    return (
      <p className={styles.note} data-part="exactness">
        {t(
          'dialogs:importCreasePattern.exact.exact',
          'Every line sits exactly on a grid that can be folded.'
        )}
      </p>
    );
  }
  if (exactness.kind === 'off-lattice') {
    return (
      <p className={styles.note} data-part="exactness">
        {t(
          'dialogs:importCreasePattern.exact.offLattice',
          'Some lines do not sit on a regular grid, so there is nothing to snap them to. They import as drawn.'
        )}
      </p>
    );
  }
  return (
    <div className={styles.ask} data-part="exactness">
      <Notice tone="info">
        {t(
          'dialogs:importCreasePattern.exact.snappable',
          'The lines are close to an exact grid but not on it. Snapping would move points by up to {{share}}% of the paper’s longer side. Nothing moves unless you choose Snap points.',
          { share: paperShare(exactness.largestMove) }
        )}
      </Notice>
      <SegmentedControl<'keep' | 'snap'>
        aria-label={t('dialogs:importCreasePattern.exact.choice', 'Snap points to the grid')}
        value={m.snap}
        onChange={m.setSnap}
        options={[
          { value: 'keep', label: t('dialogs:importCreasePattern.exact.keep', 'Keep as drawn') },
          { value: 'snap', label: t('dialogs:importCreasePattern.exact.snap', 'Snap points') },
        ]}
      />
    </div>
  );
}
