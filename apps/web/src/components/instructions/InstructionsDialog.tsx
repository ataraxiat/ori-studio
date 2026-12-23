import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../ui/Button';
import { ModalFrame } from '../ui/ModalFrame';
import { Notice } from '../ui/Notice';
import { instructionsVerbs } from '../../cp-workspace/instructions/instructionsActions';
import { closeInstructionsDialog } from '../../cp-workspace/instructions/instructionsDialogStore';
import { runRefusalWords } from '../../cp-workspace/instructions/instructionsWords';
import { useInstructionsRun } from '../../cp-workspace/instructions/useInstructionsRun';
import { useInstructionsView } from '../../cp-workspace/instructions/useInstructionsView';
import { ListedForms } from './ListedForms';
import { OutputVerbs } from './OutputVerbs';
import { PlanSummary } from './PlanSummary';
import { RunProgress } from './RunProgress';
import { StepList } from './StepList';
import styles from './InstructionsDialog.module.css';

/**
 * Make instructions: turns the crease pattern in Edit into steps a person can
 * follow from a blank square, and says how much of each the engine proved.
 */
export function InstructionsDialog({ returnFocus }: { returnFocus: HTMLElement | null }) {
  const { t } = useTranslation();
  const view = useInstructionsView();
  const { make, stop, cancel, build } = useInstructionsRun();
  const { run, record, freshness, refusal, listChoice, building, verbRefusal, capabilities } = view;
  const verbs = useMemo(
    () => instructionsVerbs(t, { run, record, building }, { make, stop, cancel, build }),
    [t, run, record, building, make, stop, cancel, build]
  );

  const actions = (
    <>
      {verbs.stop && (
        <Button
          size="sm"
          variant="secondary"
          disabled={verbs.stop.disabled}
          onClick={verbs.stop.run}
        >
          {verbs.stop.label}
        </Button>
      )}
      {verbs.cancel && (
        <Button size="sm" variant="secondary" onClick={verbs.cancel.run}>
          {verbs.cancel.label}
        </Button>
      )}
      {!run && (
        <Button size="sm" variant="primary" disabled={verbs.make.disabled} onClick={verbs.make.run}>
          {verbs.make.label}
        </Button>
      )}
    </>
  );

  return (
    <ModalFrame
      title={t('dialogs:instructions.title', 'Make instructions')}
      describedBy="instructions-lead"
      size="form"
      returnFocus={returnFocus}
      onClose={closeInstructionsDialog}
      actions={actions}
    >
      <div className={styles.stack}>
        <p id="instructions-lead" className={styles.lead}>
          {t(
            'dialogs:instructions.lead',
            'Make steps for folding this crease pattern from a blank square. Each step says how much of it was proved.'
          )}
        </p>
        {capabilities && !capabilities.moveSearch && (
          <Notice tone="info">
            {t(
              'dialogs:instructions.noMoveSearch',
              'This build does not search for named moves. A plan here is a known base or a guided collapse.'
            )}
          </Notice>
        )}
        {listChoice && <ListedForms choice={listChoice} />}
        {run && !listChoice && <RunProgress run={run} />}
        {!run && refusal && <Notice tone="danger">{runRefusalWords(t, refusal)}</Notice>}
        {!run && record && freshness === 'pattern-changed' && (
          <Notice tone="warning">
            {t(
              'dialogs:instructions.fresh.patternChanged',
              'The crease pattern has changed since these instructions were made. Make them again to match it.'
            )}
          </Notice>
        )}
        {!run && record && freshness === 'engine-changed' && (
          <Notice tone="warning">
            {t(
              'dialogs:instructions.fresh.engineChanged',
              'These instructions were made with another version of the engine. Make them again to use this one.'
            )}
          </Notice>
        )}
        {!run && record && (
          <>
            <PlanSummary plan={record.plan} moveSearch={record.madeWith.moveSearch} />
            <StepList plan={record.plan} />
            <OutputVerbs
              verbs={verbs.outputs}
              built={record.built}
              building={building}
              refusal={verbRefusal}
            />
          </>
        )}
      </div>
    </ModalFrame>
  );
}
