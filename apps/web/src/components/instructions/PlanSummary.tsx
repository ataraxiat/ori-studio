import { useTranslation } from 'react-i18next';
import {
  failureWords,
  statusMeaning,
  statusTitle,
  summaryWords,
} from '../../cp-workspace/instructions/instructionsWords';
import type { Plan } from '../../cp-workspace/instructions/planTypes';
import styles from './PlanSummary.module.css';

/** What kind of plan this is, in words, and what the search found and proved. */
export function PlanSummary({ plan, moveSearch }: { plan: Plan; moveSearch: boolean }) {
  const { t } = useTranslation();
  return (
    <section
      className={styles.root}
      aria-labelledby="instructions-plan-heading"
      data-status={plan.status}
    >
      <h3 id="instructions-plan-heading" className={styles.title}>
        {statusTitle(t, plan.status)}
      </h3>
      <p className={styles.meaning}>{statusMeaning(t, plan.status)}</p>
      {plan.status === 'failed' ? (
        <p className={styles.line}>{failureWords(t, plan, moveSearch)}</p>
      ) : (
        <ul className={styles.lines}>
          {summaryWords(t, plan, moveSearch).map((line) => (
            <li key={line} className={styles.line}>
              {line}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
