/**
 * What kind of file the owner gave the Import crease pattern dialog, and the
 * extensions its picker and drop accept.
 */
export const IMPORT_EXTENSIONS = ['pdf', 'svg', 'png', 'jpg', 'jpeg', 'webp'];
export const IMPORT_MIME_TYPES = [
  'application/pdf',
  'image/svg+xml',
  'image/png',
  'image/jpeg',
  'image/webp',
];

export type ImportFileKind = 'pdf' | 'svg' | 'image';

export function importFileKind(file: { name: string; mimeType: string }): ImportFileKind | null {
  const extension = file.name.split('.').pop()?.toLowerCase() ?? '';
  if (file.mimeType === 'application/pdf' || extension === 'pdf') return 'pdf';
  if (file.mimeType === 'image/svg+xml' || extension === 'svg') return 'svg';
  if (
    ['image/png', 'image/jpeg', 'image/webp'].includes(file.mimeType) ||
    ['png', 'jpg', 'jpeg', 'webp'].includes(extension)
  ) {
    return 'image';
  }
  return null;
}

/** The file's name without its extension, for the names of what is made from it. */
export function fileStem(name: string): string {
  return name.replace(/\.[^.]+$/, '') || 'crease-pattern';
}
