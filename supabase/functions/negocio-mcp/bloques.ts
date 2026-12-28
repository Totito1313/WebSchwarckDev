// Los bloques visuales que comparten las propuestas, las páginas y la biblioteca (`editor::block` del
// escritorio): cómo se piden, cómo se guardan y cómo se leen.

import { ALIVE, crmId, list as rowsOf, str } from './comun.ts';
import type { Ctx, Row } from './comun.ts';

/** Los bloques de una propuesta (`BLOCK_KINDS` del escritorio): su clave, su título de siempre, si
 *  lleva texto o imagen propios, y los campos de cada elemento (`item_fields`). */
export const BLOCKS: Record<string, { kind: string; title: string; own?: string[]; items?: Record<string, string> }> = {
  introduccion: { kind: 'intro', title: 'Introducción', own: ['texto'] },
  contenido: { kind: 'text', title: 'Contenido', own: ['texto'] },
  cifras: { kind: 'numbers', title: 'Cifras clave', items: { valor: 'value', titulo: 'label', texto: 'note' } },
  objetivos: { kind: 'goals', title: 'Objetivos', items: { titulo: 'title', texto: 'text' } },
  alcance: { kind: 'scope', title: 'Qué incluye', items: { titulo: 'title', texto: 'text' } },
  calendario: { kind: 'timeline', title: 'Calendario', items: { cuando: 'when', titulo: 'title', texto: 'text' } },
  equipo: { kind: 'team', title: 'Quién lo hace', items: { nombre: 'name', cargo: 'role', texto: 'text' } },
  testimonios: { kind: 'testimonials', title: 'Lo que dicen', items: { texto: 'quote', nombre: 'name', cargo: 'role' } },
  trabajos: { kind: 'work', title: 'Trabajos anteriores', items: { titulo: 'title', texto: 'text', imagen: 'image' } },
  galeria: { kind: 'gallery', title: 'Galería', items: { imagen: 'image', pie: 'caption' } },
  imagen: { kind: 'image', title: '', own: ['imagen', 'pie'] },
  precio: { kind: 'pricing', title: 'Inversión' },
};
const BLOCK_KEY: Record<string, string> = { texto: 'body', imagen: 'image', pie: 'caption' };
const BLOCK_ITEM_PROPS: Row = {
  titulo: { type: 'string', description: 'El título del elemento; en cifras, lo que mide (máx. 200).' },
  texto: { type: 'string', description: 'El texto; en cifras, la nota de debajo, y en testimonios, la cita (máx. 2000).' },
  valor: { type: 'string', description: 'Cifras: el dato grande, como «30 días» (máx. 40).' },
  cuando: { type: 'string', description: 'Calendario: la fecha o el periodo, como «Semana 1» (máx. 60).' },
  nombre: { type: 'string', description: 'Equipo y testimonios: la persona (máx. 120).' },
  cargo: { type: 'string', description: 'Equipo y testimonios: su cargo (máx. 120).' },
  imagen: { type: 'string', description: 'Galería y trabajos: el id de una imagen ya subida (mira ver_archivos).' },
  pie: { type: 'string', description: 'Galería: el pie de foto (máx. 300).' },
};
export const BLOCK_PROPS: Row = {
  type: 'object',
  properties: {
    tipo: { type: 'string', enum: Object.keys(BLOCKS), description: 'introduccion y contenido llevan texto; imagen, una imagen; precio enseña las líneas y el total; los demás, elementos.' },
    titulo: { type: 'string', description: 'El título del bloque. Si no, el de siempre (máx. 160).' },
    texto: { type: 'string', description: 'Introducción y contenido: el texto (máx. 8000).' },
    imagen: { type: 'string', description: 'Imagen: el id de una imagen ya subida (mira ver_archivos).' },
    pie: { type: 'string', description: 'Imagen: el pie de foto (máx. 300).' },
    elementos: { type: 'array', minItems: 1, maxItems: 40, items: { type: 'object', properties: BLOCK_ITEM_PROPS, additionalProperties: false }, description: 'Lo de dentro, en orden.' },
  },
  required: ['tipo'],
  additionalProperties: false,
};
const FIELD_MAX: Row = { titulo: 200, texto: 2000, valor: 40, cuando: 60, nombre: 120, cargo: 120, pie: 300 };
/** Los que también van en una página (`RICH_BLOCKS`): los que llevan elementos. */
export const RICH = Object.values(BLOCKS).filter((b) => b.items).map((b) => b.kind);

export function bloques(ctx: Ctx) {
  const fail = ctx.fail;

  /** Un texto que tiene que caber entero: en unas condiciones no se corta sin avisar. */
  function whole(v: unknown, max: number, where: string): string {
    const t = str(v).trim();
    if (t.length > max) throw fail(`${where}: pasa de ${max} caracteres.`);
    return t;
  }

  /** Las imágenes de los bloques: el id de un archivo subido, o la ruta que ya llevaba el documento. */
  async function imageUri(v: unknown, known: Set<string>, where: string): Promise<string> {
    const key = str(v).trim();
    if (!key || known.has(key)) return key;
    const [f] = /^[\w-]{1,80}$/.test(key) ? await ctx.rest('crm_files', `?id=eq.${encodeURIComponent(key)}&${ALIVE}&select=id,bucket,path,mime`) : [];
    if (!f || f.bucket !== 'negocio') throw fail(`${where}: no hay ninguna imagen «${key.slice(0, 80)}». Súbela con subir_archivo y usa su id.`);
    if (!str(f.mime).startsWith('image/')) throw fail(`${where}: ese archivo no es una imagen.`);
    return `storage://negocio/${f.path}`;
  }

  /** Los bloques como los guarda el escritorio (`block` e `item`). */
  async function toBlocks(input: unknown, prev: Row[], pricing = true): Promise<Row[]> {
    if (!Array.isArray(input)) throw fail('Los bloques son una lista.');
    if (input.length > 40) throw fail('Van hasta 40 bloques.');
    const known = new Set<string>(prev.flatMap((b) => [str(b.image), ...rowsOf(b.items).map((it: Row) => str(it.image))]).filter(Boolean));
    const out: Row[] = [];
    for (const [i, raw] of input.entries()) {
      const b: Row = raw ?? {};
      const where = `Bloque ${i + 1}`;
      const def = Object.prototype.hasOwnProperty.call(BLOCKS, str(b.tipo)) ? BLOCKS[b.tipo] : null;
      if (!def) throw fail(`${where}: el tipo tiene que ser uno de: ${Object.keys(BLOCKS).join(', ')}.`);
      if (def.kind === 'pricing' && out.some((x) => x.kind === 'pricing')) throw fail(`${where}: solo va un bloque de precio.`);
      const extra = Object.keys(b).filter((k) => !['tipo', 'titulo', ...(def.own ?? []), ...(def.items ? ['elementos'] : [])].includes(k));
      if (extra.length) throw fail(`${where} (${b.tipo}): no lleva ${extra.join(', ')}.`);
      const block: Row = { id: crmId('blk'), kind: def.kind, title: b.titulo === undefined ? def.title : whole(b.titulo, 160, where) };
      for (const k of def.own ?? []) block[BLOCK_KEY[k]] = k === 'imagen' ? await imageUri(b[k], known, where) : whole(b[k], k === 'texto' ? 8000 : FIELD_MAX[k], where);
      if (def.items) {
        const items = b.elementos;
        if (!Array.isArray(items) || !items.length || items.length > 40) throw fail(`${where} (${b.tipo}): lleva de 1 a 40 elementos.`);
        block.items = [];
        for (const [j, rawItem] of items.entries()) {
          const it: Row = rawItem ?? {};
          const at = `${where}, elemento ${j + 1}`;
          const odd = Object.keys(it).filter((k) => !Object.prototype.hasOwnProperty.call(def.items, k));
          if (odd.length) throw fail(`${at} (${b.tipo}): no lleva ${odd.join(', ')}; lleva ${Object.keys(def.items).join(', ')}.`);
          const item: Row = { id: crmId('itm') };
          for (const [k, key] of Object.entries(def.items)) item[key] = k === 'imagen' ? await imageUri(it[k], known, at) : whole(it[k], FIELD_MAX[k], at);
          block.items.push(item);
        }
      }
      out.push(block);
    }
    // Sin él, la hoja no enseña las líneas ni el total.
    if (pricing && !out.some((x) => x.kind === 'pricing')) out.push({ id: crmId('blk'), kind: 'pricing', title: BLOCKS.precio.title });
    return out;
  }

  function toSections(input: unknown): Row[] {
    if (!Array.isArray(input)) throw fail('Las secciones son una lista.');
    if (input.length > 20) throw fail('Un documento lleva hasta 20 secciones.');
    return input.map((x: Row, i) => {
      const title = whole(x?.titulo, 160, `Sección ${i + 1}`);
      const body = whole(x?.texto, 8000, `Sección ${i + 1}`);
      if (!title || !body) throw fail(`Sección ${i + 1}: lleva titulo y texto.`);
      return { id: crmId('sec'), title, body };
    });
  }

  const blockView = (b: Row): Row => {
    const [tipo, def] = Object.entries(BLOCKS).find(([, x]) => x.kind === b.kind) ?? [str(b.kind), null];
    return {
      tipo, titulo: str(b.title),
      ...Object.fromEntries((def?.own ?? []).map((k) => [k, str(b[BLOCK_KEY[k]])])),
      ...(def?.items ? { elementos: rowsOf(b.items).map((it: Row) => Object.fromEntries(Object.entries(def.items!).map(([k, key]) => [k, str(it[key])]))) } : {}),
    };
  };

  return { whole, imageUri, toBlocks, toSections, blockView };
}
