import type { TFunction } from 'i18next';
import { VectorImportError } from './vectorTypes';

/** A file the readers refused, in words for the owner. */
export function vectorImportErrorMessage(t: TFunction, error: unknown): string {
  if (error instanceof VectorImportError) {
    switch (error.code) {
      case 'pdf-encrypted':
        return t(
          'errors:vectorImport.pdfEncrypted',
          'This PDF is protected by a password. Save an unprotected copy and import that.'
        );
      case 'pdf-damaged':
        return t(
          'errors:vectorImport.pdfDamaged',
          'This file is not a readable PDF. It may be damaged or cut short.'
        );
      case 'pdf-unreadable':
        return t(
          'errors:vectorImport.pdfUnreadable',
          'The PDF could not be read. Try saving it again from the program that made it.'
        );
      case 'not-svg':
        return t('errors:vectorImport.notSvg', 'This file is not an SVG drawing.');
      case 'page-out-of-range':
        return t('errors:vectorImport.pageOutOfRange', 'The PDF has no such page.');
    }
  }
  return error instanceof Error
    ? error.message
    : t('errors:vectorImport.unknown', 'The file could not be imported.');
}
