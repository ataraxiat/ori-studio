/**
 * The page as a picture with the crease pattern's box on it. The box has a
 * handle at each corner that the owner drags (or moves with the arrow keys), and
 * one group of lines can be lit up. Everything is drawn in page units in one SVG,
 * so the box, the lines and the picture cannot drift apart however the SVG is
 * sized.
 */
import { useRef, type KeyboardEvent, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { clientToPage, dragCorner } from '../../cp-workspace/vector-import/boxEditing';
import type { Corners } from '../../cp-workspace/vector-import/geometry';
import type { RenderedPicture } from '../../cp-workspace/vector-import/pageRender';
import type { VectorStroke } from '../../cp-workspace/vector-import/vectorTypes';
import styles from './PagePreview.module.css';

interface PagePreviewProps {
  picture: RenderedPicture | null;
  page: { width: number; height: number };
  box: Corners;
  /** The strokes of the group that is lit. */
  highlight: readonly VectorStroke[];
  /** The box can be dragged. */
  editable: boolean;
  onBox: (box: Corners) => void;
}

const MIN_SIDE_SHARE = 0.03;
const NUDGE_SHARE = 0.004;

export function PagePreview({ picture, page, box, highlight, editable, onBox }: PagePreviewProps) {
  const { t } = useTranslation();
  const svg = useRef<SVGSVGElement>(null);
  const dragging = useRef<number | null>(null);
  const diagonal = Math.hypot(page.width, page.height);
  const handle = diagonal * 0.011;

  const move = (index: number, to: [number, number]) =>
    onBox(dragCorner(box, index, to, page, MIN_SIDE_SHARE * diagonal));

  const onPointerMove = (event: PointerEvent<SVGSVGElement>) => {
    const index = dragging.current;
    const element = svg.current;
    if (index === null || !element) return;
    move(
      index,
      clientToPage(element.getBoundingClientRect(), page, { x: event.clientX, y: event.clientY })
    );
  };

  const onKeyDown = (index: number, event: KeyboardEvent<SVGCircleElement>) => {
    const step = diagonal * NUDGE_SHARE * (event.shiftKey ? 5 : 1);
    const delta: Record<string, [number, number]> = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, -step],
      ArrowDown: [0, step],
    };
    const d = delta[event.key];
    if (!d) return;
    event.preventDefault();
    move(index, [box[index][0] + d[0], box[index][1] + d[1]]);
  };

  const corners = [
    t('dialogs:importCreasePattern.corner.topLeft', 'top left'),
    t('dialogs:importCreasePattern.corner.topRight', 'top right'),
    t('dialogs:importCreasePattern.corner.bottomRight', 'bottom right'),
    t('dialogs:importCreasePattern.corner.bottomLeft', 'bottom left'),
  ];

  return (
    <div className={styles.frame} style={{ aspectRatio: `${page.width} / ${page.height}` }}>
      <svg
        ref={svg}
        className={styles.page}
        viewBox={`0 0 ${page.width} ${page.height}`}
        role="group"
        aria-label={t(
          'dialogs:importCreasePattern.preview',
          'Page with the crease pattern outlined'
        )}
        onPointerMove={onPointerMove}
        onPointerUp={() => (dragging.current = null)}
        onPointerCancel={() => (dragging.current = null)}
      >
        {picture ? (
          <image href={picture.src} x={0} y={0} width={page.width} height={page.height} />
        ) : (
          <rect className={styles.blank} x={0} y={0} width={page.width} height={page.height} />
        )}
        <polygon
          className={styles.box}
          data-part="box"
          points={box.map((p) => p.join(',')).join(' ')}
        />
        {highlight.map((s, i) => (
          <line
            key={i}
            className={styles.lit}
            data-part="highlight"
            x1={s.a[0]}
            y1={s.a[1]}
            x2={s.b[0]}
            y2={s.b[1]}
          />
        ))}
        {editable &&
          box.map((p, i) => (
            <circle
              key={i}
              className={styles.handle}
              data-corner={i}
              cx={p[0]}
              cy={p[1]}
              r={handle}
              tabIndex={0}
              role="button"
              aria-label={t(
                'dialogs:importCreasePattern.moveCorner',
                'Move the {{corner}} corner',
                {
                  corner: corners[i],
                }
              )}
              onPointerDown={(event) => {
                event.currentTarget.setPointerCapture?.(event.pointerId);
                dragging.current = i;
              }}
              onKeyDown={(event) => onKeyDown(i, event)}
            />
          ))}
      </svg>
    </div>
  );
}
