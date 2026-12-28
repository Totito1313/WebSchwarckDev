// Páginas por el conector: notas, guías, briefs y actas, en Markdown.
//
// Por dentro una página son bloques (`schwarck-core/src/pages.rs`). Aquí se leen y se escriben como
// Markdown con las mismas equivalencias que el escritorio al importar (`md_to_blocks`), más los
// desplegables. Lo que no cabe en Markdown (imágenes subidas, PDF, vídeos, enlaces a fichas,
// índices) sale como una línea `{{bloque:…}}`: si esa línea se devuelve tal cual, el bloque se queda
// como estaba; si falta, no se guarda salvo que se diga que se quita.
// Cambiar el contenido entero pide la versión que se leyó, para no pisar lo que el dueño escribió
// entretanto.

import { crmId, has, json, list, norm, nowIso, reply, store, str, text } from './comun.ts';
import { BLOCKS, BLOCK_PROPS, RICH, bloques } from './bloques.ts';
import type { Conn, Ctx, Row, Tool } from './comun.ts';
import { projectCode, taskKey } from './trabajo.ts';
import type { Work } from './trabajo.ts';

// ── Markdown → bloques ──

const block = (kind: string, body = '', extra: Row = {}): Row => ({ id: crmId('blk'), kind, text: body, checked: false, ...extra });
const isWeb = (u: string) => /^https?:\/\//i.test(u.trim());
/** El emoji de los destacados, por su código (el código fuente no lleva emojis). */
const CALLOUT = '\u{1F4A1}';
const EMOJI_START = /^(\p{Extended_Pictographic}\uFE0F?)\s+([\s\S]*)$/u;
const cells = (line: string) => line.trim().replace(/^\|/, '').replace(/\|$/, '').split(/(?<!\\)\|/).map((c) => c.trim().replace(/\\\|/g, '|'));
/** Dónde va un bloque nuevo de `bloques`: el primero es `{{nuevo:1}}`. */
const FRESH = /^\s*\{\{nuevo:(\d{1,2})\}\}\s*$/;
const KEEP = /^\s*\{\{bloque:([A-Za-z0-9_-]+)[^}]*\}\}\s*$/;

/** Un título sin los `#` que algunos ponen también al final. */
function headingText(v: string): string {
  let end = v.length;
  while (end && v[end - 1] === '#') end -= 1;
  return v.slice(0, end).trim();
}

/** `keep` da los bloques que se nombran con `{{bloque:…}}`. */
export function mdToBlocks(md: string, keep: (id: string) => Row | null = () => null, fresh: (n: number) => Row | null = () => null): Row[] {
  const lines = md.replace(/\r\n?/g, '\n').split('\n');
  const out: Row[] = [];
  let para: string[] = [];
  const flush = () => {
    const t = para.join('\n').trim();
    if (t) out.push(block('p', t));
    para = [];
  };
  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i].trimEnd();
    let m: RegExpExecArray | null;
    if ((m = /^\s*(```|~~~)/.exec(line))) {
      flush();
      const code: string[] = [];
      for (i += 1; i < lines.length && !lines[i].trimStart().startsWith(m[1]); i += 1) code.push(lines[i]);
      out.push(block('code', code.join('\n')));
    } else if (!line.trim()) {
      flush();
    } else if ((m = KEEP.exec(line))) {
      flush();
      const b = keep(m[1]);
      if (b) out.push(b);
    } else if ((m = FRESH.exec(line))) {
      flush();
      const b = fresh(Number(m[1]));
      if (b) out.push(b);
    } else if ((m = /^(#{1,6})(\s.*)?$/.exec(line))) {
      flush();
      out.push(block(m[1].length === 1 ? 'h1' : m[1].length === 2 ? 'h2' : 'h3', headingText((m[2] ?? '').trim())));
    } else if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      flush();
      out.push(block('divider'));
    } else if ((m = /^\s*[-*+]\s+\[([ xX])\](?:\s+(.*))?$/.exec(line))) {
      flush();
      out.push(block('todo', (m[2] ?? '').trim(), { checked: m[1] !== ' ' }));
    } else if ((m = /^\s*[-*+](?:\s+(.*))?$/.exec(line))) {
      flush();
      out.push(block('bullet', (m[1] ?? '').trim()));
    } else if ((m = /^\s*\d+[.)](?:\s+(.*))?$/.exec(line))) {
      flush();
      out.push(block('number', (m[1] ?? '').trim()));
    } else if (/^\s*>/.test(line)) {
      flush();
      const quote: string[] = [];
      for (; i < lines.length && /^\s*>/.test(lines[i]); i += 1) quote.push(lines[i].trimStart().slice(1).replace(/^ /, ''));
      i -= 1;
      const t = quote.join('\n').trim();
      const callout = EMOJI_START.exec(t);
      out.push(callout ? block('callout', callout[2], { emoji: callout[1] }) : block('quote', t));
    } else if (/^\s*<details>\s*$/i.test(line)) {
      flush();
      const inner: string[] = [];
      for (i += 1; i < lines.length && !/^\s*<\/details>\s*$/i.test(lines[i]); i += 1) inner.push(lines[i]);
      const s = /^\s*<summary>([\s\S]*?)<\/summary>\s*/i.exec(inner.join('\n'));
      out.push(block('toggle', (s?.[1] ?? '').trim(), { body: inner.join('\n').slice(s?.[0].length ?? 0).trim() }));
    } else if ((m = /^\s*!\[([^\]]*)\]\(\s*<?([^\s>)]+)[^)]*\)\s*$/.exec(line))) {
      flush();
      // Una imagen con ruta relativa no se puede ver aquí: queda su nombre.
      out.push(isWeb(m[2]) ? block('image', m[1], { url: m[2] }) : block('p', m[1] ? `Imagen: ${m[1]}` : 'Imagen'));
    } else if (/^\s*\|.*\|\s*$/.test(line) && /^\s*\|?\s*:?-{2,}/.test(lines[i + 1] ?? '')) {
      flush();
      const rows = [cells(line)];
      for (i += 2; i < lines.length && /^\s*\|.*\|\s*$/.test(lines[i]); i += 1) rows.push(cells(lines[i]));
      i -= 1;
      const width = Math.max(...rows.map((r) => r.length));
      out.push(block('table', '', { rows: rows.map((r) => [...r, ...Array(width - r.length).fill('')]), header: true }));
    } else {
      para.push(line);
    }
  }
  flush();
  return out;
}

// ── Bloques → Markdown ──

const KIND_NAME: Row = { image: 'imagen', file: 'PDF', video: 'vídeo', bookmark: 'enlace web', link: 'enlace', subpage: 'subpágina', toc: 'índice', table: 'tabla sin cabecera', ...Object.fromEntries(Object.entries(BLOCKS).filter(([, b]) => RICH.includes(b.kind)).map(([k, b]) => [b.kind, k])) };
/** Lo que Markdown no puede llevar sin perderse: va como `{{bloque:…}}`. */
const isKept = (b: Row) => !['p', 'h1', 'h2', 'h3', 'bullet', 'number', 'todo', 'quote', 'callout', 'code', 'divider', 'toggle', 'table'].includes(b.kind || 'p') || (b.kind === 'table' && b.header === false) || (b.kind === 'table' && !list(b.rows).length);

function tableMd(rows: unknown[]): string {
  const line = (r: unknown) => `| ${list(r).map((c) => String(c ?? '').replace(/\|/g, '\\|').replace(/\n/g, ' ')).join(' | ')} |`;
  return [line(rows[0]), `| ${list(rows[0]).map(() => '---').join(' | ')} |`, ...rows.slice(1).map(line)].join('\n');
}
export function blocksToMd(blocks: Row[], about: (b: Row) => string = () => ''): string {
  const out: string[] = [];
  let n = 0;
  for (const b of blocks) {
    const kind = b.kind || 'p';
    const t = str(b.text);
    n = kind === 'number' ? n + 1 : 0;
    if (isKept(b)) {
      out.push(`{{bloque:${b.id} ${[KIND_NAME[kind] ?? kind, about(b) || t].filter(Boolean).join(' · ').replace(/[{}\n]/g, ' ')}}}`, '');
      continue;
    }
    if (kind === 'h1' || kind === 'h2' || kind === 'h3') out.push(`${'#'.repeat(Number(kind[1]))} ${t}`, '');
    else if (kind === 'bullet') out.push(`- ${t}`);
    else if (kind === 'number') out.push(`${n}. ${t}`);
    else if (kind === 'todo') out.push(`- [${b.checked === true ? 'x' : ' '}] ${t}`);
    else if (kind === 'quote') out.push(`> ${t.split('\n').join('\n> ')}`, '');
    else if (kind === 'callout') out.push(`> ${str(b.emoji) || CALLOUT} ${t.split('\n').join('\n> ')}`, '');
    else if (kind === 'code') {
      const fence = t.includes('```') ? '~~~' : '```';
      out.push(fence, t, fence, '');
    } else if (kind === 'divider') out.push('---', '');
    else if (kind === 'toggle') out.push('<details>', `<summary>${t}</summary>`, '', str(b.body), '', '</details>', '');
    else if (kind === 'table') out.push(tableMd(list(b.rows)), '');
    else out.push(t, '');
  }
  return out.join('\n').replace(/\n{3,}/g, '\n\n').trim();
}

/** Los bloques nuevos conservan el id (y lo que lleven) de los de antes que no cambiaron. */
export function reuse(next: Row[], before: Row[]): Row[] {
  const kept = new Set(next.filter((b) => before.includes(b)).map((b) => b.id));
  const pool = before.filter((b) => !kept.has(b.id));
  return next.map((b) => {
    if (before.includes(b)) return b;
    const i = pool.findIndex((o) => (o.kind || 'p') === b.kind && str(o.text) === b.text && (b.kind !== 'toggle' || str(o.body) === b.body) && (b.kind !== 'table' || JSON.stringify(o.rows) === JSON.stringify(b.rows)));
    if (i < 0) return b;
    const [old] = pool.splice(i, 1);
    return { ...old, ...(b.kind === 'todo' ? { checked: b.checked } : {}), ...(b.kind === 'callout' && old.emoji ? { emoji: b.emoji } : {}) };
  });
}

// ── Plantillas (`template_blocks` del escritorio) ──

const TEMPLATES: Record<string, { icon: string; blocks: () => Row[] }> = {
  reunion: { icon: '\u{1F91D}', blocks: () => [block('callout', 'Fecha, lugar y objetivo de la reunión.', { emoji: '\u{1F4C5}' }), ...mdToBlocks('## Asistentes\n-\n## Temas\n-\n## Acuerdos\n- [ ]\n## Próximos pasos\n- [ ] Crear las tareas: escribe su clave (CF-12) para enlazarlas')] },
  brief: { icon: '\u{1F3AF}', blocks: () => [block('callout', 'En una frase: qué vamos a hacer y para quién.', { emoji: '\u{1F3AF}' }), ...mdToBlocks('## Objetivos\n1.\n## Público\n## Qué incluye\n-\n## Qué no incluye\n-\n## Fechas clave\n-\n## Enlaces\nTareas, documentos o páginas: escribe su clave, su número o [[su título]].')] },
  guia: { icon: '\u{1F4DA}', blocks: () => mdToBlocks('Para qué sirve esta guía y cuándo usarla.\n## Pasos\n1.\n## Herramientas\n-\n## Preguntas frecuentes\n###') },
  lanzamiento: { icon: '\u{1F680}', blocks: () => mdToBlocks('## Antes\n- [ ] Textos y capturas listos\n- [ ] Pruebas en teléfonos reales\n- [ ] Ficha de la tienda revisada\n## El día\n- [ ] Publicar\n- [ ] Anunciarlo en redes\n## Después\n- [ ] Responder reseñas y mensajes\n- [ ] Medir resultados') },
  contenido: { icon: '\u{1F4E3}', blocks: () => [block('callout', 'Marca, formato y objetivo (atraer, enseñar, vender o cuidar a la comunidad).', { emoji: '\u{1F4E3}' }), ...mdToBlocks('## Gancho\n## Guion\n1.\n## Copy\n## Llamada a la acción')] },
  retro: { icon: '\u{1F501}', blocks: () => mdToBlocks('## Qué salió bien\n-\n## Qué mejorar\n-\n## Qué haremos distinto\n- [ ]') },
};

/** Los `[[título viejo]]` de un texto, con el título nuevo (`rename_refs_in`); igual si no hay ninguno. */
export function renameRefs(body: string, from: string, to: string): string {
  const old = norm(from);
  if (!old || !to.trim() || old === norm(to)) return body;
  return body.replace(/\[\[([^\]\n]+)\]\]/g, (all, t) => (norm(t) === old ? `[[${to.trim()}]]` : all));
}

// ── Las herramientas ──

const PAGE_REF = { type: 'string', description: 'La página: su id o su título.' };
const MD = 'Markdown: #, ##, ###, listas, 1., - [ ] pendientes, > citas, tablas, ``` código, --- y <details> desplegables. Dentro del texto se puede nombrar una tarea (WEB-12), un documento (FAC-2026-0001) u otra [[página]].';
const PLACE_PROPS: Row = {
  madre: { type: 'string', description: 'La página de la que cuelga: su id o su título. Vacío, ninguna.' },
  proyecto: { type: 'string', description: 'El proyecto al que pertenece: su clave, su nombre o su id.' },
  cliente: { type: 'string', description: 'El cliente al que pertenece: su id, su correo o su nombre.' },
  espacio: { type: 'string', description: 'Su espacio: clave, nombre o id. Si no, el de su proyecto o el de su madre.' },
};

/** Los bloques que no salen de Markdown: los visuales de las propuestas y tres propios de las páginas. */
const PAGE_KINDS: Row = { video: 'video', enlace_web: 'bookmark', indice: 'toc' };
const PAGE_BLOCK: Row = {
  type: 'object',
  properties: {
    ...Object.fromEntries(Object.entries(BLOCK_PROPS.properties).filter(([k]) => !['imagen', 'pie'].includes(k))),
    tipo: { type: 'string', enum: [...Object.keys(BLOCKS).filter((k) => RICH.includes(BLOCKS[k].kind)), ...Object.keys(PAGE_KINDS)], description: 'Los visuales llevan elementos; video y enlace_web, enlace; indice, nada.' },
    texto: { type: 'string', description: 'video y enlace_web: su pie o su título (máx. 300).' },
    enlace: { type: 'string', description: 'video (YouTube, Vimeo o Loom) y enlace_web: https://…' },
    bloque: { type: 'string', description: 'Al editar: el id del bloque que sustituye, sin moverlo de sitio.' },
  },
  required: ['tipo'],
  additionalProperties: false,
};
const LOOK_PROPS: Row = {
  icono: { type: 'string', description: 'Un emoji. Vacío lo quita.' },
  resumen: { type: 'string', description: 'De qué va, en una línea (máx. 500).' },
  portada: { type: 'string', description: 'El color de su portada, #rrggbb. Vacío la quita.' },
  favorita: { type: 'boolean' },
  fijada: { type: 'boolean', description: 'Fijada en el Inicio de la app.' },
  bloques: { type: 'array', maxItems: 40, items: PAGE_BLOCK, description: 'Bloques que Markdown no lleva: cifras, galería, calendario… Cada uno va donde el texto diga {{nuevo:1}}, {{nuevo:2}}… (por su orden aquí); los que no se nombren, al final.' },
};

export const PAGINAS_TOOLS: Tool[] = [
  { name: 'ver_paginas', scopes: ['paginas:leer'], annotations: { readOnlyHint: true }, description: 'Las páginas del estudio (notas, guías, briefs, actas), en árbol. Se buscan por su título o su texto y se filtran por proyecto o cliente.', inputSchema: { type: 'object', properties: { buscar: { type: 'string' }, proyecto: { type: 'string' }, cliente: { type: 'string' } }, additionalProperties: false } },
  { name: 'ver_pagina', scopes: ['paginas:leer'], annotations: { readOnlyHint: true }, description: 'Una página entera en Markdown, con su versión (hace falta para cambiarla), sus subpáginas y sus archivos. Las líneas {{bloque:…}} son imágenes, PDF, vídeos, enlaces o bloques visuales (lo de dentro, en bloques_visuales): déjalas tal cual para conservarlos.', inputSchema: { type: 'object', properties: { pagina: PAGE_REF }, required: ['pagina'], additionalProperties: false } },
  {
    name: 'crear_pagina',
    scopes: ['paginas:escribir'],
    description: 'Crea una página con su contenido en Markdown o desde una plantilla. Puede colgar de otra y pertenecer a un proyecto o a un cliente. No repite una con el mismo título en el mismo sitio.',
    inputSchema: { type: 'object', properties: { titulo: { type: 'string', description: 'Máx. 200. Si falta, el primer «# título» del contenido.' }, contenido: { type: 'string', description: MD }, plantilla: { type: 'string', enum: Object.keys(TEMPLATES), description: 'Con qué empieza, si no hay contenido.' }, ...LOOK_PROPS, ...PLACE_PROPS }, additionalProperties: false },
  },
  {
    name: 'editar_pagina',
    scopes: ['paginas:escribir'],
    description: 'Cambia una página: solo lo que mandes. «anadir» escribe al final; «contenido» sustituye todo el texto y pide la «version» que diste al leerla con ver_pagina. Al cambiar su título se corrigen los [[enlaces]] que la nombran.',
    inputSchema: {
      type: 'object',
      properties: {
        pagina: PAGE_REF,
        cambios: {
          type: 'object',
          properties: {
            titulo: { type: 'string' }, contenido: { type: 'string', description: `El texto completo. ${MD}` }, version: { type: 'string', description: 'La «version» que dio ver_pagina. Obligatoria con contenido.' }, anadir: { type: 'string', description: 'Markdown para añadir al final.' },
            quitar_bloques: { type: 'boolean', description: 'true si el contenido nuevo quita a propósito imágenes, archivos o enlaces que tenía.' }, ...LOOK_PROPS, ...PLACE_PROPS,
          },
          additionalProperties: false,
        },
      },
      required: ['pagina', 'cambios'],
      additionalProperties: false,
    },
  },
];

export const PAGINAS_SCOPE_TEXT: Record<string, string> = { 'paginas:leer': 'ver las páginas', 'paginas:escribir': 'cambiar las páginas' };

const pageTitle = (p: Row) => str(p.title).trim() || 'Sin título';
/** Lo que cabe en la fila de una página (la base admite 200.000 bytes). */
const MAX_PAGE_BYTES = 190_000;
const TOO_LONG = 'La página es demasiado larga: divídela en subpáginas.';

export function paginas(ctx: Ctx) {
  const fail = ctx.fail;
  const { load, loadDocs, loadSpaces, push, upsert, remove, find, findSpace, changes, origin } = store(ctx);

  const { toBlocks, blockView } = bloques(ctx);

  /** Los bloques nuevos, como los guarda la página, y a cuál sustituye cada uno. */
  async function freshBlocks(input: unknown, before: Row[]): Promise<{ b: Row; at: string }[]> {
    if (input === undefined) return [];
    if (!Array.isArray(input) || input.length > 40) throw fail('Los bloques son una lista de hasta 40.');
    const known = before.flatMap((b) => list(b.items).map((it) => ({ image: it.image })));
    const out: { b: Row; at: string }[] = [];
    for (const [i, raw] of input.entries()) {
      const { bloque: at = '', ...x }: Row = raw ?? {};
      if (at && !before.some((b) => b.id === at)) throw fail(`Bloque ${i + 1}: la página no tiene ningún bloque «${at}».`);
      let b: Row;
      if (has(PAGE_KINDS, String(x.tipo))) {
        const odd = Object.keys(x).filter((k) => !(x.tipo === 'indice' ? ['tipo'] : ['tipo', 'texto', 'enlace']).includes(k));
        if (odd.length) throw fail(`Bloque ${i + 1} (${x.tipo}): no lleva ${odd.join(', ')}.`);
        if (x.tipo !== 'indice' && !isWeb(str(x.enlace))) throw fail(`Bloque ${i + 1} (${x.tipo}): le falta su enlace https://…`);
        b = block(PAGE_KINDS[x.tipo], text(x.texto, 300), x.tipo === 'indice' ? {} : { url: str(x.enlace).trim() });
      } else {
        if (!RICH.includes(BLOCKS[String(x.tipo)]?.kind)) throw fail(`Bloque ${i + 1}: el tipo tiene que ser uno de: ${PAGE_BLOCK.properties.tipo.enum.join(', ')}.`);
        const [made] = await toBlocks([x], known, false).catch((e: Error) => {
          throw fail(e.message.replace(/^Bloque 1/, `Bloque ${i + 1}`));
        });
        b = { ...made, text: '', checked: false };
      }
      out.push({ b: at ? { ...b, id: at } : b, at });
    }
    return out;
  }
  function look(c: Row, page: Row): Row {
    const out: Row = { ...page };
    if (has(c, 'icono')) {
      out.icon = text(c.icono, 16);
      if (out.icon && !/\p{Extended_Pictographic}|\p{Regional_Indicator}/u.test(out.icon)) throw fail('El icono de una página es un emoji.');
    }
    if (has(c, 'resumen')) out.summary = text(c.resumen, 500);
    if (has(c, 'portada')) {
      if (c.portada && !/^#[0-9a-fA-F]{6}$/.test(String(c.portada))) throw fail('La portada va como #0071bc.');
      out.cover = c.portada ? { color: String(c.portada).toLowerCase() } : null;
    }
    if (has(c, 'favorita')) out.favorite = c.favorita === true;
    if (has(c, 'fijada')) out.pinnedHome = c.fijada === true;
    return out;
  }

  const familyOf = (pages: Row[], p: Row): Row[] => {
    const out = [p];
    for (let i = 0; i < out.length; i += 1) for (const x of pages) if (x.parentId === out[i].id && !out.some((y) => y.id === x.id)) out.push(x);
    return out;
  };
  const findProject = (projects: Row[], key: unknown) => projects.find((p) => projectCode(p) === String(key ?? '').trim().toUpperCase()) ?? find(projects, key, 'proyecto', ['name']);

  /** Dónde va: la madre, el proyecto, el cliente y el espacio (los de la madre, si no se dicen). */
  async function place(c: Row, page: Row, pages: Row[], isNew: boolean): Promise<Row> {
    const out: Row = { ...page };
    if (has(c, 'madre')) {
      const parent = c.madre ? find(pages, c.madre, 'página', ['title']) : null;
      if (parent && familyOf(pages, page).some((x) => x.id === parent.id)) throw fail('Una página no puede colgar de sí misma ni de una de sus subpáginas.');
      out.parentId = parent?.id ?? '';
      if (parent && isNew) {
        out.projectId = str(parent.projectId);
        out.customerId = str(parent.customerId);
        if (parent.spaceId) out.spaceId = parent.spaceId;
      }
    }
    if (has(c, 'proyecto')) {
      const p = c.proyecto ? findProject(await load('crm_projects'), c.proyecto) : null;
      out.projectId = p?.id ?? '';
      if (p?.spaceId) out.spaceId = p.spaceId;
    }
    if (has(c, 'cliente')) out.customerId = c.cliente ? find(await load('crm_customers'), c.cliente, 'cliente').id : '';
    if (has(c, 'espacio')) {
      if (c.espacio) out.spaceId = findSpace(await loadSpaces(), c.espacio).id;
      else delete out.spaceId;
    }
    return out;
  }
  function checkSize(page: Row) {
    if (new TextEncoder().encode(JSON.stringify(page)).length > MAX_PAGE_BYTES) throw fail(TOO_LONG);
  }
  const aLine = (p: Row) => `${pageTitle(p)}${p.favorite ? ' (favorita)' : ''} · cambiada ${str(p.updatedAt).slice(0, 10) || 'sin fecha'} · id ${p.id}`;

  async function run(name: string, args: Row, conn: Conn): Promise<Row | null> {
    if (!PAGINAS_TOOLS.some((t) => t.name === name) && !(name === 'borrar' && args.tipo === 'pagina')) return null;
    for (const v of [args.contenido, args.cambios?.contenido, args.cambios?.anadir]) if (str(v).length > MAX_PAGE_BYTES) throw fail(TOO_LONG);
    const pages = await load('crm_pages');
    const byOrder = (a: Row, b: Row) => (Number(a.order) || 0) - (Number(b.order) || 0) || pageTitle(a).localeCompare(pageTitle(b), 'es');
    switch (name) {
      case 'ver_paginas': {
        const project = args.proyecto ? findProject(await load('crm_projects'), args.proyecto).id : '';
        const customer = args.cliente ? find(await load('crm_customers'), args.cliente, 'cliente').id : '';
        const k = norm(args.buscar);
        const hit = (p: Row) => (!project || p.projectId === project) && (!customer || p.customerId === customer) && (!k || norm([pageTitle(p), ...list(p.blocks).map((b) => `${str(b.text)} ${str(b.body)}`)].join(' ')).includes(k));
        const rows = pages.filter(hit);
        if (!rows.length) return reply('No hay páginas con eso.');
        if (k) return reply(`${rows.length} páginas:\n${rows.sort((a, b) => str(b.updatedAt).localeCompare(str(a.updatedAt))).slice(0, 300).map(aLine).join('\n')}`);
        const out: string[] = [];
        const seen = new Set<string>();
        const walk = (p: Row, depth: number) => {
          if (seen.has(p.id)) return;
          seen.add(p.id);
          out.push(`${'  '.repeat(depth)}${aLine(p)}`);
          for (const x of rows.filter((y) => y.parentId === p.id).sort(byOrder)) walk(x, depth + 1);
        };
        for (const p of rows.filter((x) => !rows.some((y) => y.id === x.parentId)).sort(byOrder)) walk(p, 0);
        return reply(`${rows.length} páginas:\n${out.slice(0, 300).join('\n')}`);
      }
      case 'ver_pagina': {
        const p = find(pages, args.pagina, 'página', ['title']);
        const [projects, tasks, docs, customers, spaces] = await Promise.all([load('crm_projects'), load('crm_tasks'), loadDocs(), load('crm_customers'), loadSpaces()]);
        const w = { projects, tasks } as Work;
        const about = (b: Row): string => {
          if (b.kind === 'subpage' || (b.kind === 'link' && b.target === 'page')) return pageTitle(pages.find((x) => x.id === b.ref) ?? {});
          // El nombre de una tarea o de un documento, solo con permiso de verlos.
          if (b.kind === 'link' && b.target === 'task') {
            const t = !ctx.can(conn, 'trabajo:leer') ? null : tasks.find((x) => x.id === b.ref);
            return t ? `${taskKey(t, w)} ${t.title}`.trim() : '';
          }
          if (b.kind === 'link' && b.target === 'doc') return ctx.can(conn, 'documentos:leer') ? str(docs.find((x) => x.id === b.ref)?.number) : 'un documento';
          return [str(b.text), ['video', 'bookmark'].includes(b.kind) ? str(b.url) : ''].filter(Boolean).join(' ');
        };
        const files = list(p.blocks).filter((b) => ['image', 'file'].includes(b.kind) && b.url);
        const pr = projects.find((x) => x.id === p.projectId);
        const parent = pages.find((x) => x.id === p.parentId);
        return json({
          id: p.id, titulo: pageTitle(p), version: str(p.updatedAt), madre: parent ? pageTitle(parent) : null, subpaginas: pages.filter((x) => x.parentId === p.id).sort(byOrder).map((x) => ({ id: x.id, titulo: pageTitle(x) })),
          proyecto: pr ? `${projectCode(pr)} · ${pr.name}` : null, cliente: customers.find((x) => x.id === p.customerId)?.name ?? null, espacio: spaces.find((x) => x.id === (pr?.spaceId || p.spaceId))?.key ?? null, favorita: p.favorite === true, fijada: p.pinnedHome === true, icono: p.icon || null, resumen: p.summary || null, portada: p.cover?.color ?? null,
          bloques_visuales: list(p.blocks).filter((b) => RICH.includes(b.kind)).map((b) => ({ bloque: b.id, ...blockView(b) })),
          contenido: blocksToMd(list(p.blocks), about), archivos: await Promise.all(files.map(async (b) => ({ bloque: b.id, tipo: KIND_NAME[b.kind], nombre: b.text || null, enlace: await ctx.signed(b.url) }))),
        });
      }
      case 'crear_pagina': {
        if (args.plantilla && !has(TEMPLATES, args.plantilla)) throw fail(`La plantilla tiene que ser: ${Object.keys(TEMPLATES).join(', ')}.`);
        const body = str(args.contenido);
        const extra = await freshBlocks(args.bloques, []);
        const placed = new Set<number>();
        const fresh = (n: number) => (extra[n - 1] && !placed.has(n) ? (placed.add(n), extra[n - 1].b) : null);
        const blocks = body.trim() ? mdToBlocks(body, undefined, fresh) : args.plantilla ? TEMPLATES[args.plantilla].blocks() : [];
        // El «# título» del principio es el título de la página, no un bloque más.
        const first = blocks[0]?.kind === 'h1' ? text(blocks[0].text, 200) : '';
        const title = text(args.titulo, 200) || first;
        if (first && norm(first) === norm(title)) blocks.shift();
        if (!title) throw fail('Le falta el título.');
        blocks.push(...extra.filter((_, i) => !placed.has(i + 1)).map((x) => x.b));
        const now = nowIso();
        const page = look(args, await place(args, { id: crmId('pag'), title, icon: args.plantilla && !body.trim() ? TEMPLATES[args.plantilla].icon : '', cover: null, parentId: '', customerId: '', projectId: '', favorite: false, order: Date.now(), blocks: blocks.length ? blocks : [block('p')], ...origin(conn), createdAt: now, updatedAt: now }, pages, true));
        const dup = pages.find((x) => norm(x.title) === norm(title) && str(x.parentId) === page.parentId && str(x.projectId) === page.projectId && str(x.customerId) === page.customerId);
        if (dup) throw fail(`Ya hay una página «${pageTitle(dup)}» en ese sitio (id ${dup.id}): cámbiala con editar_pagina o ponle otro título.`);
        checkSize(page);
        await push([upsert('crm_pages', page)]);
        return reply(`Creada: ${aLine(page)} (llega al escritorio y al teléfono al sincronizar).`);
      }
      case 'editar_pagina': {
        const c = changes(args);
        const prev = find(pages, args.pagina, 'página', ['title']);
        const before = list(prev.blocks);
        let next = look(c, await place(c, prev, pages, false));
        const extra = await freshBlocks(c.bloques, before);
        const placed = new Set<number>(extra.flatMap((x, i) => (x.at ? [i + 1] : [])));
        const fresh = (n: number) => (extra[n - 1] && !placed.has(n) ? (placed.add(n), extra[n - 1].b) : null);
        const ops: Row[] = [];
        if (has(c, 'contenido')) {
          if (str(prev.updatedAt) && c.version !== prev.updatedAt) throw fail(c.version ? 'La página cambió desde que la leíste: vuelve a verla con ver_pagina y repite el cambio sobre lo nuevo.' : 'Para sustituir el contenido manda la «version» que da ver_pagina.');
          const used = new Set<string>();
          const blocks = mdToBlocks(str(c.contenido), (id) => {
            const b = before.find((x) => x.id === id);
            if (!b || used.has(id)) return null;
            used.add(id);
            return b;
          }, fresh);
          if (blocks[0]?.kind === 'h1' && norm(blocks[0].text) === norm(c.titulo ?? prev.title) && before[0]?.kind !== 'h1') blocks.shift();
          const lost = before.filter((b) => isKept(b) && !used.has(b.id));
          if (lost.length && c.quitar_bloques !== true) throw fail(`El contenido nuevo quita ${lost.length} bloques que tenía: ${lost.map((b) => `{{bloque:${b.id}}} (${KIND_NAME[b.kind] ?? b.kind})`).join(', ')}. Deja sus líneas donde van, o manda quitar_bloques = true si el dueño quiere quitarlos.`);
          const merged = reuse(blocks, before);
          next.blocks = merged.length ? merged : [block('p')];
        }
        if (str(c.anadir).trim()) {
          // Una página en blanco tiene un párrafo vacío: lo añadido ocupa su sitio.
          const now = list(next.blocks).filter((b, i, all) => !(all.length === 1 && (b.kind || 'p') === 'p' && !str(b.text).trim()));
          next.blocks = [...now, ...mdToBlocks(str(c.anadir), undefined, fresh)];
        }
        if (extra.length) {
          const swap = new Map(extra.filter((x) => x.at).map((x) => [x.at, x.b]));
          if ([...swap.keys()].some((id) => !list(next.blocks).some((b) => b.id === id))) throw fail('El contenido nuevo quita un bloque que también quieres sustituir: deja su línea {{bloque:…}}.');
          next.blocks = [...list(next.blocks).map((b) => swap.get(b.id) ?? b), ...extra.filter((_, i) => !placed.has(i + 1)).map((x) => x.b)];
        }
        if (has(c, 'titulo')) {
          const title = text(c.titulo, 200);
          if (!title) throw fail('Le falta el título.');
          const from = str(prev.title);
          next.title = title;
          // Los [[enlaces]] de otras páginas y tareas la siguen (`rename_page_refs`).
          const fix = (b: Row): Row => ({ ...b, ...(b.text ? { text: renameRefs(str(b.text), from, title) } : {}), ...(b.body ? { body: renameRefs(str(b.body), from, title) } : {}) });
          const changed = (a: Row, b: Row) => JSON.stringify(a) !== JSON.stringify(b);
          next.blocks = list(next.blocks).map(fix);
          for (const p of pages) {
            if (p.id === prev.id) continue;
            const q = { ...p, blocks: list(p.blocks).map(fix) };
            if (changed(p.blocks ?? [], q.blocks)) ops.push(upsert('crm_pages', { ...q, updatedAt: nowIso() }));
          }
          for (const t of await load('crm_tasks')) {
            const q = { ...t, description: renameRefs(str(t.description), from, title), comments: list(t.comments).map((x) => ({ ...x, text: renameRefs(str(x.text), from, title) })) };
            if (q.description !== str(t.description) || changed(list(t.comments), q.comments)) ops.push(upsert('crm_tasks', { ...q, updatedAt: nowIso() }));
          }
        }
        next = { ...next, updatedAt: nowIso() };
        checkSize(next);
        await push([upsert('crm_pages', next), ...ops]);
        return reply(`Actualizada: ${aLine(next)}${ops.length ? ` Corregidos los enlaces en ${ops.length} fichas.` : ''} Versión: ${next.updatedAt}.`);
      }
      case 'borrar': {
        if (args.confirmado !== true) throw fail('Solo se borra si el dueño lo pidió y lo confirmó: entonces manda confirmado = true.');
        ctx.need(conn, 'paginas:escribir');
        const p = pages.find((x) => x.id === args.id);
        if (!p) throw fail('No hay ninguna página con ese id.');
        const gone = familyOf(pages, p);
        await push(gone.map((x) => remove('crm_pages', x.id)));
        return reply(`Quitada la página «${pageTitle(p)}»${gone.length > 1 ? ` con ${gone.length - 1} subpáginas` : ''}. Se puede recuperar desde Supabase.`);
      }
    }
    return null;
  }

  return { run };
}
