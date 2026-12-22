/**
 * The state behind the Import crease pattern dialog: the file, its page, what
 * the owner has decided about it (`importSession`), what follows from those
 * decisions (the clean-up and the exactness check), and the two ways out
 * (Detect, or Edit).
 *
 * The dialog mounts this only while it is open, so closing it drops the file,
 * the PDF document and every decision with it.
 */
import {
  useCallback,
  useDeferredValue,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
} from 'react';
import { useTranslation } from 'react-i18next';
import { decodeSvgText } from '../../lib/svgImage';
import { openCpDetectWithImageFile } from '../../lib/cpDetectEntry';
import { cpDetectAvailableHere } from '../../lib/workspaceCapabilities';
import { getFileService, type OpenBinaryFileResult } from '../../platform/fileService';
import { cleanUp, type CleanUpResult } from '../../cp-workspace/vector-import/cleanUp';
import { checkExactness, type ExactnessVerdict } from '../../cp-workspace/vector-import/exactness';
import {
  loadPdf,
  readPdfVector,
  type PdfDocument,
} from '../../cp-workspace/vector-import/pdfReader';
import { readSvgVector } from '../../cp-workspace/vector-import/svgReader';
import { vectorImportErrorMessage } from '../../cp-workspace/vector-import/importMessages';
import {
  candidatesOf,
  deriveImport,
  importBlock,
  INITIAL_CHOICES,
  reduceChoices,
  type ImportBlock,
  type ImportRoute,
} from '../../cp-workspace/vector-import/importSession';
import {
  hasBorder,
  labelStrokes,
  paperEdgeStrokes,
  unassignedGroups,
} from '../../cp-workspace/vector-import/meaningChoices';
import {
  renderPageFile,
  renderPagePicture,
  renderUnderlay,
  type PageSource,
  type RenderedPicture,
} from '../../cp-workspace/vector-import/pageRender';
import { underlayFrame } from '../../cp-workspace/vector-import/underlayFrame';
import type { VectorPage } from '../../cp-workspace/vector-import/vectorTypes';
import { fileStem, IMPORT_EXTENSIONS, IMPORT_MIME_TYPES, importFileKind } from './importFile';
import { importIntoEdit } from './importIntoEdit';

const PREVIEW_DIMENSION = 1400;
const DETECT_PAGE_DIMENSION = 2048;

interface LoadedFile {
  name: string;
  kind: 'pdf' | 'svg' | 'image';
  bytes: Uint8Array;
  mimeType: string;
  /** Set for a PDF. */
  doc: PdfDocument | null;
  pageNumber: number;
  /** Set for a PDF page or an SVG; null for a picture file. */
  page: VectorPage | null;
}

export type SnapChoice = 'keep' | 'snap';

export function useImportCreasePattern(onClose: () => void) {
  const { t } = useTranslation();
  const [file, setFile] = useState<LoadedFile | null>(null);
  const [choices, dispatch] = useReducer(reduceChoices, INITIAL_CHOICES);
  const [picture, setPicture] = useState<RenderedPicture | null>(null);
  const [busy, setBusy] = useState<'reading' | 'importing' | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [exactness, setExactness] = useState<ExactnessVerdict | 'checking' | null>(null);
  const [snap, setSnap] = useState<SnapChoice | null>(null);
  const docRef = useRef<PdfDocument | null>(null);
  // Bumped by every open and by unmount: async work that started under an older
  // value belongs to a file the owner has left, so it neither reports an error
  // nor keeps a document open.
  const openSerial = useRef(0);

  useEffect(
    () => () => {
      openSerial.current += 1;
      void docRef.current?.close().catch(() => undefined);
    },
    []
  );

  const page = file?.page ?? null;
  const candidates = useMemo(() => (page ? candidatesOf(page) : []), [page]);
  const view = useMemo(
    () => (page ? deriveImport(page, candidates, choices) : null),
    [page, candidates, choices]
  );

  const source: PageSource | null = useMemo(() => {
    if (!file) return null;
    if (file.kind === 'pdf' && file.doc) {
      return { kind: 'pdf', doc: file.doc, pageNumber: file.pageNumber };
    }
    return file.kind === 'svg' ? { kind: 'svg', bytes: file.bytes } : null;
  }, [file]);

  // The page as a picture, for the owner to check the box against.
  useEffect(() => {
    setPicture(null);
    if (!source || !page) return;
    let live = true;
    const serial = openSerial.current;
    const current = () => live && serial === openSerial.current;
    renderPagePicture(source, page, PREVIEW_DIMENSION)
      .then((rendered) => current() && setPicture(rendered))
      .catch((caught) => current() && setError(vectorImportErrorMessage(t, caught)));
    return () => {
      live = false;
    };
  }, [source, page, t]);

  const labelled = useMemo(() => {
    if (!view || view.route !== 'vector') return null;
    const strokes = labelStrokes(view.groups, view.meanings);
    return hasBorder(view.meanings) ? strokes : [...strokes, ...paperEdgeStrokes(view.box)];
  }, [view]);
  const settled = useDeferredValue(labelled);
  const settledBox = useDeferredValue(view?.box ?? null);
  const stale = settled !== labelled || settledBox !== (view?.box ?? null);

  const cleaned: CleanUpResult | null = useMemo(
    () => (settled && settledBox && settled.length > 0 ? cleanUp(settled, settledBox) : null),
    [settled, settledBox]
  );

  useEffect(() => {
    setSnap(null);
    if (!cleaned || cleaned.segments.length === 0) {
      setExactness(null);
      return;
    }
    let live = true;
    setExactness('checking');
    checkExactness(cleaned.segments, cleaned.paper).then(
      (verdict) => live && setExactness(verdict)
    );
    return () => {
      live = false;
    };
  }, [cleaned]);

  const rasterAvailable = cpDetectAvailableHere();
  const snapAsked = typeof exactness === 'object' && exactness?.kind === 'snappable';
  const block: ImportBlock | null =
    view && file
      ? importBlock({
          route: view.route,
          rasterAvailable,
          groups: view.groups,
          meanings: view.meanings,
          confirmed: choices.confirmed,
          snapAsked,
          snapAnswered: snap !== null,
          segments: cleaned?.segments ?? null,
        })
      : null;
  const working = stale || exactness === 'checking' || cleaned === null;

  const open = useCallback(
    async (opened: OpenBinaryFileResult) => {
      const kind = importFileKind(opened);
      if (!kind) {
        setError(
          t(
            'errors:importCreasePattern.unsupported',
            'Use a PDF, an SVG, or a PNG, JPEG or WebP image.'
          )
        );
        return;
      }
      const serial = (openSerial.current += 1);
      const current = () => serial === openSerial.current;
      setBusy('reading');
      setError(null);
      void docRef.current?.close().catch(() => undefined);
      docRef.current = null;
      try {
        dispatch({ type: 'reset' });
        if (kind === 'pdf') {
          const doc = await loadPdf(opened.bytes);
          if (!current()) {
            void doc.close().catch(() => undefined);
            return;
          }
          docRef.current = doc;
          const read = await readPdfVector(doc, 1);
          if (!current()) return;
          setFile({
            name: opened.name,
            kind,
            bytes: opened.bytes,
            mimeType: opened.mimeType,
            doc,
            pageNumber: 1,
            page: read,
          });
        } else if (kind === 'svg') {
          const read = readSvgVector(decodeSvgText(opened.bytes));
          setFile({
            name: opened.name,
            kind,
            bytes: opened.bytes,
            mimeType: opened.mimeType,
            doc: null,
            pageNumber: 1,
            page: read,
          });
        } else {
          setFile({
            name: opened.name,
            kind,
            bytes: opened.bytes,
            mimeType: opened.mimeType,
            doc: null,
            pageNumber: 1,
            page: null,
          });
        }
      } catch (caught) {
        if (!current()) return;
        setFile(null);
        setError(vectorImportErrorMessage(t, caught));
      } finally {
        if (current()) setBusy(null);
      }
    },
    [t]
  );

  const choose = useCallback(async () => {
    try {
      const picked = await getFileService().openBinaryFile({
        title: t('dialogs:importCreasePattern.pickerTitle', 'Import crease pattern'),
        extensions: IMPORT_EXTENSIONS,
        mimeTypes: IMPORT_MIME_TYPES,
        filterName: t('dialogs:importCreasePattern.filterName', 'PDF, SVG or image'),
      });
      if (picked) await open(picked);
    } catch (caught) {
      setError(vectorImportErrorMessage(t, caught));
    }
  }, [open, t]);

  const drop = useCallback(
    async (dropped: File) => {
      await open({
        bytes: new Uint8Array(await dropped.arrayBuffer()),
        name: dropped.name,
        path: null,
        mimeType: dropped.type || 'application/octet-stream',
      });
    },
    [open]
  );

  const selectPage = useCallback(
    async (pageNumber: number) => {
      if (!file?.doc || pageNumber === file.pageNumber) return;
      setBusy('reading');
      setError(null);
      try {
        const read = await readPdfVector(file.doc, pageNumber);
        dispatch({ type: 'reset' });
        setFile({ ...file, pageNumber, page: read });
      } catch (caught) {
        setError(vectorImportErrorMessage(t, caught));
      } finally {
        setBusy(null);
      }
    },
    [file, t]
  );

  const sendToDetector = useCallback(async () => {
    if (!file) return;
    setBusy('importing');
    setError(null);
    try {
      const handed: OpenBinaryFileResult =
        file.kind === 'image' || !source || !page
          ? { bytes: file.bytes, name: file.name, path: null, mimeType: file.mimeType }
          : await renderPageFile(
              source,
              page,
              file.kind === 'pdf'
                ? `${fileStem(file.name)}-page-${file.pageNumber}.png`
                : `${fileStem(file.name)}.png`,
              DETECT_PAGE_DIMENSION
            );
      onClose();
      openCpDetectWithImageFile(handed);
    } catch (caught) {
      setError(vectorImportErrorMessage(t, caught));
      setBusy(null);
    }
  }, [file, onClose, page, source, t]);

  const importVector = useCallback(async () => {
    if (!file || !source || !page || !cleaned) return;
    setBusy('importing');
    setError(null);
    try {
      const segments =
        snap === 'snap' && typeof exactness === 'object' && exactness?.kind === 'snappable'
          ? exactness.segments
          : cleaned.segments;
      const frame = underlayFrame(cleaned.pageToPaper, cleaned.paper);
      const rendered = await renderUnderlay(source, page, frame);
      await importIntoEdit({
        segments,
        picture: rendered,
        frame,
        filename: `${fileStem(file.name)}.fold`,
        sourceName: file.name,
        label: t('dialogs:importCreasePattern.addLabel', 'Import crease pattern'),
        failure: t(
          'errors:importCreasePattern.addFailed',
          'The crease pattern could not be added.'
        ),
      });
      onClose();
    } catch (caught) {
      setError(vectorImportErrorMessage(t, caught));
      setBusy(null);
    }
  }, [cleaned, exactness, file, onClose, page, snap, source, t]);

  const setRoute = useCallback(
    (route: ImportRoute) => dispatch({ type: 'switch-route', route }),
    []
  );

  return {
    file,
    page,
    picture,
    view,
    choices,
    dispatch,
    cleaned,
    exactness,
    snap,
    setSnap,
    block,
    working,
    busy,
    error,
    rasterAvailable,
    unassigned: view ? unassignedGroups(view.groups, view.meanings) : [],
    open,
    choose,
    drop,
    selectPage,
    setRoute,
    sendToDetector,
    importVector,
  };
}
