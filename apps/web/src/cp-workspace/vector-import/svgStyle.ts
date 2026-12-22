/**
 * The slice of CSS an SVG crease pattern uses: `<style>` rules, inline `style`
 * and presentation attributes, resolved by the cascade for the handful of
 * properties a stroke depends on. Selectors are matched by the document's own
 * `matches`, so any selector the engine knows works; only the cascade order is
 * computed here.
 */

export type StyleProperty =
  | 'stroke'
  | 'stroke-width'
  | 'stroke-dasharray'
  | 'stroke-opacity'
  | 'fill'
  | 'fill-opacity'
  | 'opacity'
  | 'display'
  | 'visibility'
  | 'color';

const PROPERTIES: readonly StyleProperty[] = [
  'stroke',
  'stroke-width',
  'stroke-dasharray',
  'stroke-opacity',
  'fill',
  'fill-opacity',
  'opacity',
  'display',
  'visibility',
  'color',
];

const PROPERTY_SET: ReadonlySet<string> = new Set(PROPERTIES);

/** Properties a child takes from its parent unless it sets its own. */
const INHERITED: ReadonlySet<StyleProperty> = new Set([
  'stroke',
  'stroke-width',
  'stroke-dasharray',
  'stroke-opacity',
  'fill',
  'fill-opacity',
  'visibility',
  'color',
]);

export type ComputedStyle = Readonly<Record<StyleProperty, string>>;

export const ROOT_STYLE: ComputedStyle = {
  stroke: 'none',
  'stroke-width': '1',
  'stroke-dasharray': 'none',
  'stroke-opacity': '1',
  fill: 'black',
  'fill-opacity': '1',
  opacity: '1',
  display: 'inline',
  visibility: 'visible',
  color: 'black',
};

interface Declaration {
  property: StyleProperty;
  value: string;
  important: boolean;
}

export interface StyleRule {
  selector: string;
  specificity: number;
  order: number;
  declarations: Declaration[];
}

export function parseDeclarations(text: string): Declaration[] {
  const out: Declaration[] = [];
  for (const part of text.split(';')) {
    const colon = part.indexOf(':');
    if (colon < 0) continue;
    const property = part.slice(0, colon).trim().toLowerCase();
    if (!PROPERTY_SET.has(property)) continue;
    let value = part.slice(colon + 1).trim();
    const important = /!\s*important\s*$/i.test(value);
    if (important) value = value.replace(/!\s*important\s*$/i, '').trim();
    out.push({ property: property as StyleProperty, value, important });
  }
  return out;
}

function specificityOf(selector: string): number {
  const bare = selector.replace(/\[[^\]]*\]/g, '[]').replace(/::?[\w-]+(\([^)]*\))?/g, '');
  const ids = (bare.match(/#[\w-]+/g) ?? []).length;
  const classes = (bare.match(/\.[\w-]+|\[\]/g) ?? []).length;
  const types = (bare.match(/(^|[\s>+~])[a-zA-Z][\w-]*/g) ?? []).length;
  return ids * 10000 + classes * 100 + types;
}

/** Style rules from one stylesheet's text. At-rules are skipped whole: nothing here imports or applies a media query. */
export function parseStyleSheet(css: string, firstOrder: number): StyleRule[] {
  const text = css.replace(/\/\*[\s\S]*?\*\//g, '');
  const rules: StyleRule[] = [];
  let order = firstOrder;
  let i = 0;
  while (i < text.length) {
    while (i < text.length && /\s/.test(text[i])) i++;
    if (i >= text.length) break;
    if (text[i] === '@') {
      const brace = text.indexOf('{', i);
      const semi = text.indexOf(';', i);
      if (brace < 0 || (semi >= 0 && semi < brace)) {
        i = semi < 0 ? text.length : semi + 1;
        continue;
      }
      let depth = 0;
      let j = brace;
      for (; j < text.length; j++) {
        if (text[j] === '{') depth++;
        else if (text[j] === '}' && --depth === 0) break;
      }
      i = j + 1;
      continue;
    }
    const open = text.indexOf('{', i);
    if (open < 0) break;
    const close = text.indexOf('}', open);
    if (close < 0) break;
    const declarations = parseDeclarations(text.slice(open + 1, close));
    if (declarations.length > 0) {
      for (const selector of text.slice(i, open).split(',')) {
        const s = selector.trim();
        if (s)
          rules.push({ selector: s, specificity: specificityOf(s), order: order++, declarations });
      }
    }
    i = close + 1;
  }
  return rules;
}

/** A selector the engine cannot parse matches nothing, as in a browser. */
function matchesSelector(element: Element, selector: string): boolean {
  try {
    return element.matches(selector);
  } catch {
    return false;
  }
}

interface Ranked {
  value: string;
  rank: number[];
}

/**
 * The style an element has: presentation attributes, then matching rules by
 * specificity and order, then inline `style`, with `!important` above all of
 * them; whatever it leaves unset comes from `parent` when the property inherits.
 */
export function computeStyle(
  element: Element,
  rules: readonly StyleRule[],
  parent: ComputedStyle
): ComputedStyle {
  const chosen = new Map<StyleProperty, Ranked>();
  const offer = (d: Declaration, tier: number, specificity: number, order: number) => {
    const rank = [d.important ? 1 : 0, tier, specificity, order];
    const held = chosen.get(d.property);
    if (!held || compareRank(rank, held.rank) >= 0)
      chosen.set(d.property, { value: d.value, rank });
  };
  for (const property of PROPERTIES) {
    const attribute = element.getAttribute(property);
    if (attribute !== null) offer({ property, value: attribute.trim(), important: false }, 0, 0, 0);
  }
  for (const rule of rules) {
    if (matchesSelector(element, rule.selector)) {
      for (const d of rule.declarations) offer(d, 1, rule.specificity, rule.order);
    }
  }
  const inline = element.getAttribute('style');
  if (inline) for (const d of parseDeclarations(inline)) offer(d, 2, 0, 0);

  const out: Record<string, string> = {};
  for (const property of PROPERTIES) {
    const set = chosen.get(property)?.value;
    if (set !== undefined && set !== 'inherit') out[property] = set;
    else if (set === 'inherit' || INHERITED.has(property)) out[property] = parent[property];
    else out[property] = ROOT_STYLE[property];
  }
  return out as ComputedStyle;
}

function compareRank(a: readonly number[], b: readonly number[]): number {
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return a[i] - b[i];
  return 0;
}
