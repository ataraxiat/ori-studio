import { useTranslation } from 'react-i18next';
import { stageWords } from '../../cp-workspace/instructions/instructionsWords';
import type { InstructionsRun } from '../../cp-workspace/instructions/instructionsRuns';
import styles from './RunProgress.module.css';

function seconds(ms: number): string {
  return (ms / 1000).toFixed(1);
}

/** Where the live run is: its stage, and while it searches, how many states in how long. */
export function RunProgress({ run }: { run: InstructionsRun }) {
  const { t } = useTranslation();
  return (
    <div className={styles.root} role="status" data-stage={run.stage}>
      <span className={styles.stage}>{stageWords(t, run.stage)}</span>
      {run.stage === 'searching' && (
        <span className={styles.figures}>
          {t('dialogs:instructions.progress.states', {
            count: run.states,
            defaultValue_one: '{{count}} state tried',
            defaultValue_other: '{{count}} states tried',
          })}
          {' · '}
          {t('dialogs:instructions.progress.elapsed', '{{seconds}} s', {
            seconds: seconds(run.elapsedMs),
          })}
        </span>
      )}
      {run.stopping && (
        <span className={styles.figures}>
          {t(
            'dialogs:instructions.progress.stopping',
            'Stopping. The plan is made from what was found.'
          )}
        </span>
      )}
    </div>
  );
}
