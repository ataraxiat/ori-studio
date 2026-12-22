import type { TFunction } from 'i18next';
import type { CleanUpReport } from './cleanUp';

/** A share of the paper's longer side, as the percentage the owner reads. */
export function paperShare(units: number): string {
  const percent = units * 100;
  if (percent === 0) return '0';
  return percent < 0.01 ? '<0.01' : percent.toFixed(percent < 1 ? 2 : 1);
}

/**
 * What the clean-up did, as sentences: what it counted, and how far it moved the
 * farthest point. A sentence is left out when its count is zero, except the
 * movement, which is always said, since "no point moved" is the reassurance.
 */
export function cleanUpSentences(t: TFunction, report: CleanUpReport): string[] {
  const out: string[] = [];
  out.push(
    t('dialogs:importCreasePattern.report.read', {
      count: report.input,
      ignored: report.ignored,
      defaultValue_one: 'Read 1 line ({{ignored}} set aside as ignored).',
      defaultValue_other: 'Read {{count}} lines ({{ignored}} set aside as ignored).',
    })
  );
  if (report.endpointsJoined > 0 || report.endpointsSnappedToLines > 0) {
    out.push(
      t(
        'dialogs:importCreasePattern.report.joined',
        'Joined {{joined}} line ends that nearly met, and moved {{onto}} onto a line they nearly touched.',
        { joined: report.endpointsJoined, onto: report.endpointsSnappedToLines }
      )
    );
  }
  if (report.crossingsSplit + report.tJunctionsSplit > 0) {
    out.push(
      t('dialogs:importCreasePattern.report.split', {
        count: report.crossingsSplit + report.tJunctionsSplit,
        defaultValue_one: 'Split lines at 1 crossing or junction.',
        defaultValue_other: 'Split lines at {{count}} crossings and junctions.',
      })
    );
  }
  if (report.duplicatesMerged + report.collinearVertices > 0) {
    out.push(
      t('dialogs:importCreasePattern.report.merged', {
        count: report.duplicatesMerged + report.collinearVertices,
        defaultValue_one: 'Merged 1 duplicate or overlapping piece.',
        defaultValue_other: 'Merged {{count}} duplicate or overlapping pieces.',
      })
    );
  }
  if (report.conflicts > 0) {
    out.push(
      t('dialogs:importCreasePattern.report.conflicts', {
        count: report.conflicts,
        defaultValue_one:
          '1 place where a mountain and a valley lay on each other was left unassigned.',
        defaultValue_other:
          '{{count}} places where a mountain and a valley lay on each other were left unassigned.',
      })
    );
  }
  if (report.nearMisses > 0) {
    out.push(
      t('dialogs:importCreasePattern.report.nearMisses', {
        count: report.nearMisses,
        defaultValue_one: '1 line end came close to a line but was left unjoined.',
        defaultValue_other: '{{count}} line ends came close to a line but were left unjoined.',
      })
    );
  }
  out.push(
    report.largestMove > 0
      ? t(
          'dialogs:importCreasePattern.report.moved',
          'The largest point movement is {{share}}% of the paper’s longer side.',
          { share: paperShare(report.largestMove) }
        )
      : t('dialogs:importCreasePattern.report.notMoved', 'No point was moved.')
  );
  return out;
}
