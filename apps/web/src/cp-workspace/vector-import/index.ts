export * from './vectorTypes';
export { readSvgVector } from './svgReader';
export { loadPdf, readPdfVector, type PdfDocument } from './pdfReader';
export { chooseRoute, MIN_USABLE_LINES, type RouteChoice, type RouteReason } from './route';
export { findCreasePatterns, strokesInBox, type CpCandidate } from './creasePatternFinder';
export { orderCorners, pageCorners, type Corners } from './geometry';
export {
  groupStrokes,
  suggestMeaning,
  type DashClass,
  type MeaningSuggestion,
  type StrokeGroup,
  type StrokeMeaning,
  type SuggestedMeaning,
} from './lineMeaning';
export {
  cleanUp,
  type CleanMeaning,
  type CleanSegment,
  type CleanUpReport,
  type CleanUpResult,
  type MeaningStroke,
  type PointMove,
} from './cleanUp';
export { toFoldText } from './foldText';
