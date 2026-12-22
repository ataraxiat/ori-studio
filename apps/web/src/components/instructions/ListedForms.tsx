import { useTranslation } from 'react-i18next';
import { Button } from '../ui/Button';
import type { ListedFormsChoice } from '../../cp-workspace/instructions/instructionsDialogStore';
import {
  svgDataUrl,
  useListedFormPictures,
} from '../../cp-workspace/instructions/useListedFormPictures';
import type { ListedFormsAsk } from '../../cp-workspace/instructions/layerOrderChoice';
import styles from './ListedForms.module.css';

function FormCard({
  ask,
  listed,
  onPick,
}: {
  ask: ListedFormsAsk;
  listed: number;
  onPick: (listed: number) => void;
}) {
  const { t } = useTranslation();
  const pictures = useListedFormPictures(ask, listed);
  const number = listed + 1;
  return (
    <li className={styles.card} data-testid="instructions-form">
      <div className={styles.pictures} data-status={pictures.status}>
        {pictures.status === 'ready' ? (
          <>
            <img
              className={styles.picture}
              src={svgDataUrl(pictures.front)}
              alt={t('dialogs:instructions.forms.front', 'Front of finished form {{number}}', {
                number,
              })}
            />
            <img
              className={styles.picture}
              src={svgDataUrl(pictures.back)}
              alt={t('dialogs:instructions.forms.back', 'Back of finished form {{number}}', {
                number,
              })}
            />
          </>
        ) : (
          <span className={styles.placeholder}>
            {pictures.status === 'loading'
              ? t('dialogs:instructions.forms.loading', 'Drawing…')
              : t('dialogs:instructions.forms.noPicture', 'No picture')}
          </span>
        )}
      </div>
      <Button size="sm" variant="secondary" onClick={() => onPick(listed)}>
        {t('dialogs:instructions.forms.use', 'Use form {{number}}', { number })}
      </Button>
    </li>
  );
}

/**
 * The numbered list of finished forms, shown when the Layer order dialog cannot
 * open on this pattern: the owner picks one by its pictures.
 */
export function ListedForms({ choice }: { choice: ListedFormsChoice }) {
  const { t } = useTranslation();
  const { ask } = choice;
  const { forms } = ask;
  return (
    <section className={styles.root} aria-labelledby="instructions-forms-heading">
      <h3 id="instructions-forms-heading" className={styles.heading}>
        {t('dialogs:instructions.forms.heading', 'Choose the finished form')}
      </h3>
      <p className={styles.lead}>
        {forms.more
          ? t(
              'dialogs:instructions.forms.leadMore',
              'This crease pattern folds flat in more ways than are listed here. Choose one of the first {{count}}.',
              { count: forms.listed }
            )
          : t(
              'dialogs:instructions.forms.lead',
              'This crease pattern folds flat in more than one way. Choose the one you want to make instructions for.'
            )}
      </p>
      <ol className={styles.list}>
        {Array.from({ length: forms.listed }, (_, listed) => (
          <FormCard key={listed} ask={ask} listed={listed} onPick={choice.answer} />
        ))}
      </ol>
    </section>
  );
}
