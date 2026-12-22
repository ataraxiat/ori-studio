/**
 * The pages of a PDF as thumbnails, page 1 first. Thumbnails are drawn one after
 * another while the dialog is open, so the first ones appear at once and a long
 * document does not hold the page picture back; past {@link THUMBNAIL_LIMIT}
 * pages a button carries only its number.
 */
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { PdfDocument } from '../../cp-workspace/vector-import/pdfReader';
import { renderPdfThumbnail } from '../../cp-workspace/vector-import/pageRender';
import styles from './PdfPagePicker.module.css';

export const THUMBNAIL_LIMIT = 40;
const THUMBNAIL_WIDTH = 96;

interface PdfPagePickerProps {
  doc: PdfDocument;
  current: number;
  disabled: boolean;
  onSelect: (pageNumber: number) => void;
}

export function PdfPagePicker({ doc, current, disabled, onSelect }: PdfPagePickerProps) {
  const { t } = useTranslation();
  const [thumbnails, setThumbnails] = useState<Record<number, string>>({});

  useEffect(() => {
    let live = true;
    void (async () => {
      for (let n = 1; n <= Math.min(doc.pageCount, THUMBNAIL_LIMIT) && live; n += 1) {
        try {
          const src = await renderPdfThumbnail(doc, n, THUMBNAIL_WIDTH);
          if (live) setThumbnails((held) => ({ ...held, [n]: src }));
        } catch {
          // A page that will not draw keeps its number.
        }
      }
    })();
    return () => {
      live = false;
    };
  }, [doc]);

  return (
    <div
      className={styles.pages}
      role="group"
      aria-label={t('dialogs:importCreasePattern.pages', 'Pages')}
    >
      {Array.from({ length: doc.pageCount }, (_, i) => i + 1).map((n) => (
        <button
          key={n}
          type="button"
          className={styles.page}
          aria-pressed={n === current}
          aria-label={t('dialogs:importCreasePattern.pageNumber', 'Page {{n}}', { n })}
          disabled={disabled}
          onClick={() => onSelect(n)}
        >
          {thumbnails[n] ? <img src={thumbnails[n]} alt="" className={styles.thumbnail} /> : null}
          <span className={styles.number}>{n}</span>
        </button>
      ))}
    </div>
  );
}
