#!/usr/bin/env node
/**
 * Writes the vector-import fixtures: one known crease pattern (the vendored
 * Flat-Folder kabuto, tests/fixtures/flat-folder/kabuto.fold) drawn as SVG and
 * as PDF in different ways, so the readers, the finder, the line meaning and the
 * clean-up can each be checked against the geometry they started from.
 *
 *   node scripts/cp-instructions/make-vector-fixtures.mjs
 *
 * Output goes to apps/web/src/cp-workspace/vector-import/__fixtures__/ and is
 * byte-for-byte the same on every run. The PDFs are written by hand (no library,
 * no network), so the script controls every operator a fixture exercises.
 */
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const outDir = resolve(root, 'apps/web/src/cp-workspace/vector-import/__fixtures__');
mkdirSync(outDir, { recursive: true });

const fold = JSON.parse(
  readFileSync(resolve(root, 'tests/fixtures/flat-folder/kabuto.fold'), 'utf8')
);
/** The crease pattern in the unit square, y down as drawn: `{ a, b, as }` with `as` one of M, V, B. */
const edges = fold.edges_vertices.map(([i, j], k) => ({
  a: fold.vertices_coords[i],
  b: fold.vertices_coords[j],
  as: fold.edges_assignment[k],
}));

const n = (x) => String(Math.round(x * 10000) / 10000);
const write = (name, text) => writeFileSync(resolve(outDir, name), text, 'latin1');

/* ------------------------------------------------------------------ SVG */

const PALETTE = { M: '#e00000', V: '#0000e0', B: '#000000' };

function svgBasic() {
  const at = (p) => [20 + p[0] * 360, 20 + p[1] * 360];
  const lines = edges.map((e) => {
    const [a, b] = [at(e.a), at(e.b)];
    return `  <line x1="${n(a[0])}" y1="${n(a[1])}" x2="${n(b[0])}" y2="${n(b[1])}" stroke="${PALETTE[e.as]}" stroke-width="${e.as === 'B' ? 2 : 1.2}"/>`;
  });
  return `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="120mm" height="120mm" viewBox="0 0 400 400" fill="none">
${lines.join('\n')}
</svg>
`;
}

/** Everything black: dash alone says which is mountain and which is valley. Tilted 20 degrees, with a style sheet, `use`, relative paths and hidden decoys. */
function svgStyled() {
  const size = 300;
  const at = (p) => [p[0] * size, p[1] * size];
  const mountains = edges
    .filter((e) => e.as === 'M')
    .map((e) => {
      const [a, b] = [at(e.a), at(e.b)];
      return `    <line class="m" x1="${n(a[0])}" y1="${n(a[1])}" x2="${n(b[0])}" y2="${n(b[1])}"/>`;
    });
  const valleyPath = edges
    .filter((e) => e.as === 'V')
    .map((e) => {
      const [a, b] = [at(e.a), at(e.b)];
      if (a[1] === b[1]) return `M${n(a[0])} ${n(a[1])}H${n(b[0])}`;
      if (a[0] === b[0]) return `M${n(a[0])} ${n(a[1])}V${n(b[1])}`;
      return `M${n(a[0])} ${n(a[1])}l${n(b[0] - a[0])} ${n(b[1] - a[1])}`;
    })
    .join('');
  const border = edges
    .filter((e) => e.as === 'B')
    .map((e) => {
      const [a, b] = [at(e.a), at(e.b)];
      return `      <line x1="${n(a[0] - 7)}" y1="${n(a[1] - 3)}" x2="${n(b[0] - 7)}" y2="${n(b[1] - 3)}"/>`;
    });
  return `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="520" height="440" viewBox="0 0 520 440">
  <style>
    line, path, polyline { stroke: #111; fill: none; stroke-width: 1; }
    .m { stroke-dasharray: 9 3 2 3; }
    .v { stroke-dasharray: 6 4; }
    #frame line { stroke-width: 2.4; stroke-dasharray: none; }
    .hidden { display: none; }
  </style>
  <defs>
    <g id="frame">
${border.join('\n')}
    </g>
    <line x1="0" y1="0" x2="300" y2="300" stroke="#f0f" stroke-width="3"/>
  </defs>
  <g class="hidden"><line x1="0" y1="0" x2="520" y2="440" stroke="#0a0"/></g>
  <line x1="5" y1="5" x2="500" y2="5" stroke="#0a0" style="visibility:hidden"/>
  <line x1="5" y1="9" x2="500" y2="9" stroke="#0a0" style="stroke-width:0"/>
  <g transform="translate(260 220) rotate(20) translate(-150 -150)">
${mountains.join('\n')}
    <path class="v" d="${valleyPath}"/>
    <use xlink:href="#frame" x="7" y="3"/>
  </g>
  <g stroke="#111">
    <line x1="12" y1="410" x2="52" y2="410" class="m"/>
    <line x1="12" y1="422" x2="52" y2="422" class="v"/>
    <polyline points="12,430 52,430 52,436"/>
  </g>
</svg>
`;
}

/** Every line is a thin filled shape: rotated rectangles for creases and the border, polygons for valleys. Page origin off to one side. */
function svgThinFills() {
  const size = 260;
  const at = (p) => [p[0] * size, p[1] * size];
  const t = 1;
  const shapes = edges.map((e) => {
    const [a, b] = [at(e.a), at(e.b)];
    const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const mid = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    const deg = (Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI;
    if (e.as === 'V') {
      const ux = (b[0] - a[0]) / len;
      const uy = (b[1] - a[1]) / len;
      const nx = (-uy * t) / 2;
      const ny = (ux * t) / 2;
      const pts = [
        [a[0] + nx, a[1] + ny],
        [b[0] + nx, b[1] + ny],
        [b[0] - nx, b[1] - ny],
        [a[0] - nx, a[1] - ny],
      ];
      return `    <path d="M${pts.map((p) => `${n(p[0])} ${n(p[1])}`).join('L')}Z" fill="${PALETTE.V}"/>`;
    }
    return `    <rect x="${n(-len / 2)}" y="${n(-t / 2)}" width="${n(len)}" height="${t}" transform="translate(${n(mid[0])} ${n(mid[1])}) rotate(${n(deg)})" fill="${PALETTE[e.as]}"/>`;
  });
  return `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="800" height="640" viewBox="-40 -30 400 320">
  <g transform="matrix(1 0 0 1 0 0)">
${shapes.join('\n')}
  </g>
</svg>
`;
}

function svgImageOnly() {
  const png =
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==';
  return `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="300" height="300" viewBox="0 0 300 300">
  <image href="data:image/png;base64,${png}" width="300" height="300"/>
</svg>
`;
}

write('kabuto-basic.svg', svgBasic());
write('kabuto-styled.svg', svgStyled());
write('kabuto-thin-fills.svg', svgThinFills());
write('image-only.svg', svgImageOnly());

/* ------------------------------------------------------------------ PDF */

class PdfBuilder {
  objects = [];
  reserve() {
    this.objects.push(null);
    return this.objects.length;
  }
  set(id, body) {
    this.objects[id - 1] = body;
  }
  add(body) {
    const id = this.reserve();
    this.set(id, body);
    return id;
  }
  stream(dict, data) {
    return this.add(`<< ${dict} /Length ${data.length} >>\nstream\n${data}\nendstream`);
  }
  serialize(rootId, trailerExtra = '') {
    let out = '%PDF-1.5\n';
    const offsets = [];
    this.objects.forEach((body, i) => {
      offsets.push(out.length);
      out += `${i + 1} 0 obj\n${body}\nendobj\n`;
    });
    const xref = out.length;
    out += `xref\n0 ${this.objects.length + 1}\n0000000000 65535 f \n`;
    for (const o of offsets) out += `${String(o).padStart(10, '0')} 00000 n \n`;
    out += `trailer\n<< /Size ${this.objects.length + 1} /Root ${rootId} 0 R ${trailerExtra} >>\nstartxref\n${xref}\n%%EOF\n`;
    return out;
  }
}

/** A whole document: `pages` are `{ width, height, content, rotate?, xobjects? }` and `xobjects` maps a name to an object id. */
function pdfDocument(build) {
  const b = new PdfBuilder();
  const catalog = b.reserve();
  const pagesId = b.reserve();
  const font = b.add('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>');
  const pages = build(b);
  const kids = pages.map((p) => {
    const content = b.stream('', p.content);
    const xobjects = Object.entries(p.xobjects ?? {})
      .map(([name, id]) => `/${name} ${id} 0 R`)
      .join(' ');
    return b.add(
      `<< /Type /Page /Parent ${pagesId} 0 R /MediaBox [0 0 ${p.width} ${p.height}] ${p.rotate ? `/Rotate ${p.rotate} ` : ''}/Contents ${content} 0 R /Resources << /Font << /F1 ${font} 0 R >> /XObject << ${xobjects} >> >> >>`
    );
  });
  b.set(catalog, `<< /Type /Catalog /Pages ${pagesId} 0 R >>`);
  b.set(
    pagesId,
    `<< /Type /Pages /Kids [${kids.map((k) => `${k} 0 R`).join(' ')}] /Count ${kids.length} >>`
  );
  return b.serialize(catalog);
}

const text = (x, y, size, s) => `BT /F1 ${size} Tf ${x} ${y} Td (${s}) Tj ET\n`;

/**
 * The crease pattern as content in y-down coordinates: `at` maps a unit-square
 * point to page space, `style` says how each assignment is stroked.
 */
function strokedPattern(at, style) {
  let out = '';
  for (const as of ['B', 'V', 'M']) {
    out += style[as];
    for (const e of edges.filter((e) => e.as === as)) {
      const [a, b] = [at(e.a), at(e.b)];
      out += `${n(a[0])} ${n(a[1])} m ${n(b[0])} ${n(b[1])} l S\n`;
    }
  }
  return out;
}

/** Wraps y-down drawing for a page `height` high. */
const yDown = (height, body) => `q 1 0 0 -1 0 ${height} cm\n${body}Q\n`;

const RGB_STYLE = {
  B: '0 0 0 RG 2 w [] 0 d\n',
  V: '0 0 1 RG 1.2 w [] 0 d\n',
  M: '1 0 0 RG 1.2 w [] 0 d\n',
};

const CMYK_DASH_STYLE = {
  B: '0 G 2 w [] 0 d\n',
  V: '1 1 0 0 K 1.2 w [5 3] 0 d\n',
  M: '0 1 1 0 K 1.2 w [6 2 1 2] 0 d\n',
};

function pdfRgb() {
  return pdfDocument(() => [
    {
      width: 612,
      height: 792,
      content:
        text(80, 700, 18, 'Kabuto') +
        yDown(
          792,
          strokedPattern((p) => [90 + p[0] * 400, 150 + p[1] * 400], RGB_STYLE)
        ) +
        '0.5 G 0.5 w 72 40 m 540 40 l S\n',
    },
  ]);
}

/** A form object carrying the pattern with its own matrix, CMYK and grey colours, dashes, and the page turned a quarter. */
function pdfFormCmykRotated() {
  return pdfDocument((b) => {
    const form = b.stream(
      '/Type /XObject /Subtype /Form /BBox [0 0 400 400] /Matrix [0.8 0 0 0.8 40 60]',
      strokedPattern((p) => [p[0] * 400, p[1] * 400], CMYK_DASH_STYLE)
    );
    return [
      {
        width: 595,
        height: 420,
        rotate: 90,
        content: 'q 1 0 0 -1 0 420 cm\n/Fm1 Do\nQ\n',
        xobjects: { Fm1: form },
      },
    ];
  });
}

/** Every line is a filled rectangle, laid by a rotation matrix. */
function pdfThinFills() {
  const size = 380;
  const fills = { B: '0 g', V: '0 0 1 rg', M: '1 0 0 rg' };
  let body = '';
  for (const e of edges) {
    const a = [60 + e.a[0] * size, 60 + e.a[1] * size];
    const b = [60 + e.b[0] * size, 60 + e.b[1] * size];
    const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const ux = (b[0] - a[0]) / len;
    const uy = (b[1] - a[1]) / len;
    body += `q ${fills[e.as]} ${n(ux)} ${n(uy)} ${n(-uy)} ${n(ux)} ${n(a[0])} ${n(a[1])} cm 0 -0.4 ${n(len)} 0.8 re f Q\n`;
  }
  return pdfDocument(() => [{ width: 520, height: 520, content: yDown(520, body) }]);
}

/** A title page with rules, the crease pattern on a page of its own, then a scan. */
function pdfMultipage() {
  return pdfDocument((b) => {
    const gray =
      Array.from({ length: 64 }, (_, i) => ((i * 37) % 256).toString(16).padStart(2, '0')).join(
        ''
      ) + '>';
    const image = b.stream(
      '/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode',
      gray
    );
    return [
      {
        width: 595,
        height: 842,
        content:
          text(72, 760, 24, 'Kabuto') +
          text(72, 730, 12, 'Diagrams') +
          '0 G 1 w 72 720 m 523 720 l S 72 80 m 523 80 l S\n',
      },
      {
        width: 595,
        height: 842,
        content:
          text(72, 790, 14, 'Crease pattern') +
          yDown(
            842,
            strokedPattern((p) => [150 + p[0] * 300, 220 + p[1] * 300], RGB_STYLE)
          ),
      },
      {
        width: 595,
        height: 842,
        content: 'q 595 0 0 842 0 0 cm /Im1 Do Q\n',
        xobjects: { Im1: image },
      },
    ];
  });
}

function pdfTwoPatterns() {
  const small = strokedPattern((p) => [330 + p[0] * 150, 90 + p[1] * 150], RGB_STYLE);
  const big = strokedPattern((p) => [40 + p[0] * 260, 90 + p[1] * 260], RGB_STYLE);
  return pdfDocument(() => [{ width: 520, height: 420, content: yDown(420, big + small) }]);
}

function pdfNoPattern() {
  return pdfDocument(() => [
    {
      width: 612,
      height: 792,
      content:
        text(72, 720, 20, 'Meeting notes') +
        '0 G 1 w 72 700 m 540 700 l S 72 120 m 540 120 l S\n' +
        '150 400 m 150 450 250 450 250 400 c 250 350 150 350 150 400 c S\n' +
        '72 200 200 120 re S\nn\n',
    },
  ]);
}

function pdfScan() {
  return pdfDocument((b) => {
    const gray =
      Array.from({ length: 256 }, (_, i) => ((i * 53) % 256).toString(16).padStart(2, '0')).join(
        ''
      ) + '>';
    const image = b.stream(
      '/Type /XObject /Subtype /Image /Width 16 /Height 16 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode',
      gray
    );
    return [
      {
        width: 612,
        height: 792,
        content: 'q 612 0 0 792 0 0 cm /Im1 Do Q\n0 G 1 w 30 30 552 732 re S\n',
        xobjects: { Im1: image },
      },
    ];
  });
}

/**
 * A PDF that asks for a password (standard security handler, revision 2, user
 * password "secret"). Only the entries a reader checks the password against are
 * real; the file has no encrypted content, since reading stops at the password.
 */
function pdfEncrypted() {
  const md5 = (buf) => createHash('md5').update(buf).digest();
  const rc4 = (key, data) => {
    const s = Array.from({ length: 256 }, (_, i) => i);
    let j = 0;
    for (let i = 0; i < 256; i++) {
      j = (j + s[i] + key[i % key.length]) & 255;
      [s[i], s[j]] = [s[j], s[i]];
    }
    let i = 0;
    j = 0;
    return Buffer.from(
      data.map((byte) => {
        i = (i + 1) & 255;
        j = (j + s[i]) & 255;
        [s[i], s[j]] = [s[j], s[i]];
        return byte ^ s[(s[i] + s[j]) & 255];
      })
    );
  };
  const pad = Buffer.from(
    '28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A',
    'hex'
  );
  const padded = (password) =>
    Buffer.concat([Buffer.from(password, 'latin1'), pad]).subarray(0, 32);
  const o = rc4(md5(padded('owner')).subarray(0, 5), [...padded('secret')]);
  const id = md5(Buffer.from('ori-studio-vector-fixture'));
  const permissions = -4;
  const p32 = Buffer.alloc(4);
  p32.writeInt32LE(permissions);
  const key = md5(Buffer.concat([padded('secret'), o, p32, id])).subarray(0, 5);
  const u = rc4(key, [...pad]);
  const hex = (buf) => `<${buf.toString('hex')}>`;
  const b = new PdfBuilder();
  const catalog = b.reserve();
  const pagesId = b.reserve();
  const page = b.add(`<< /Type /Page /Parent ${pagesId} 0 R /MediaBox [0 0 200 200] >>`);
  b.set(catalog, `<< /Type /Catalog /Pages ${pagesId} 0 R >>`);
  b.set(pagesId, `<< /Type /Pages /Kids [${page} 0 R] /Count 1 >>`);
  const encrypt = b.add(
    `<< /Filter /Standard /V 1 /R 2 /O ${hex(o)} /U ${hex(u)} /P ${permissions} >>`
  );
  return b.serialize(catalog, `/Encrypt ${encrypt} 0 R /ID [${hex(id)} ${hex(id)}]`);
}

write('kabuto-rgb.pdf', pdfRgb());
write('kabuto-form-cmyk-rotated.pdf', pdfFormCmykRotated());
write('kabuto-thin-fills.pdf', pdfThinFills());
write('multipage.pdf', pdfMultipage());
write('two-patterns.pdf', pdfTwoPatterns());
write('no-pattern.pdf', pdfNoPattern());
write('scan.pdf', pdfScan());
write('encrypted.pdf', pdfEncrypted());
console.log(`fixtures written to ${outDir}`);
