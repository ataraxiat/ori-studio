/**
 * The groups of lines the page draws, one row each: how they look, what they are
 * suggested to be, and what the owner says they are. Pressing a row lights its
 * lines on the page.
 */
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import {
  MEANING_CHOICES,
  type MeaningChoice,
} from '../../cp-workspace/vector-import/meaningChoices';
import type {
  DashClass,
  MeaningSuggestion,
  StrokeGroup,
} from '../../cp-workspace/vector-import/lineMeaning';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '../ui/Select';
import styles from './LineGroupList.module.css';

export function meaningLabel(t: TFunction, meaning: MeaningChoice): string {
  switch (meaning) {
    case 'mountain':
      return t('dialogs:importCreasePattern.meaning.mountain', 'Mountain');
    case 'valley':
      return t('dialogs:importCreasePattern.meaning.valley', 'Valley');
    case 'border':
      return t('dialogs:importCreasePattern.meaning.border', 'Border');
    case 'auxiliary':
      return t('dialogs:importCreasePattern.meaning.auxiliary', 'Auxiliary');
    case 'unassigned':
      return t('dialogs:importCreasePattern.meaning.unassigned', 'Unassigned crease');
    case 'ignore':
      return t('dialogs:importCreasePattern.meaning.ignore', 'Ignore');
  }
}

function dashLabel(t: TFunction, dash: DashClass): string {
  switch (dash) {
    case 'solid':
      return t('dialogs:importCreasePattern.dash.solid', 'solid');
    case 'dotted':
      return t('dialogs:importCreasePattern.dash.dotted', 'dotted');
    case 'dashed':
      return t('dialogs:importCreasePattern.dash.dashed', 'dashed');
    case 'dash-dot':
      return t('dialogs:importCreasePattern.dash.dashDot', 'dash-dot');
    case 'dash-dot-dot':
      return t('dialogs:importCreasePattern.dash.dashDotDot', 'dash-dot-dot');
  }
}

function reasonLabel(t: TFunction, reason: MeaningSuggestion['reason']): string {
  switch (reason) {
    case 'outline':
      return t('dialogs:importCreasePattern.reason.outline', 'it runs along the outline');
    case 'colour':
      return t('dialogs:importCreasePattern.reason.colour', 'from its colour');
    case 'dash':
      return t('dialogs:importCreasePattern.reason.dash', 'from its dash pattern');
    case 'grey':
      return t('dialogs:importCreasePattern.reason.grey', 'it is grey or white');
    case 'neutral-solid':
      return t('dialogs:importCreasePattern.reason.neutral', 'nothing in the drawing says');
  }
}

interface LineGroupListProps {
  groups: readonly StrokeGroup[];
  suggestions: readonly MeaningSuggestion[];
  meanings: Readonly<Record<string, MeaningChoice>>;
  highlight: string | null;
  onHighlight: (group: string | null) => void;
  onMeaning: (group: string, meaning: MeaningChoice) => void;
}

export function LineGroupList({
  groups,
  suggestions,
  meanings,
  highlight,
  onHighlight,
  onMeaning,
}: LineGroupListProps) {
  const { t } = useTranslation();
  return (
    <ul className={styles.list} aria-label={t('dialogs:importCreasePattern.groups', 'Line groups')}>
      {groups.map((group, i) => {
        const suggestion = suggestions[i];
        const lit = highlight === group.id;
        return (
          <li
            key={group.id}
            className={styles.row}
            data-group={group.id}
            data-lit={lit || undefined}
          >
            <button
              type="button"
              className={styles.pick}
              aria-pressed={lit}
              onClick={() => onHighlight(lit ? null : group.id)}
            >
              <span
                className={styles.swatch}
                style={{ '--swatch': group.color ?? 'transparent' } as React.CSSProperties}
                data-unknown={group.color === null || undefined}
                aria-hidden="true"
              />
              <span className={styles.text}>
                <span className={styles.name}>
                  {t('dialogs:importCreasePattern.groupName', {
                    count: group.strokes.length,
                    dash: dashLabel(t, group.dashClass),
                    defaultValue_one: '1 {{dash}} line',
                    defaultValue_other: '{{count}} {{dash}} lines',
                  })}
                </span>
                <span className={styles.hint}>
                  {t(
                    'dialogs:importCreasePattern.suggested',
                    'Suggested: {{meaning}}, {{reason}}.',
                    {
                      meaning: meaningLabel(t, suggestion.meaning),
                      reason: reasonLabel(t, suggestion.reason),
                    }
                  )}
                </span>
              </span>
            </button>
            <Select
              value={meanings[group.id]}
              onValueChange={(value) => onMeaning(group.id, value as MeaningChoice)}
            >
              <SelectTrigger
                aria-label={t(
                  'dialogs:importCreasePattern.meaningOf',
                  'What {{lines}} lines mean',
                  {
                    lines: group.strokes.length,
                  }
                )}
              >
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {MEANING_CHOICES.map((choice) => (
                  <SelectItem key={choice} value={choice}>
                    {meaningLabel(t, choice)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </li>
        );
      })}
    </ul>
  );
}
