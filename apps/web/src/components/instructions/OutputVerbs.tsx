import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../ui/Button';
import type { InstructionsVerb } from '../../cp-workspace/instructions/instructionsActions';
import type {
  BuiltOutput,
  BuiltOutputKind,
} from '../../cp-workspace/instructions/instructionsRecord';
import type { VerbRefusal } from '../../cp-workspace/instructions/instructionsDialogStore';
import { builtWords, verbRefusalWords } from '../../cp-workspace/instructions/instructionsWords';
import { Notice } from '../ui/Notice';
import styles from './OutputVerbs.module.css';

/**
 * What the plan can be turned into: the cards, the Fold sequence, the Diagram.
 * A verb that cannot act says why on its own row, and a refusal from the last
 * press is named under the list.
 */
export function OutputVerbs({
  verbs,
  built,
  building,
  refusal,
}: {
  verbs: readonly InstructionsVerb[];
  built: readonly BuiltOutput[];
  building: BuiltOutputKind | null;
  refusal: VerbRefusal | null;
}) {
  const { t } = useTranslation();
  const idBase = useId();
  if (verbs.length === 0) return null;
  return (
    <section className={styles.root} aria-labelledby={`${idBase}-heading`}>
      <h3 id={`${idBase}-heading`} className={styles.heading}>
        {t('dialogs:instructions.outputs.heading', 'Use this plan')}
      </h3>
      <ul className={styles.list}>
        {verbs.map((verb) => {
          const done = built.some((output) => output.kind === verb.id);
          const hintId = `${idBase}-${verb.id}-hint`;
          return (
            <li key={verb.id} className={styles.row} data-output={verb.id}>
              <Button
                size="sm"
                variant="secondary"
                disabled={verb.disabled}
                aria-describedby={verb.hint ? hintId : undefined}
                onClick={() => verb.run()}
              >
                {building === verb.id
                  ? t('dialogs:instructions.outputs.building', 'Adding…')
                  : verb.label}
              </Button>
              {verb.hint && (
                <span id={hintId} className={styles.hint}>
                  {verb.hint}
                </span>
              )}
              {done && !verb.hint && (
                <span className={styles.done}>
                  {t('dialogs:instructions.outputs.done', '{{output}} added', {
                    output: builtWords(t, verb.id as BuiltOutputKind),
                  })}
                </span>
              )}
            </li>
          );
        })}
      </ul>
      {refusal && <Notice tone="danger">{verbRefusalWords(t, refusal)}</Notice>}
    </section>
  );
}
