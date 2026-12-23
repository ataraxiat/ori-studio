import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { instructionsRows } from '../../cp-workspace/instructions/instructionsRows';
import type { Plan } from '../../cp-workspace/instructions/planTypes';
import styles from './StepList.module.css';

/**
 * The plan's steps, numbered as the Diagram numbers them, each with what the
 * engine proved of it. A step
 * the engine did not prove says so on its own row, in words, and not by colour
 * alone.
 */
export function StepList({ plan }: { plan: Plan }) {
  const { t } = useTranslation();
  const rows = useMemo(() => instructionsRows(t, plan), [t, plan]);
  if (rows.length === 0) return null;
  return (
    <section className={styles.root} aria-labelledby="instructions-steps-heading">
      <h3 id="instructions-steps-heading" className={styles.heading}>
        {t('dialogs:instructions.steps.heading', 'Steps')}
      </h3>
      <ol className={styles.list}>
        {rows.map((row, index) => (
          <li key={index} className={styles.row} data-proof={row.proof}>
            <span className={styles.number} aria-hidden="true">
              {row.number}
            </span>
            <div className={styles.text}>
              <span className={styles.title}>{row.title}</span>
              {row.sentence !== '' && <span className={styles.sentence}>{row.sentence}</span>}
              {row.label !== null && <span className={styles.label}>{row.label}</span>}
              <span className={styles.proof}>{row.proofWords}</span>
            </div>
          </li>
        ))}
      </ol>
    </section>
  );
}
