import { useEffect, useState } from 'react';
import { isRefused } from './instructionsPort';
import type { ListedFormsAsk } from './layerOrderChoice';

export type ListedFormPictures =
  | { readonly status: 'loading' }
  | { readonly status: 'ready'; readonly front: string; readonly back: string }
  | { readonly status: 'unavailable' };

/** The front and back pictures of one listed form, drawn as the session gives them. */
export function useListedFormPictures(ask: ListedFormsAsk, listed: number): ListedFormPictures {
  const [pictures, setPictures] = useState<ListedFormPictures>({ status: 'loading' });
  useEffect(() => {
    let current = true;
    setPictures({ status: 'loading' });
    ask.pictures(listed).then(
      (answer) => {
        if (!current) return;
        setPictures(
          isRefused(answer)
            ? { status: 'unavailable' }
            : { status: 'ready', front: answer.front, back: answer.back }
        );
      },
      () => current && setPictures({ status: 'unavailable' })
    );
    return () => {
      current = false;
    };
  }, [ask, listed]);
  return pictures;
}

/** SVG text as an image source: shown by an `img`, so nothing in it can run. */
export function svgDataUrl(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}
