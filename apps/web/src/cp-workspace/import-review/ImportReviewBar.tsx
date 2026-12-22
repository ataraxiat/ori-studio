/**
 * The review of a crease pattern that was just imported, as a bar along the
 * bottom of the Edit canvas: the source picture's opacity and a show and hide
 * for it, the foldability problems with next and previous (the markers are the
 * canvas's own), and Continue, which says why it is not yet allowed. Not shown
 * unless an import began a review of this document.
 */
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { ArrowRight, ChevronDown, ChevronUp, Eye, EyeOff, X } from 'lucide-react';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { Slider } from '../../components/ui/Slider';
import type { ContinueBlock } from './continueGate';
import { useImportReview } from './useImportReview';
import styles from './ImportReviewBar.module.css';

function blockText(t: TFunction, block: ContinueBlock): string {
  switch (block.kind) {
    case 'unassigned':
      return t('panels:creasePattern.importReview.blockUnassigned', {
        count: block.count,
        defaultValue_one: '1 crease is unassigned. Make it a mountain or a valley.',
        defaultValue_other: '{{count}} creases are unassigned. Make each a mountain or a valley.',
      });
    case 'not-flat-foldable':
      return t('panels:creasePattern.importReview.blockFoldable', {
        count: block.count,
        defaultValue_one: 'The pattern cannot fold flat: 1 foldability error.',
        defaultValue_other: 'The pattern cannot fold flat: {{count}} foldability errors.',
      });
    case 'checking':
      return t(
        'panels:creasePattern.importReview.blockChecking',
        'Checking that the pattern folds flat…'
      );
  }
}

export function ImportReviewBar() {
  const { t } = useTranslation();
  const review = useImportReview();
  if (!review) return null;
  const { underlay, problems, blocks } = review;
  const percent = underlay ? Math.round(underlay.opacity * 100) : 0;
  return (
    <section
      className={styles.bar}
      data-import-review=""
      aria-label={t('panels:creasePattern.importReview.label', 'Review of {{name}}', {
        name: review.sourceName,
      })}
    >
      {underlay && (
        <div
          className={styles.group}
          role="group"
          aria-label={t('panels:creasePattern.importReview.picture', 'Source picture')}
        >
          <IconButton
            size="sm"
            aria-pressed={!underlay.hidden}
            aria-label={
              underlay.hidden
                ? t('panels:creasePattern.importReview.showPicture', 'Show the source picture')
                : t('panels:creasePattern.importReview.hidePicture', 'Hide the source picture')
            }
            onClick={review.toggleUnderlay}
          >
            {underlay.hidden ? <EyeOff size={15} /> : <Eye size={15} />}
          </IconButton>
          <Slider
            min={0}
            max={100}
            value={percent}
            disabled={underlay.hidden}
            onChange={(value) => review.setOpacity(value / 100)}
            aria-label={t('panels:creasePattern.importReview.opacity', 'Source picture opacity')}
            aria-valuetext={`${percent}%`}
            className={styles.slider}
          />
        </div>
      )}
      <div
        className={styles.group}
        role="group"
        aria-label={t('panels:creasePattern.importReview.problems', 'Foldability problems')}
      >
        <IconButton
          size="sm"
          disabled={problems.count === 0}
          aria-label={t('panels:creasePattern.importReview.previous', 'Previous problem')}
          onClick={() => review.step(-1)}
        >
          <ChevronUp size={15} />
        </IconButton>
        <span className={styles.count} aria-live="polite">
          {problems.checking
            ? t('panels:creasePattern.importReview.checkingProblems', 'Checking…')
            : problems.count === 0
              ? t('panels:creasePattern.importReview.noProblems', 'No problems')
              : problems.position === null
                ? t('panels:creasePattern.importReview.problemCount', {
                    count: problems.count,
                    defaultValue_one: '1 problem',
                    defaultValue_other: '{{count}} problems',
                  })
                : t('panels:creasePattern.importReview.problemAt', '{{n}} of {{total}}', {
                    n: problems.position,
                    total: problems.count,
                  })}
        </span>
        <IconButton
          size="sm"
          disabled={problems.count === 0}
          aria-label={t('panels:creasePattern.importReview.next', 'Next problem')}
          onClick={() => review.step(1)}
        >
          <ChevronDown size={15} />
        </IconButton>
      </div>
      <div className={styles.proceed}>
        {blocks.length > 0 && (
          <ul className={styles.reasons} data-part="continue-reasons">
            {blocks.map((block) => (
              <li key={block.kind}>{blockText(t, block)}</li>
            ))}
          </ul>
        )}
        <Button variant="primary" size="sm" disabled={blocks.length > 0} onClick={review.proceed}>
          {t('panels:creasePattern.importReview.continue', 'Continue')}
          <ArrowRight size={14} aria-hidden="true" />
        </Button>
      </div>
      <IconButton
        size="sm"
        aria-label={t('panels:creasePattern.importReview.dismiss', 'Close the review')}
        onClick={review.dismiss}
      >
        <X size={15} />
      </IconButton>
    </section>
  );
}
