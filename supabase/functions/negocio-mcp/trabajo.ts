// Trabajo por el conector: proyectos, tareas, horas, el temporizador y facturar lo pendiente, con las
// mismas reglas que las apps (`schwarck-core/src/work.rs` y `mobile/src/lib/negocio-calc.ts`):
// - Cada proyecto tiene una clave (WEB) y cada tarea su número dentro de él (WEB-12). Si cambian, las
//   claves viejas siguen llevando a la tarea.
// - Las horas guardan su tarifa solo si se puso a mano; si no, valen lo que diga su tarea, su proyecto
//   o los ajustes. Una tarea a precio cerrado se cobra por ese precio y sus horas no suman dinero.
// - Las etapas van en orden, y el estado del proyecto las sigue.
// - Facturar crea un borrador con lo pendiente y lo deja marcado: no se factura dos veces.
// Nunca cambia horas que ya están en una factura, ni borra un proyecto con documentos emitidos.

import { MAX_OPS, addDays, crmId, dateText, has, json, list, money, norm, nowIso, reply, round2, shortDate, store, str, text, validDate } from './comun.ts';
import type { Conn, Ctx, Row, Tool } from './comun.ts';
import { billingProfileFor, docCustomerWith, docTotals, newDoc, snapshotCustomer } from './ventas.ts';

// ── Lo que se puede elegir ──

export const PROJECT_STATUS: Row = { pendiente: 'pending', en_curso: 'active', en_pausa: 'paused', completado: 'completed' };
const PROJECT_LABEL: Row = { pending: 'Pendiente', active: 'En curso', paused: 'En pausa', completed: 'Completado' };
export const TASK_STATUS: Row = { solicitud: 'request', por_hacer: 'todo', en_curso: 'doing', revision: 'review', hecho: 'done' };
const TASK_LABEL: Row = { request: 'Solicitud', todo: 'Por hacer', doing: 'En curso', review: 'Revisión', done: 'Hecho' };
export const PRIORITY: Row = { ninguna: '', baja: 'low', media: 'medium', alta: 'high' };
/** Cada cuánto se repite una tarea (`RECURRENCE`) y cuándo se avisa al cliente (`NOTIFY_MODES`). */
export const REPEAT: Row = { nunca: '', diaria: 'daily', semanal: 'weekly', quincenal: 'biweekly', mensual: 'monthly' };
export const NOTICES: Row = { manual: '', al_completar: 'on_done', cada_cambio: 'on_status', resumen_diario: 'daily' };
const keyOf = (map: Row, v: unknown) => Object.keys(map).find((k) => map[k] === str(v)) ?? Object.keys(map)[0];
const PRIORITY_LABEL: Row = { low: 'Baja', medium: 'Media', high: 'Alta' };
/** Cómo se lee una relación desde la tarea que la guarda y desde la otra (`RELATIONS`). */
const RELATIONS: Record<string, [string, string]> = { blocks: ['Bloquea a', 'Bloqueada por'], related: ['Relacionada con', 'Relacionada con'], duplicate: ['Duplicado de', 'Tiene un duplicado'] };
const RELATION_KIND: Row = { bloquea: 'blocks', bloqueada_por: 'blockedBy', relacionada: 'related', duplicada: 'duplicate' };
export const PERIODS: Row = { todo: 'all', este_mes: 'month', mes_pasado: 'last', ultimos_7_dias: '7d', ultimos_30_dias: '30d' };
const GROUPS: Row = { tarea: 'task', dia: 'day', registro: 'entry' };
const TIMER = ['empezar', 'pausar', 'seguir', 'parar', 'descartar'];
const DEFAULT_STAGES = ['Arranque', 'En curso', 'Revisión', 'Entregado'];

/** `PROJECT_TEMPLATES` del escritorio: las etapas y las primeras tareas de cada tipo de proyecto. */
export const PROJECT_TEMPLATES: Record<string, { stages: string[]; tasks: string[] }> = {
  web: {
    stages: ['Descubrimiento', 'Diseño', 'Desarrollo', 'Revisión', 'Publicación'],
    tasks: ['Reunión de arranque', 'Mapa del sitio y contenidos', 'Diseño de la portada', 'Diseño de las páginas internas', 'Maquetar y programar', 'Probar en el teléfono', 'Publicar y entregar los accesos'],
  },
  app: {
    stages: ['Descubrimiento', 'Prototipo', 'Desarrollo', 'Pruebas', 'Publicación'],
    tasks: ['Reunión de arranque', 'Flujo de pantallas', 'Prototipo navegable', 'Primera versión', 'Pruebas con usuarios', 'Publicar en las tiendas'],
  },
  marca: {
    stages: ['Brief', 'Bocetos', 'Propuesta', 'Ajustes', 'Entrega'],
    tasks: ['Brief con el cliente', 'Referencias y moodboard', 'Bocetos del logo', 'Propuesta final', 'Manual de marca', 'Entregar los archivos'],
  },
  marketing: {
    stages: ['Estrategia', 'Contenido', 'Publicación', 'Resultados'],
    tasks: ['Objetivos y público', 'Calendario de contenido', 'Diseñar las piezas', 'Publicar y responder', 'Informe de resultados'],
  },
  mantenimiento: { stages: ['Arranque', 'En curso', 'Informe'], tasks: ['Accesos y copias de seguridad', 'Revisión del mes', 'Informe al cliente'] },
  en_blanco: { stages: DEFAULT_STAGES, tasks: [] },
};

// ── Claves (`code_from`, `task_key`, `next_num` y `find_task_by_key`) ──

const NO_PROJECT_CODE = 'TAR';
const SMALL_WORDS = new Set(['Y', 'E', 'O', 'U', 'A', 'AL', 'DE', 'DEL', 'LA', 'LAS', 'EL', 'LOS', 'EN', 'PARA', 'POR', 'CON', 'UN', 'UNA', 'TU', 'MI', 'SU', 'THE', 'OF', 'AND']);
const plain = (s: unknown) => String(s ?? '').normalize('NFD').replace(/[̀-ͯ]/g, '').toUpperCase();

/** Clave libre a partir del nombre: iniciales de dos o tres palabras, o las tres primeras letras. */
export function codeFrom(name: unknown, taken: Set<string> = new Set()): string {
  const all = plain(name).split(/[^A-Z0-9]+/).filter(Boolean);
  const strong = all.filter((w) => !SMALL_WORDS.has(w));
  const words = strong.length ? strong : all;
  let code = words.length > 1 ? words.slice(0, 3).map((w) => w[0]).join('') : (words[0] || 'PRY').slice(0, 3);
  if (!/^[A-Z]/.test(code)) code = `P${code}`.slice(0, 4);
  if (code === NO_PROJECT_CODE) code = 'TA';
  let out = code;
  for (let i = 2; taken.has(out); i += 1) out = `${code}${i}`;
  return out;
}
const cleanCode = (s: unknown) => plain(s).replace(/[^A-Z0-9]/g, '').slice(0, 6);
export const projectCode = (p: Row | null | undefined): string => str(p?.code) || codeFrom(p?.name);
const oldCodes = (p: Row | null | undefined): string[] => list(p?.oldCodes).map(String);

// ── Lo cargado, como `Work` del escritorio ──

export interface Work {
  projects: Row[];
  tasks: Row[];
  time: Row[];
  docs: Row[];
  customers: Row[];
  spaces: Row[];
  s: Row;
  base: string;
  /** Sin permiso de documentos, no se dice en cuál están las horas. */
  hideDocs?: boolean;
}
const byId = (rows: Row[], id: unknown): Row | undefined => (id ? rows.find((x) => x.id === id) : undefined);

export function taskKey(t: Row, w: Work): string {
  if (!Number(t.num)) return '';
  const p = byId(w.projects, t.projectId);
  return `${p ? projectCode(p) : NO_PROJECT_CODE}-${t.num}`;
}
const taskName = (t: Row, w: Work) => [taskKey(t, w), str(t.title).trim() || 'Sin título'].filter(Boolean).join(' · ');

/** El siguiente número libre del proyecto; los de tareas que se fueron a otro no se reutilizan. */
export function nextNum(w: Work, projectId = ''): number {
  const p = byId(w.projects, projectId);
  const codes = p ? [projectCode(p), ...oldCodes(p)] : [NO_PROJECT_CODE];
  let top = 0;
  for (const t of w.tasks) {
    if (str(t.projectId) === projectId) top = Math.max(top, Number(t.num) || 0);
    for (const key of list(t.oldKeys)) {
      const [prefix, n] = String(key).split('-');
      if (codes.includes(prefix)) top = Math.max(top, Number(n) || 0);
    }
  }
  return top + 1;
}

/** La tarea de una clave como «CF-12», también de las viejas. */
export function findTaskByKey(w: Work, key: unknown): Row | null {
  const m = /^([A-Z][A-Z0-9]{0,5})-(\d{1,5})$/.exec(String(key ?? '').trim().toUpperCase());
  if (!m) return null;
  const num = Number(m[2]);
  const codesOf = (t: Row) => {
    const p = byId(w.projects, t.projectId);
    return p ? [projectCode(p), ...oldCodes(p)] : [NO_PROJECT_CODE];
  };
  return w.tasks.find((t) => Number(t.num) === num && codesOf(t).includes(m[1])) ?? w.tasks.find((t) => list(t.oldKeys).map(String).includes(`${m[1]}-${num}`)) ?? null;
}

const nextOrder = (w: Work, status: string) => w.tasks.filter((t) => t.status === status).reduce((top, t) => Math.max(top, Number(t.order) || 0), 0) + 1;

/** La tarea con todas sus subtareas, a cualquier profundidad. */
export function familyOf(w: Work, task: Row): Row[] {
  const out = [task];
  for (let i = 0; i < out.length; i += 1) for (const t of w.tasks) if (t.parentId === out[i].id && !out.some((x) => x.id === t.id)) out.push(t);
  return out;
}

// ── Estados (`toggle_stage`, `set_project_status` y `set_task_status`) ──

function logProject(p: Row, kind: string, body: string): Row {
  return { ...p, log: [{ at: nowIso(), kind, text: body }, ...list(p.log)].slice(0, 120) };
}
export function setProjectStatus(p: Row, status: string): Row {
  let out: Row = p.status === status ? { ...p } : logProject(p, 'status', `Pasó a «${PROJECT_LABEL[status] ?? status}»`);
  out = { ...out, status };
  if (status === 'completed') out.stages = list(p.stages).map((s) => (s.done ? s : { ...s, done: true, doneAt: nowIso() }));
  return out;
}
/** Completar una etapa completa las anteriores; reabrirla reabre las siguientes. */
export function toggleStage(p: Row, index: number): Row {
  const stages = list(p.stages).map((s) => ({ ...s }));
  if (!stages[index]) return p;
  const done = !stages[index].done;
  const at = nowIso();
  stages.forEach((s, i) => {
    if (done && i <= index && !s.done) Object.assign(s, { done: true, doneAt: at });
    if (!done && i >= index) Object.assign(s, { done: false, doneAt: '' });
  });
  const count = stages.filter((s) => s.done).length;
  let status = p.status;
  if (status !== 'paused') {
    if (count === stages.length) status = 'completed';
    else if (count > 0) status = 'active';
    else if (status === 'completed') status = 'pending';
  }
  const out = status === p.status ? { ...p } : logProject(p, 'status', `Pasó a «${PROJECT_LABEL[status] ?? status}»`);
  return { ...out, stages, status };
}
export function setTaskStatus(t: Row, status: string, w: Work): Row {
  if (t.status === status) return t;
  return { ...t, status, order: nextOrder(w, status), doneAt: status === 'done' ? nowIso() : '' };
}

// ── Horas y dinero ──

const given = (v: unknown) => v != null && String(v) !== '';
export const isFixed = (t: Row | null | undefined) => Number(t?.value) > 0;
export function elapsedMs(e: Row, now = Date.now()): number {
  if (!e.running) return (Number(e.minutes) || 0) * 60_000;
  return (Number(e.accMs) || 0) + (e.resumedAt ? Math.max(0, now - Date.parse(e.resumedAt)) : 0);
}
const entryMinutes = (e: Row) => (e.running ? elapsedMs(e) / 60_000 : Number(e.minutes) || 0);
export function taskRate(t: Row, w: Work): number {
  if (given(t.rate)) return Number(t.rate) || 0;
  const p = byId(w.projects, t.projectId);
  return p ? Number(p.rate) || 0 : Number(w.s.hourlyRate) || 0;
}
export function rateOf(e: Row, w: Work): number {
  if (given(e.rate)) return Number(e.rate) || 0;
  const t = byId(w.tasks, e.taskId);
  if (t) return taskRate(t, w);
  const p = byId(w.projects, e.projectId);
  return p ? Number(p.rate) || 0 : Number(w.s.hourlyRate) || 0;
}
export function entryValue(e: Row, w: Work): number {
  if (e.billable === false || isFixed(byId(w.tasks, e.taskId))) return 0;
  return round2((entryMinutes(e) / 60) * rateOf(e, w));
}
/** La factura viva (no anulada) en la que está. */
const billedDocOf = (x: Row, w: Work): Row | null => {
  const d = byId(w.docs, x.invoiceId);
  return d && d.status !== 'void' ? d : null;
};
export function isUnbilled(e: Row, w: Work): boolean {
  return !e.running && e.billable !== false && Number(e.minutes) > 0 && !isFixed(byId(w.tasks, e.taskId)) && !billedDocOf(e, w);
}
const docName = (d: Row, w: Work) => (w.hideDocs ? 'una factura' : d.number || 'un borrador de factura');
const projectCurrency = (p: Row | null | undefined, w: Work) => str(p?.currency) || w.base;
const taskCurrency = (t: Row, w: Work) => str(t.currency).trim() || projectCurrency(byId(w.projects, t.projectId), w);
/** La fecha siguiente de una tarea que se repite (`next_recurrence_date`). */
export function nextRepeat(current: string, rec: string, today: string): string {
  const base = validDate(current) ? current : today;
  const step: Row = { daily: 1, weekly: 7, biweekly: 14 };
  if (step[rec]) return addDays(base, step[rec]);
  if (rec !== 'monthly') return '';
  const [y, m, d] = base.split('-').map(Number);
  const last = new Date(Date.UTC(y, m + 1, 0, 12)).getUTCDate();
  return new Date(Date.UTC(y, m, Math.min(d, last), 12)).toISOString().slice(0, 10);
}
const runningEntry = (w: Work) => w.time.find((e) => e.running) ?? null;

/** «2 h 30 min». */
export function durationText(minutes: number): string {
  const total = Math.max(0, Math.round(minutes || 0));
  const h = Math.floor(total / 60);
  const m = total % 60;
  if (!h) return `${m} min`;
  return m ? `${h} h ${m} min` : `${h} h`;
}
/** «1:30», «90 min», «2 h», «1,5 h», «1 h 30 min» o «1,5» (horas), en minutos. */
export function parseDuration(v: unknown): number | null {
  const s = String(v ?? '').trim().toLowerCase().replace(/\s+/g, ' ');
  if (!s) return null;
  const clock = /^(\d+):(\d{1,2})$/.exec(s);
  if (clock) return Number(clock[1]) * 60 + Number(clock[2]);
  const hm = /^(?:(\d+(?:[.,]\d+)?) ?h(?:oras?|rs?)?)? ?(?:(\d+) ?m(?:in(?:utos?)?)?)?$/.exec(s);
  if (hm && (hm[1] || hm[2])) return Math.round(Number((hm[1] || '0').replace(',', '.')) * 60) + Number(hm[2] || 0);
  return /^\d+(?:[.,]\d+)?$/.test(s) ? Math.round(Number(s.replace(',', '.')) * 60) : null;
}

/** El tramo de un periodo (`period_range`); vacío, todo. */
export function periodRange(period: string, today: string): [string, string] {
  const iso = (d: Date) => d.toISOString().slice(0, 10);
  const d = new Date(`${today}T12:00:00Z`);
  if (period === 'month') return [`${today.slice(0, 7)}-01`, today];
  if (period === 'last') {
    const last = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), 0, 12));
    return [`${iso(last).slice(0, 7)}-01`, iso(last)];
  }
  if (period === '7d' || period === '30d') return [iso(new Date(d.getTime() - (period === '7d' ? 6 : 29) * 86_400_000)), today];
  return ['', ''];
}
/** Lo que falta por facturar de un proyecto en un periodo (`unbilled_work`). */
export function unbilledWork(p: Row, w: Work, period: string, today: string): { entries: Row[]; tasks: Row[] } {
  const [from, to] = periodRange(period, today);
  const entries = w.time
    .filter((e) => e.projectId === p.id && isUnbilled(e, w) && (!from || (str(e.date) >= from && str(e.date) <= to)))
    .sort((a, b) => str(a.date).localeCompare(str(b.date)) || str(a.start).localeCompare(str(b.start)));
  const tasks = w.tasks.filter((t) => t.projectId === p.id && t.status === 'done' && isFixed(t) && !billedDocOf(t, w));
  return { entries, tasks };
}
function rangeText(dates: string[]): string {
  const sorted = dates.filter(Boolean).sort();
  const [first, last] = [sorted[0], sorted.at(-1)];
  if (!first || !last) return '';
  return first === last ? dateText(first) : `del ${shortDate(first)} al ${dateText(last)}`;
}
/** Las líneas de la factura (`bill_lines`): por tarea, por día o una por registro; cada tarifa, en la suya. */
export function billLines(p: Row, w: Work, entries: Row[], tasks: Row[], group: string): Row[] {
  const title = (id: unknown) => str(byId(w.tasks, id)?.title).trim();
  const uniq = (xs: string[]) => [...new Set(xs.filter(Boolean))];
  const groups = new Map<string, { rows: Row[]; rate: number }>();
  for (const e of entries) {
    const rate = rateOf(e, w);
    const key = group === 'entry' ? e.id : `${group === 'day' ? e.date : str(e.taskId)}|${rate}`;
    const g = groups.get(key);
    if (g) g.rows.push(e);
    else groups.set(key, { rows: [e], rate });
  }
  const lines: Row[] = [];
  for (const { rows, rate } of groups.values()) {
    const first = rows[0];
    const minutes = rows.reduce((s, e) => s + (Number(e.minutes) || 0), 0);
    let name: string;
    let detail: string;
    if (group === 'day') {
      name = `Trabajo del ${dateText(first.date)}`;
      detail = uniq(rows.map((e) => title(e.taskId) || str(e.note).trim())).join(' · ');
    } else if (group === 'entry') {
      const t = title(first.taskId);
      name = t || str(first.note).trim() || `Horas de ${p.name}`;
      detail = [dateText(first.date), t ? str(first.note).trim() : ''].filter(Boolean).join(' · ');
    } else {
      name = title(first.taskId) || `Horas de ${p.name || 'proyecto'}`;
      detail = [rangeText(rows.map((e) => str(e.date))), uniq(rows.map((e) => str(e.note).trim())).join(' · ')].filter(Boolean).join(' · ');
    }
    lines.push({ id: crmId('itm'), name, description: [durationText(minutes), detail].filter(Boolean).join(' · ').slice(0, 600), qty: round2(minutes / 60), price: rate });
  }
  for (const t of tasks) lines.push({ id: crmId('itm'), name: str(t.title).trim() || 'Tarea', description: 'Tarea terminada, a precio cerrado', qty: 1, price: Number(t.value) || 0 });
  return lines;
}

// ── Las herramientas ──

const PROJECT_REF = { type: 'string', description: 'El proyecto: su clave (WEB), su nombre o su id.' };
const TASK_REF = { type: 'string', description: 'La tarea: su clave (WEB-12), su id o su título.' };
const SPACE_PROP = { type: 'string', description: 'El espacio: su clave (FFH), su nombre o su id (mira ver_espacios).' };
const PROJECT_PROPS: Row = {
  nombre: { type: 'string', description: 'El nombre del proyecto (máx. 120).' },
  clave: { type: 'string', description: 'Su clave corta: empieza por letra, hasta 6 letras o números. Si no, sale del nombre.' },
  cliente: { type: 'string', description: 'De qué cliente es: su id, su correo o su nombre.' },
  espacio: SPACE_PROP,
  estado: { type: 'string', enum: Object.keys(PROJECT_STATUS), description: 'Completarlo completa también sus etapas.' },
  moneda: { type: 'string', enum: ['USD', 'EUR', 'USDT', 'VES'], description: 'Por defecto, la del cliente o la del negocio.' },
  presupuesto: { type: 'number', description: 'Lo acordado por el proyecto; 0 si va por horas.' },
  tarifa: { type: 'number', description: 'Lo que vale su hora. Por defecto, la del negocio.' },
  inicio: { type: 'string', description: 'AAAA-MM-DD. Por defecto, hoy.' },
  entrega: { type: 'string', description: 'AAAA-MM-DD.' },
  descripcion: { type: 'string', description: 'De qué va (máx. 10000).' },
  avisos: { type: 'string', enum: Object.keys(NOTICES), description: 'Cuándo avisa la app al cliente en su portal al cambiar una tarea. Por defecto, manual. Otra cosa, solo si el dueño lo pide.' },
  etapas: { type: 'array', items: { type: 'string' }, description: 'Los nombres de sus etapas, en orden (hasta 12). Al editar, las que conservan el nombre siguen como estaban.' },
};
const CHECK_PROP = { type: 'array', items: { type: 'object', properties: { texto: { type: 'string' }, hecho: { type: 'boolean' } }, required: ['texto'], additionalProperties: false }, description: 'Su lista de pasos. Al editar, sustituye a la de antes.' };
const TASK_PROPS: Row = {
  titulo: { type: 'string', description: 'Qué hay que hacer (máx. 300).' },
  proyecto: { type: 'string', description: 'El proyecto: su clave, su nombre o su id. Al editar, la pasa a otro con sus subtareas; vacío la deja sin proyecto.' },
  madre: { type: 'string', description: 'Para una subtarea: la tarea de la que cuelga (su clave o su id).' },
  estado: { type: 'string', enum: Object.keys(TASK_STATUS) },
  prioridad: { type: 'string', enum: Object.keys(PRIORITY) },
  inicio: { type: 'string', description: 'AAAA-MM-DD.' },
  vence: { type: 'string', description: 'AAAA-MM-DD. Vacío la quita.' },
  descripcion: { type: 'string', description: 'El detalle (máx. 10000). Puede nombrar tareas (WEB-3), documentos y [[páginas]].' },
  lista: CHECK_PROP,
  precio_fijo: { type: 'number', description: 'Si se cobra a precio cerrado, cuánto. Con él, sus horas no suman dinero. 0 lo quita.' },
  tarifa: { type: ['number', 'null'], description: 'Su tarifa por hora, si no es la del proyecto. null vuelve a la del proyecto.' },
  moneda: { type: 'string', enum: ['', 'USD', 'EUR', 'USDT', 'VES'], description: 'La de su precio, si no es la del proyecto. Vacío vuelve a la del proyecto.' },
  repeticion: { type: 'string', enum: Object.keys(REPEAT), description: 'Al pasarla a hecho se crea la siguiente, con su fecha.' },
  avisos: { type: 'string', enum: Object.keys(NOTICES), description: 'Cuándo avisa la app al cliente en su portal. manual usa lo del proyecto. Otra cosa, solo si el dueño lo pide.' },
  espacio: { type: 'string', description: 'Solo si no tiene proyecto: su espacio.' },
};
const ENTRY_PROPS: Row = {
  proyecto: PROJECT_REF,
  tarea: { type: 'string', description: 'La tarea (su clave o su id). Con ella no hace falta el proyecto.' },
  fecha: { type: 'string', description: 'AAAA-MM-DD. Por defecto, hoy.' },
  tiempo: { type: 'string', description: '«1:30», «90 min», «2 h» o «1,5» (horas).' },
  nota: { type: 'string', description: 'Qué se hizo (máx. 500).' },
  tarifa: { type: ['number', 'null'], description: 'Solo si no es la de su tarea o su proyecto.' },
  facturable: { type: 'boolean', description: 'Por defecto, sí.' },
};

export const TRABAJO_TOOLS: Tool[] = [
  { name: 'ver_proyectos', scopes: ['trabajo:leer'], annotations: { readOnlyHint: true }, description: 'Los proyectos, con su clave, cliente, espacio, estado, etapas, tareas abiertas, entrega y horas por facturar. Sin los completados, salvo que se pidan.', inputSchema: { type: 'object', properties: { estado: { type: 'string', enum: Object.keys(PROJECT_STATUS) }, cliente: { type: 'string' }, espacio: SPACE_PROP, buscar: { type: 'string' } }, additionalProperties: false } },
  { name: 'ver_proyecto', scopes: ['trabajo:leer'], annotations: { readOnlyHint: true }, description: 'Todo lo de un proyecto: sus datos, sus etapas, sus tareas, sus horas, lo que falta por facturar y, con permiso de documentos, lo facturado.', inputSchema: { type: 'object', properties: { proyecto: PROJECT_REF }, required: ['proyecto'], additionalProperties: false } },
  {
    name: 'crear_proyectos',
    scopes: ['trabajo:escribir'],
    description: 'Crea proyectos (hasta 20 de una vez) con su clave, sus etapas y, si se quiere, sus primeras tareas o una plantilla. No repite uno vivo con el mismo nombre y cliente.',
    inputSchema: {
      type: 'object',
      properties: {
        proyectos: {
          type: 'array', minItems: 1, maxItems: 20,
          items: {
            type: 'object',
            properties: { ...PROJECT_PROPS, plantilla: { type: 'string', enum: Object.keys(PROJECT_TEMPLATES), description: 'Pone sus etapas y sus primeras tareas, si no se dicen otras.' }, tareas: { type: 'array', items: { type: 'string' }, description: 'Los títulos de sus primeras tareas (hasta 40). Vacío, ninguna.' } },
            required: ['nombre', 'cliente'],
            additionalProperties: false,
          },
        },
      },
      required: ['proyectos'],
      additionalProperties: false,
    },
  },
  { name: 'editar_proyecto', scopes: ['trabajo:escribir'], description: 'Cambia un proyecto: solo lo que mandes. Si cambia su clave, las viejas siguen valiendo; si cambia de espacio, se lleva sus tareas y sus horas.', inputSchema: { type: 'object', properties: { proyecto: PROJECT_REF, cambios: { type: 'object', properties: PROJECT_PROPS, additionalProperties: false } }, required: ['proyecto', 'cambios'], additionalProperties: false } },
  { name: 'marcar_etapa', scopes: ['trabajo:escribir'], description: 'Completa o reabre una etapa. Completarla completa las anteriores; reabrirla reabre las siguientes. El estado del proyecto las sigue.', inputSchema: { type: 'object', properties: { proyecto: PROJECT_REF, etapa: { type: 'string', description: 'Su nombre o su número (1 es la primera).' }, hecha: { type: 'boolean', description: 'Por defecto, sí.' } }, required: ['proyecto', 'etapa'], additionalProperties: false } },
  { name: 'ver_tareas', scopes: ['trabajo:leer'], annotations: { readOnlyHint: true }, description: 'Las tareas (hasta 300), con su clave, proyecto, estado, prioridad y fecha: primero lo que vence antes. Sin las hechas, salvo que se pidan.', inputSchema: { type: 'object', properties: { proyecto: PROJECT_REF, estado: { type: 'string', enum: Object.keys(TASK_STATUS) }, prioridad: { type: 'string', enum: Object.keys(PRIORITY) }, espacio: SPACE_PROP, vence_hasta: { type: 'string', description: 'AAAA-MM-DD: las que vencen ese día o antes.' }, buscar: { type: 'string' } }, additionalProperties: false } },
  { name: 'ver_tarea', scopes: ['trabajo:leer'], annotations: { readOnlyHint: true }, description: 'Todo lo de una tarea: descripción, lista, subtareas, relaciones, comentarios, horas y lo que vale.', inputSchema: { type: 'object', properties: { tarea: TASK_REF }, required: ['tarea'], additionalProperties: false } },
  { name: 'crear_tareas', scopes: ['trabajo:escribir'], description: 'Crea tareas (hasta 60 de una vez), numeradas en su proyecto. No repite una abierta con el mismo título, proyecto y fecha.', inputSchema: { type: 'object', properties: { tareas: { type: 'array', minItems: 1, maxItems: 60, items: { type: 'object', properties: TASK_PROPS, required: ['titulo'], additionalProperties: false } } }, required: ['tareas'], additionalProperties: false } },
  { name: 'editar_tarea', scopes: ['trabajo:escribir'], description: 'Cambia una tarea: solo lo que mandes. Al pasarla a hecho se apunta cuándo; al cambiarla de proyecto toma un número nuevo y su clave vieja sigue valiendo.', inputSchema: { type: 'object', properties: { tarea: TASK_REF, cambios: { type: 'object', properties: TASK_PROPS, additionalProperties: false } }, required: ['tarea', 'cambios'], additionalProperties: false } },
  { name: 'comentar_tarea', scopes: ['trabajo:escribir'], description: 'Añade un comentario a una tarea.', inputSchema: { type: 'object', properties: { tarea: TASK_REF, texto: { type: 'string', description: 'Máx. 4000.' } }, required: ['tarea', 'texto'], additionalProperties: false } },
  { name: 'relacionar_tareas', scopes: ['trabajo:escribir'], description: 'Relaciona dos tareas (una bloquea a la otra, están relacionadas o es un duplicado) o quita la relación.', inputSchema: { type: 'object', properties: { tarea: TASK_REF, tipo: { type: 'string', enum: Object.keys(RELATION_KIND) }, con: { type: 'string', description: 'La otra tarea: su clave o su id.' }, quitar: { type: 'boolean', description: 'true para quitar esa relación.' } }, required: ['tarea', 'tipo', 'con'], additionalProperties: false } },
  { name: 'ver_horas', scopes: ['trabajo:leer'], annotations: { readOnlyHint: true }, description: 'Las horas apuntadas (hasta 300, lo último primero), con su tarea, su valor y si están facturadas, los totales y el temporizador en marcha. Por defecto, las de los últimos 30 días.', inputSchema: { type: 'object', properties: { proyecto: PROJECT_REF, tarea: TASK_REF, desde: { type: 'string', description: 'AAAA-MM-DD' }, hasta: { type: 'string', description: 'AAAA-MM-DD' }, por_facturar: { type: 'boolean', description: 'true para ver solo las que faltan por facturar (de cualquier fecha, si no se dice).' } }, additionalProperties: false } },
  { name: 'apuntar_horas', scopes: ['trabajo:escribir'], description: 'Apunta horas (hasta 50 registros de una vez) en una tarea o en un proyecto. Si ya hay un registro idéntico, no lo repite salvo con repetir = true.', inputSchema: { type: 'object', properties: { horas: { type: 'array', minItems: 1, maxItems: 50, items: { type: 'object', properties: ENTRY_PROPS, required: ['tiempo'], additionalProperties: false } }, repetir: { type: 'boolean', description: 'true para apuntarlas aunque ya haya otras iguales.' } }, required: ['horas'], additionalProperties: false } },
  { name: 'editar_horas', scopes: ['trabajo:escribir'], description: 'Corrige un registro de horas: solo lo que mandes. Las que ya están en una factura no se cambian.', inputSchema: { type: 'object', properties: { id: { type: 'string', description: 'El id del registro (mira ver_horas).' }, cambios: { type: 'object', properties: ENTRY_PROPS, additionalProperties: false } }, required: ['id', 'cambios'], additionalProperties: false } },
  { name: 'temporizador', scopes: ['trabajo:escribir'], description: 'El temporizador del estudio, el mismo de las apps (solo hay uno). Empezar otro guarda el que hubiera; parar guarda las horas (menos de un minuto no se guarda); descartar las tira.', inputSchema: { type: 'object', properties: { accion: { type: 'string', enum: TIMER }, proyecto: PROJECT_REF, tarea: TASK_REF, nota: { type: 'string', description: 'Al empezar: en qué se trabaja.' } }, required: ['accion'], additionalProperties: false } },
  { name: 'facturar_horas', scopes: ['trabajo:escribir'], also: ['documentos:escribir'], description: 'Crea una factura en borrador con las horas y las tareas a precio cerrado que faltan por facturar de un proyecto, y las deja marcadas. Emitirla es aparte (emitir_documento), cuando el dueño lo pida.', inputSchema: { type: 'object', properties: { proyecto: PROJECT_REF, periodo: { type: 'string', enum: Object.keys(PERIODS), description: 'Qué horas entran. Por defecto, todo lo pendiente.' }, agrupar: { type: 'string', enum: Object.keys(GROUPS), description: 'Una línea por tarea (por defecto), por día o por registro.' } }, required: ['proyecto'], additionalProperties: false } },
];

export const TRABAJO_SCOPE_TEXT: Record<string, string> = { 'trabajo:leer': 'ver los proyectos, las tareas y las horas', 'trabajo:escribir': 'cambiar proyectos, tareas y horas' };

/** Lo que hace falta para las cuentas de Trabajo, ya leído. */
export async function loadWork(ctx: Ctx): Promise<Work> {
  const { load, loadDocs, loadSpaces, settings } = store(ctx);
  const [projects, tasks, time, docs, customers, spaces, s] = await Promise.all([load('crm_projects'), load('crm_tasks'), load('crm_time_entries'), loadDocs(), load('crm_customers'), loadSpaces(), settings()]);
  // Lo que guardó el escritorio antes con otros nombres.
  for (const p of projects) if (!given(p.rate) && given(p.hourlyRate)) p.rate = p.hourlyRate;
  for (const e of time) {
    if (!e.note && str(e.description)) e.note = e.description;
    if (!e.invoiceId && str(e.billedDocId)) e.invoiceId = e.billedDocId;
  }
  return { projects, tasks, time, docs, customers, spaces, s, base: str(s.currency) || 'USD' };
}

export function trabajo(ctx: Ctx) {
  const fail = ctx.fail;
  const { push, upsert, remove, find, findSpace, day, amount, currency, option, changes, every, origin } = store(ctx);

  function findProject(w: Work, key: unknown): Row {
    const k = cleanCode(key);
    const byCode = k && plain(key).trim() === k ? (w.projects.find((p) => projectCode(p) === k) ?? w.projects.find((p) => oldCodes(p).includes(k))) : undefined;
    return byCode ?? find(w.projects, key, 'proyecto', ['name']);
  }
  const findTask = (w: Work, key: unknown): Row => findTaskByKey(w, key) ?? find(w.tasks, key, 'tarea', ['title']);
  const spaceName = (w: Work, id: unknown) => {
    const s = byId(w.spaces, id);
    return s ? s.key || s.name : '';
  };
  const customerName = (w: Work, id: unknown) => {
    const c = byId(w.customers, id);
    return c ? c.company || c.name : '';
  };

  // ── Proyectos ──

  function projectLine(p: Row, w: Work): string {
    const stages = list(p.stages);
    const open = w.tasks.filter((t) => t.projectId === p.id && t.status !== 'done').length;
    const pending = w.time.filter((e) => e.projectId === p.id && isUnbilled(e, w)).reduce((s, e) => s + entryMinutes(e), 0);
    return [projectCode(p), p.name, customerName(w, p.customerId), spaceName(w, p.spaceId) || 'sin espacio', PROJECT_LABEL[p.status] ?? 'Pendiente', stages.length ? `${stages.filter((s) => s.done).length}/${stages.length} etapas` : '', `${open} tareas abiertas`, p.dueDate ? `entrega ${p.dueDate}` : '', pending ? `por facturar ${durationText(pending)}` : ''].filter(Boolean).join(' · ') + ` · id ${p.id}`;
  }
  const takenCodes = (w: Work, except = '') => new Set(w.projects.filter((p) => p.id !== except).flatMap((p) => [projectCode(p), ...oldCodes(p)]));

  function toProject(p: Row, w: Work, conn: Conn, prev?: Row): Row {
    const now = nowIso();
    let out: Row = prev ? { ...prev } : { id: crmId('prj'), name: '', code: '', customerId: '', status: 'pending', currency: '', budget: 0, rate: Number(w.s.hourlyRate) || 0, startDate: ctx.today(), dueDate: '', description: '', stages: [], ...origin(conn), createdAt: now };
    if (!prev || has(p, 'nombre')) {
      const n = text(p.nombre, 120);
      if (!n) throw fail('Ponle un nombre al proyecto.');
      out.name = n;
    }
    if (!prev || has(p, 'cliente')) {
      if (!String(p.cliente ?? '').trim()) throw fail('Dime de qué cliente es el proyecto.');
      const c = find(w.customers, p.cliente, 'cliente');
      out.customerId = c.id;
      if (!prev) out.currency = str(c.currency) || w.base;
    }
    if (!prev || has(p, 'clave')) {
      const taken = takenCodes(w, prev?.id);
      const code = cleanCode(p.clave) || codeFrom(out.name, taken);
      if (!/^[A-Z][A-Z0-9]{0,5}$/.test(code)) throw fail('La clave tiene que empezar por una letra (hasta 6 letras o números).');
      if (taken.has(code)) throw fail(`La clave ${code} ya la usa otro proyecto.`);
      // La clave vieja se recuerda: WEB-3 sigue llevando a su tarea.
      if (prev?.code && prev.code !== code) out.oldCodes = [...new Set([...oldCodes(prev), prev.code])].filter((c) => c !== code).slice(-10);
      out.code = code;
    }
    if (has(p, 'moneda')) out.currency = currency(p.moneda);
    if (has(p, 'presupuesto')) out.budget = amount(p.presupuesto, 'El presupuesto');
    if (has(p, 'tarifa')) out.rate = amount(p.tarifa, 'La tarifa');
    if (has(p, 'inicio')) out.startDate = day(p.inicio);
    if (has(p, 'entrega')) out.dueDate = day(p.entrega);
    if (out.startDate && out.dueDate && out.dueDate < out.startDate) throw fail('La entrega no puede ser antes del comienzo.');
    if (has(p, 'descripcion')) out.description = text(p.descripcion, 10_000);
    if (has(p, 'avisos')) out.notifyMode = option(NOTICES, p.avisos, '«avisos»');
    if (has(p, 'espacio')) {
      if (p.espacio) out.spaceId = findSpace(w.spaces, p.espacio).id;
      else delete out.spaceId;
    }
    if (has(p, 'plantilla') && p.plantilla && !has(PROJECT_TEMPLATES, p.plantilla)) throw fail(`La plantilla tiene que ser: ${Object.keys(PROJECT_TEMPLATES).join(', ')}.`);
    if (!prev || has(p, 'etapas')) {
      const names = has(p, 'etapas') ? list(p.etapas).map((x) => text(x, 60)).filter(Boolean) : PROJECT_TEMPLATES[p.plantilla]?.stages ?? DEFAULT_STAGES;
      if (names.length > 12) throw fail('Como mucho 12 etapas.');
      const before = [...list(prev?.stages)];
      out.stages = names.map((name) => {
        const i = before.findIndex((s) => norm(s.name) === norm(name));
        return i >= 0 ? { ...before.splice(i, 1)[0], name } : { id: crmId('stg'), name, done: false, doneAt: '' };
      });
    }
    if (has(p, 'estado')) out = setProjectStatus(out, option(PROJECT_STATUS, p.estado, 'El estado'));
    if (!prev) delete out.log;
    out.updatedAt = now;
    return out;
  }

  // ── Tareas ──

  const taskLine = (t: Row, w: Work) =>
    [taskName(t, w), t.projectId ? '' : 'sin proyecto', TASK_LABEL[t.status] ?? 'Por hacer', t.priority ? `prioridad ${norm(PRIORITY_LABEL[t.priority])}` : '', t.dueDate ? `vence ${t.dueDate}` : '', t.parentId ? 'subtarea' : '', isFixed(t) ? `precio cerrado ${money(t.value, taskCurrency(t, w))}` : '', t.recurrence ? `se repite: ${keyOf(REPEAT, t.recurrence)}` : ''].filter(Boolean).join(' · ') + ` · id ${t.id}`;

  /** Los campos de una tarea (el proyecto y la madre van aparte). */
  function taskFields(p: Row, t: Row, w: Work, isNew: boolean): Row {
    let out: Row = { ...t };
    if (isNew || has(p, 'titulo')) {
      const n = text(p.titulo, 300);
      if (!n) throw fail('Le falta el título.');
      out.title = n;
    }
    if (has(p, 'prioridad')) out.priority = option(PRIORITY, p.prioridad, 'La prioridad');
    if (has(p, 'inicio')) out.startDate = day(p.inicio);
    if (has(p, 'vence')) out.dueDate = day(p.vence);
    if (has(p, 'descripcion')) out.description = text(p.descripcion, 10_000);
    if (has(p, 'lista')) {
      const before = [...list(t.checklist)];
      out.checklist = list(p.lista).slice(0, 100).map((x) => {
        const body = text(x?.texto, 300);
        if (!body) throw fail('A un paso de la lista le falta el texto.');
        const i = before.findIndex((c) => norm(c.text) === norm(body));
        const old = i >= 0 ? before.splice(i, 1)[0] : { id: crmId('chk'), done: false };
        return { ...old, text: body, done: x.hecho === undefined ? old.done === true : x.hecho === true };
      });
    }
    if (has(p, 'precio_fijo')) {
      const value = amount(p.precio_fijo ?? 0, 'El precio cerrado');
      const doc = value !== (Number(t.value) || 0) ? billedDocOf(t, w) : null;
      if (doc) throw fail(`Esa tarea ya está en ${docName(doc, w)}: su precio no se cambia.`);
      out.value = value;
    }
    if (has(p, 'tarifa')) out.rate = p.tarifa === null ? null : amount(p.tarifa, 'La tarifa');
    if (has(p, 'moneda')) out.currency = p.moneda ? currency(p.moneda) : '';
    if (has(p, 'repeticion')) out.recurrence = option(REPEAT, p.repeticion, 'La repetición');
    if (has(p, 'avisos')) out.notifyMode = option(NOTICES, p.avisos, '«avisos»');
    if (has(p, 'estado')) out = setTaskStatus(out, option(TASK_STATUS, p.estado, 'El estado'), w);
    return out;
  }
  function newTask(w: Work, projectId: string, parentId: string, conn: Conn): Row {
    const space = byId(w.projects, projectId)?.spaceId;
    return { id: crmId('tsk'), num: nextNum(w, projectId), projectId, parentId, title: '', status: 'todo', priority: '', startDate: '', dueDate: '', value: 0, rate: null, description: '', checklist: [], comments: [], links: [], refs: [], cover: null, order: nextOrder(w, 'todo'), doneAt: '', invoiceId: '', ...(space ? { spaceId: space } : {}), ...origin(conn), createdAt: nowIso() };
  }
  /** Pasa la tarea y sus subtareas a otro proyecto (`move_task`): número nuevo y la clave vieja recordada. */
  function moveTask(w: Work, task: Row, projectId: string): { tasks: Row[]; time: Row[] } {
    const space = byId(w.projects, projectId)?.spaceId;
    const tasks: Row[] = [];
    const time: Row[] = [];
    for (const t of familyOf(w, task)) {
      if (str(t.projectId) === projectId) continue;
      const old = taskKey(t, w);
      const moved: Row = { ...t, projectId, num: nextNum(w, projectId), ...(old ? { oldKeys: [...new Set([...list(t.oldKeys).map(String), old])].slice(-10) } : {}), ...(space ? { spaceId: space } : {}), updatedAt: nowIso() };
      for (const e of w.time) if (e.taskId === t.id && !billedDocOf(e, w)) time.push({ ...e, projectId, ...(space ? { spaceId: space } : {}), updatedAt: nowIso() });
      tasks.push(moved);
      w.tasks = w.tasks.map((x) => (x.id === moved.id ? moved : x));
    }
    return { tasks, time };
  }

  // ── Horas ──

  const entryTitle = (e: Row, w: Work) => {
    const t = byId(w.tasks, e.taskId);
    return t ? taskName(t, w) : str(e.note) || 'Sin tarea';
  };
  function entryLine(e: Row, w: Work): string {
    const p = byId(w.projects, e.projectId);
    const doc = billedDocOf(e, w);
    const value = entryValue(e, w);
    const t = byId(w.tasks, e.taskId);
    const status = e.running ? (e.resumedAt ? 'en marcha' : 'en pausa') : e.billable === false ? 'no facturable' : isFixed(t) ? 'a precio cerrado' : doc ? `en ${docName(doc, w)}` : 'por facturar';
    return [e.date, durationText(entryMinutes(e)), p ? projectCode(p) : 'sin proyecto', entryTitle(e, w), t && e.note ? e.note : '', value ? money(value, projectCurrency(p, w)) : '', status].filter(Boolean).join(' · ') + ` · id ${e.id}`;
  }
  /** Dónde van unas horas: la tarea manda sobre el proyecto. */
  function entryPlace(p: Row, w: Work): Row {
    const t = p.tarea ? findTask(w, p.tarea) : null;
    const pr = t?.projectId ? byId(w.projects, t.projectId) : p.proyecto ? findProject(w, p.proyecto) : null;
    const space = pr?.spaceId || t?.spaceId;
    return { taskId: t?.id ?? '', projectId: pr?.id ?? '', ...(space ? { spaceId: space } : {}) };
  }
  function minutesOf(v: unknown): number {
    const m = parseDuration(v);
    if (!m) throw fail('Escribe cuánto tiempo: «1:30», «90 min», «2 h» o «1,5».');
    if (m > 24 * 60) throw fail('Un registro no pasa de 24 horas.');
    return m;
  }
  function notBilled(e: Row, w: Work) {
    const doc = billedDocOf(e, w);
    if (doc) throw fail(`Esas horas ya están en ${docName(doc, w)}: no se cambian.`);
    if (e.running) throw fail('Es el temporizador en marcha: páralo antes con temporizador.');
  }
  /** Para el temporizador (`stop_timer`): menos de un minuto no se guarda. */
  function stopOps(e: Row): { ops: Row[]; minutes: number } {
    const ms = elapsedMs(e);
    if (ms < 60_000) return { ops: [remove('crm_time_entries', e.id)], minutes: 0 };
    const minutes = Math.round(ms / 60_000);
    return { ops: [upsert('crm_time_entries', { ...e, running: false, end: nowIso(), minutes, accMs: 0, resumedAt: '', updatedAt: nowIso() })], minutes };
  }

  // ── Lo que hace cada herramienta ──

  async function run(name: string, args: Row, conn: Conn): Promise<Row | null> {
    if (!TRABAJO_TOOLS.some((t) => t.name === name) && !(name === 'borrar' && ['proyecto', 'tarea', 'horas'].includes(args.tipo))) return null;
    const today = ctx.today();
    const w = await loadWork(ctx);
    w.hideDocs = !ctx.can(conn, 'documentos:leer');
    const inSpace = (id: unknown, key: unknown) => !key || id === findSpace(w.spaces, key).id;
    switch (name) {
      case 'ver_proyectos': {
        const status = args.estado ? option(PROJECT_STATUS, args.estado, 'El estado') : '';
        const customer = args.cliente ? find(w.customers, args.cliente, 'cliente').id : '';
        const k = norm(args.buscar);
        const all = w.projects.filter((p) => (!customer || p.customerId === customer) && inSpace(p.spaceId, args.espacio) && (!k || [p.name, projectCode(p), p.description].some((x) => norm(x).includes(k))));
        const rows = all.filter((p) => (status ? (p.status || 'pending') === status : p.status !== 'completed')).sort((a, b) => (str(a.dueDate) || '9999').localeCompare(str(b.dueDate) || '9999') || str(a.name).localeCompare(str(b.name), 'es'));
        const closed = status ? 0 : all.length - rows.length;
        return reply(`${rows.length ? `${rows.length} proyectos:\n${rows.map((p) => projectLine(p, w)).join('\n')}` : 'No hay proyectos con eso.'}${closed ? `\nHay ${closed} completados: pídelos con estado = completado.` : ''}`);
      }
      case 'ver_proyecto': {
        const p = findProject(w, args.proyecto);
        const cur = projectCurrency(p, w);
        const tasks = w.tasks.filter((t) => t.projectId === p.id);
        const entries = w.time.filter((e) => e.projectId === p.id);
        const pending = unbilledWork(p, w, 'all', today);
        const pendingValue = round2(pending.entries.reduce((s, e) => s + entryValue(e, w), 0) + pending.tasks.reduce((s, t) => s + (Number(t.value) || 0), 0));
        const earned = round2(entries.reduce((s, e) => s + entryValue(e, w), 0) + tasks.filter((t) => t.status === 'done' && isFixed(t)).reduce((s, t) => s + (Number(t.value) || 0), 0));
        const out: Row = {
          id: p.id, clave: projectCode(p), nombre: p.name, cliente: customerName(w, p.customerId) || null, espacio: spaceName(w, p.spaceId) || null, estado: PROJECT_LABEL[p.status] ?? 'Pendiente', descripcion: p.description || null,
          moneda: cur, presupuesto: Number(p.budget) || 0, tarifa: Number(p.rate) || 0, inicio: p.startDate || null, entrega: p.dueDate || null, avisos: keyOf(NOTICES, p.notifyMode),
          etapas: list(p.stages).map((s) => ({ nombre: s.name, hecha: s.done === true })),
          tareas: [...tasks].sort((a, b) => Number(a.num) - Number(b.num)).map((t) => taskLine(t, w)),
          horas: { total: durationText(entries.reduce((s, e) => s + entryMinutes(e), 0)), valor_del_trabajo: earned, por_facturar: durationText(pending.entries.reduce((s, e) => s + entryMinutes(e), 0)), tareas_a_precio_cerrado_por_facturar: pending.tasks.length, importe_por_facturar: pendingValue },
          ultimos_cambios: list(p.log).slice(0, 10).map((l) => `${str(l.at).slice(0, 10)} · ${l.text}`),
        };
        if (ctx.can(conn, 'documentos:leer')) {
          const docs = w.docs.filter((d) => d.projectId === p.id);
          const count = docs.filter((d) => d.type === 'invoice' && d.status !== 'draft' && d.status !== 'void');
          const sums: Row = {};
          for (const d of count) {
            const t = docTotals(d);
            const m = (sums[d.currency] ??= { facturado: 0, cobrado: 0, pendiente: 0 });
            m.facturado = round2(m.facturado + t.total);
            m.cobrado = round2(m.cobrado + t.paid);
            m.pendiente = round2(m.pendiente + t.due);
          }
          out.documentos = docs.map((d) => `${d.number || 'borrador'} · ${money(docTotals(d).total, d.currency)} · id ${d.id}`);
          out.facturas_por_moneda = sums;
        }
        return json(out);
      }
      case 'crear_proyectos': {
        const skipped: string[] = [];
        const made: { p: Row; tasks: Row[] }[] = [];
        await every(args.proyectos, 20, 'proyectos', (x) => {
          const p = toProject(x, w, conn);
          const dup = w.projects.find((y) => y.status !== 'completed' && y.customerId === p.customerId && norm(y.name) === norm(p.name));
          if (dup) return void skipped.push(`${dup.name} (ya es ${projectCode(dup)})`);
          const titles = has(x, 'tareas') ? list(x.tareas).map((t) => text(t, 300)).filter(Boolean) : PROJECT_TEMPLATES[x.plantilla]?.tasks ?? [];
          if (titles.length > 40) throw fail('Como mucho 40 tareas al crear un proyecto.');
          w.projects = [...w.projects, p];
          const tasks = titles.map((title, i) => {
            const t = { ...newTask(w, p.id, '', conn), title, order: (i + 1) * 10, updatedAt: nowIso() };
            w.tasks = [...w.tasks, t];
            return t;
          });
          made.push({ p, tasks });
        });
        // Cada proyecto va junto con sus tareas.
        for (const m of made) await push([upsert('crm_projects', m.p), ...m.tasks.map((t) => upsert('crm_tasks', t))]);
        const tail = skipped.length ? `\nYa existían (usa editar_proyecto): ${skipped.join(', ')}.` : '';
        return reply(made.length ? `Creados ${made.length} proyectos (llegan al escritorio y al teléfono al sincronizar):\n${made.map((m) => projectLine(m.p, w)).join('\n')}${tail}` : `No había proyectos nuevos.${tail}`);
      }
      case 'editar_proyecto': {
        const prev = findProject(w, args.proyecto);
        const next = toProject(changes(args), w, conn, prev);
        const ops = [upsert('crm_projects', next)];
        if (str(next.spaceId) !== str(prev.spaceId)) {
          // Sus tareas y sus horas guardan su espacio: van con él (`set_project_space`).
          const move = (x: Row): Row => {
            const y: Row = { ...x, updatedAt: nowIso() };
            if (next.spaceId) y.spaceId = next.spaceId;
            else delete y.spaceId;
            return y;
          };
          ops.push(...w.tasks.filter((t) => t.projectId === prev.id).map((t) => upsert('crm_tasks', move(t))));
          ops.push(...w.time.filter((e) => e.projectId === prev.id).map((e) => upsert('crm_time_entries', move(e))));
        }
        await push(ops);
        return reply(`Actualizado: ${projectLine(next, w)}`);
      }
      case 'marcar_etapa': {
        const prev = findProject(w, args.proyecto);
        const stages = list(prev.stages);
        const key = String(args.etapa ?? '').trim();
        const i = /^\d+$/.test(key) ? Number(key) - 1 : stages.findIndex((s) => norm(s.name) === norm(key));
        if (!stages[i]) throw fail(`${prev.name} no tiene la etapa «${key}»: ${stages.map((s, n) => `${n + 1}. ${s.name}`).join(', ') || 'no tiene ninguna'}.`);
        const want = args.hecha !== false;
        if ((stages[i].done === true) === want) return reply(`La etapa «${stages[i].name}» ya estaba ${want ? 'completada' : 'abierta'}.`);
        const next = { ...toggleStage(prev, i), updatedAt: nowIso() };
        await push([upsert('crm_projects', next)]);
        return reply(`Etapa «${stages[i].name}» ${want ? 'completada' : 'reabierta'}: ${projectLine(next, w)}`);
      }
      case 'ver_tareas': {
        const project = args.proyecto ? findProject(w, args.proyecto).id : '';
        const status = args.estado ? option(TASK_STATUS, args.estado, 'El estado') : '';
        const until = args.vence_hasta ? day(args.vence_hasta) : '';
        const k = norm(args.buscar);
        const rows = w.tasks
          .filter((t) => (!project || t.projectId === project) && (status ? t.status === status : t.status !== 'done') && (!args.prioridad || str(t.priority) === option(PRIORITY, args.prioridad, 'La prioridad')) && (!until || (t.dueDate && t.dueDate <= until)) && inSpace(byId(w.projects, t.projectId)?.spaceId || t.spaceId, args.espacio) && (!k || [t.title, t.description, taskKey(t, w)].some((x) => norm(x).includes(k))))
          .sort((a, b) => (str(a.dueDate) || '9999').localeCompare(str(b.dueDate) || '9999') || (Number(a.order) || 0) - (Number(b.order) || 0));
        return reply(rows.length ? `${rows.length} tareas:\n${rows.slice(0, 300).map((t) => taskLine(t, w)).join('\n')}` : 'No hay tareas con eso.');
      }
      case 'ver_tarea': {
        const t = findTask(w, args.tarea);
        const p = byId(w.projects, t.projectId);
        const entries = w.time.filter((e) => e.taskId === t.id);
        const doc = billedDocOf(t, w);
        const relations: string[] = [];
        for (const l of list(t.links)) {
          const other = byId(w.tasks, l.to);
          if (other && RELATIONS[l.type]) relations.push(`${RELATIONS[l.type][0]} ${taskName(other, w)}`);
        }
        for (const x of w.tasks) for (const l of list(x.links)) if (l.to === t.id && RELATIONS[l.type]) relations.push(`${RELATIONS[l.type][1]} ${taskName(x, w)}`);
        const parent = byId(w.tasks, t.parentId);
        return json({
          id: t.id, clave: taskKey(t, w) || null, titulo: t.title, proyecto: p ? `${projectCode(p)} · ${p.name}` : null, espacio: spaceName(w, p?.spaceId || t.spaceId) || null, madre: parent ? taskName(parent, w) : null,
          estado: TASK_LABEL[t.status] ?? 'Por hacer', prioridad: PRIORITY_LABEL[t.priority] ?? null, inicio: t.startDate || null, vence: t.dueDate || null, terminada: t.doneAt ? str(t.doneAt).slice(0, 10) : null, descripcion: t.description || null,
          lista: list(t.checklist).map((c) => ({ texto: c.text, hecho: c.done === true })), subtareas: w.tasks.filter((x) => x.parentId === t.id).map((x) => taskLine(x, w)), relaciones: relations,
          comentarios: list(t.comments).map((c) => ({ fecha: str(c.at).slice(0, 10), texto: c.text })),
          precio_fijo: isFixed(t) ? Number(t.value) : null, tarifa: taskRate(t, w), moneda: taskCurrency(t, w), repeticion: keyOf(REPEAT, t.recurrence), avisos: keyOf(NOTICES, t.notifyMode), horas: entries.map((e) => entryLine(e, w)), tiempo: durationText(entries.reduce((s, e) => s + entryMinutes(e), 0)),
          valor: isFixed(t) ? Number(t.value) : round2(entries.reduce((s, e) => s + entryValue(e, w), 0)), factura: doc ? docName(doc, w) : null,
        });
      }
      case 'crear_tareas': {
        const skipped: string[] = [];
        const made: Row[] = [];
        await every(args.tareas, 60, 'tareas', (x) => {
          const parent = x.madre ? findTask(w, x.madre) : null;
          const project = x.proyecto ? findProject(w, x.proyecto) : null;
          if (parent && project && str(parent.projectId) !== project.id) throw fail('La subtarea tiene que ir en el proyecto de su tarea madre.');
          const projectId = project?.id ?? str(parent?.projectId);
          let t = taskFields(x, newTask(w, projectId, parent?.id ?? '', conn), w, true);
          if (!projectId && x.espacio) t.spaceId = findSpace(w.spaces, x.espacio).id;
          else if (!projectId && parent?.spaceId) t.spaceId = parent.spaceId;
          const dup = w.tasks.find((y) => y.status !== 'done' && str(y.projectId) === projectId && str(y.parentId) === str(t.parentId) && norm(y.title) === norm(t.title) && str(y.dueDate) === str(t.dueDate));
          if (dup) return void skipped.push(taskName(dup, w));
          t = { ...t, updatedAt: nowIso() };
          w.tasks = [...w.tasks, t];
          made.push(t);
        });
        if (made.length) await push(made.map((t) => upsert('crm_tasks', t)));
        const tail = skipped.length ? `\nYa estaban abiertas (usa editar_tarea): ${skipped.join(', ')}.` : '';
        return reply(made.length ? `Creadas ${made.length} tareas (llegan al escritorio y al teléfono al sincronizar):\n${made.map((t) => taskLine(t, w)).join('\n')}${tail}` : `No había tareas nuevas.${tail}`);
      }
      case 'editar_tarea': {
        const c = changes(args);
        const prev = findTask(w, args.tarea);
        let next = taskFields(c, prev, w, false);
        const ops: Row[] = [];
        if (has(c, 'proyecto')) {
          const projectId = c.proyecto ? findProject(w, c.proyecto).id : '';
          if (projectId !== str(prev.projectId)) {
            w.tasks = w.tasks.map((x) => (x.id === next.id ? next : x));
            const moved = moveTask(w, next, projectId);
            next = moved.tasks[0];
            // Una subtarea que se va a otro proyecto deja de colgar de su madre.
            if (next.parentId && str(byId(w.tasks, next.parentId)?.projectId) !== projectId) next = { ...next, parentId: '' };
            ops.push(...moved.tasks.slice(1).map((t) => upsert('crm_tasks', t)), ...moved.time.map((e) => upsert('crm_time_entries', e)));
          }
        }
        if (has(c, 'madre')) {
          const parent = c.madre ? findTask(w, c.madre) : null;
          if (parent && familyOf(w, next).some((t) => t.id === parent.id)) throw fail('Una tarea no puede colgar de sí misma ni de una de sus subtareas.');
          if (parent && str(parent.projectId) !== str(next.projectId)) throw fail('La subtarea tiene que ir en el proyecto de su tarea madre.');
          next = { ...next, parentId: parent?.id ?? '' };
        }
        if (has(c, 'espacio')) {
          if (next.projectId) throw fail('El espacio de una tarea es el de su proyecto: cambia el del proyecto.');
          next = { ...next };
          if (c.espacio) next.spaceId = findSpace(w.spaces, c.espacio).id;
          else delete next.spaceId;
        }
        next = { ...next, updatedAt: nowIso() };
        w.tasks = w.tasks.map((x) => (x.id === next.id ? next : x));
        // Una que se repite, al terminarla, deja puesta la siguiente (`on_task_status_changed`).
        let after: Row | null = null;
        if (next.status === 'done' && prev.status !== 'done' && next.recurrence) {
          const { parentId: _p, ...fresh } = newTask(w, str(next.projectId), '', conn);
          after = {
            ...fresh, parentId: '', title: next.title, description: str(next.description), priority: str(next.priority), dueDate: nextRepeat(str(next.dueDate), next.recurrence, today), recurrence: next.recurrence,
            value: Number(next.value) || 0, rate: next.rate ?? null, currency: str(next.currency), notifyMode: str(next.notifyMode), checklist: list(next.checklist).map((c) => ({ id: crmId('chk'), text: c.text, done: false })),
            ...(!next.projectId && next.spaceId ? { spaceId: next.spaceId } : {}), updatedAt: nowIso(),
          };
          w.tasks = [...w.tasks, after];
          ops.push(upsert('crm_tasks', after));
        }
        await push([upsert('crm_tasks', next), ...ops]);
        return reply(`Actualizada: ${taskLine(next, w)}${after ? `\nCreada la siguiente: ${taskLine(after, w)}` : ''}`);
      }
      case 'comentar_tarea': {
        const body = text(args.texto, 4000);
        if (!body) throw fail('Falta el texto.');
        const t = findTask(w, args.tarea);
        await push([upsert('crm_tasks', { ...t, comments: [...list(t.comments), { id: crmId('com'), text: body, at: nowIso() }], updatedAt: nowIso() })]);
        return reply(`Comentario añadido en ${taskName(t, w)}.`);
      }
      case 'relacionar_tareas': {
        const kind = option(RELATION_KIND, args.tipo, 'El tipo');
        const a = findTask(w, args.tarea);
        const b = findTask(w, args.con);
        if (a.id === b.id) throw fail('Es la misma tarea.');
        // «Bloqueada por» se guarda en la otra, como «bloquea a».
        const [owner, other, type] = kind === 'blockedBy' ? [b, a, 'blocks'] : [a, b, kind];
        const same = (x: Row, y: Row) => (l: Row) => l.type === type && l.to === y.id && x.id !== y.id;
        if (args.quitar === true) {
          const holder = list(owner.links).some(same(owner, other)) ? [owner, other] : type !== 'blocks' && list(other.links).some(same(other, owner)) ? [other, owner] : null;
          if (!holder) throw fail('Esas tareas no tienen esa relación.');
          await push([upsert('crm_tasks', { ...holder[0], links: list(holder[0].links).filter((l) => !(l.type === type && l.to === holder[1].id)), updatedAt: nowIso() })]);
          return reply(`Quitada la relación entre ${taskName(a, w)} y ${taskName(b, w)}.`);
        }
        if (list(owner.links).some(same(owner, other)) || (type !== 'blocks' && list(other.links).some(same(other, owner)))) return reply('Ya estaban relacionadas así.');
        await push([upsert('crm_tasks', { ...owner, links: [...list(owner.links), { id: crmId('lnk'), type, to: other.id }], updatedAt: nowIso() })]);
        return reply(`${taskName(owner, w)} ${norm(RELATIONS[type][0])} ${taskName(other, w)}.`);
      }
      case 'ver_horas': {
        const task = args.tarea ? findTask(w, args.tarea).id : '';
        const project = args.proyecto ? findProject(w, args.proyecto).id : '';
        const free = args.por_facturar === true;
        const from = args.desde ? day(args.desde) : free || task ? '' : periodRange('30d', today)[0];
        const to = args.hasta ? day(args.hasta) : '';
        const rows = w.time
          .filter((e) => !e.running && (!task || e.taskId === task) && (!project || e.projectId === project) && (!from || str(e.date) >= from) && (!to || str(e.date) <= to) && (!free || isUnbilled(e, w)))
          .sort((a, b) => str(b.date).localeCompare(str(a.date)) || str(b.createdAt).localeCompare(str(a.createdAt)));
        const sums: Row = {};
        for (const e of rows) {
          const cur = projectCurrency(byId(w.projects, e.projectId), w);
          sums[cur] = round2((sums[cur] ?? 0) + entryValue(e, w));
        }
        const total = `${durationText(rows.reduce((s, e) => s + entryMinutes(e), 0))} · ${Object.entries(sums).map(([cur, v]) => money(v as number, cur)).join(' + ') || money(0, w.base)}`;
        const timer = runningEntry(w);
        const head = timer ? `Temporizador: ${entryLine(timer, w)}\n` : '';
        return reply(`${head}${rows.length ? `${rows.length} registros${from ? ` desde ${from}` : ''}${to ? ` hasta ${to}` : ''}: ${total}\n${rows.slice(0, 300).map((e) => entryLine(e, w)).join('\n')}` : 'No hay horas con eso.'}`);
      }
      case 'apuntar_horas': {
        const skipped: string[] = [];
        const made: Row[] = [];
        await every(args.horas, 50, 'registros de horas', (x) => {
          if (!x.tarea && !x.proyecto) throw fail('Dime en qué tarea o en qué proyecto.');
          const e: Row = { id: crmId('tim'), ...entryPlace(x, w), note: text(x.nota, 500), date: day(x.fecha) || today, start: '', end: '', minutes: minutesOf(x.tiempo), running: false, accMs: 0, resumedAt: '', rate: given(x.tarifa) ? amount(x.tarifa, 'La tarifa') || null : null, billable: x.facturable !== false, invoiceId: '', ...origin(conn), createdAt: nowIso(), updatedAt: nowIso() };
          const twin = [...w.time, ...made].find((y) => !y.running && str(y.taskId) === e.taskId && str(y.projectId) === e.projectId && y.date === e.date && Number(y.minutes) === e.minutes && str(y.note) === e.note);
          if (twin && args.repetir !== true) return void skipped.push(entryLine(twin, w));
          made.push(e);
        });
        if (made.length) await push(made.map((e) => upsert('crm_time_entries', e)));
        const tail = skipped.length ? `\nYa estaban apuntadas (si son otras, manda repetir = true):\n${skipped.join('\n')}` : '';
        return reply(made.length ? `Apuntadas ${durationText(made.reduce((s, e) => s + e.minutes, 0))}:\n${made.map((e) => entryLine(e, w)).join('\n')}${tail}` : `No había horas nuevas.${tail}`);
      }
      case 'editar_horas': {
        const c = changes(args);
        const prev = w.time.find((e) => e.id === args.id);
        if (!prev) throw fail('No hay ningún registro de horas con ese id.');
        notBilled(prev, w);
        const next: Row = { ...prev };
        // Con solo el proyecto, si es el mismo, la tarea se queda.
        if (has(c, 'tarea') || (has(c, 'proyecto') && (c.proyecto ? findProject(w, c.proyecto).id : '') !== str(prev.projectId))) {
          delete next.spaceId;
          Object.assign(next, entryPlace({ tarea: c.tarea, proyecto: has(c, 'proyecto') ? c.proyecto : prev.projectId }, w));
        }
        if (has(c, 'fecha')) next.date = day(c.fecha) || prev.date;
        if (has(c, 'tiempo')) next.minutes = minutesOf(c.tiempo);
        if (has(c, 'nota')) next.note = text(c.nota, 500);
        if (has(c, 'tarifa')) next.rate = given(c.tarifa) ? amount(c.tarifa, 'La tarifa') || null : null;
        if (has(c, 'facturable')) next.billable = c.facturable !== false;
        next.updatedAt = nowIso();
        await push([upsert('crm_time_entries', next)]);
        return reply(`Corregidas: ${entryLine(next, w)}`);
      }
      case 'temporizador': {
        if (!TIMER.includes(args.accion)) throw fail(`La acción tiene que ser: ${TIMER.join(', ')}.`);
        const e = runningEntry(w);
        const ops: Row[] = [];
        if (args.accion === 'empezar') {
          const stopped = e ? stopOps(e) : null;
          const now = nowIso();
          const next: Row = { id: crmId('tim'), ...entryPlace(args, w), note: text(args.nota, 500), date: today, start: now, end: '', minutes: 0, running: true, accMs: 0, resumedAt: now, rate: null, billable: true, invoiceId: '', ...origin(conn), createdAt: now, updatedAt: now };
          await push([...(stopped?.ops ?? []), upsert('crm_time_entries', next)]);
          return reply(`Temporizador en marcha: ${entryTitle(next, w)}.${stopped?.minutes ? ` Se guardaron ${durationText(stopped.minutes)} de lo anterior (${entryTitle(e!, w)}).` : ''}`);
        }
        if (!e) throw fail('No hay ningún temporizador en marcha.');
        if (args.accion === 'pausar') {
          if (!e.resumedAt) return reply('Ya estaba en pausa.');
          ops.push(upsert('crm_time_entries', { ...e, accMs: elapsedMs(e), resumedAt: '', updatedAt: nowIso() }));
        } else if (args.accion === 'seguir') {
          if (e.resumedAt) return reply('Ya estaba en marcha.');
          ops.push(upsert('crm_time_entries', { ...e, resumedAt: nowIso(), updatedAt: nowIso() }));
        } else if (args.accion === 'descartar') {
          ops.push(remove('crm_time_entries', e.id));
        } else {
          const stopped = stopOps(e);
          await push(stopped.ops);
          return reply(stopped.minutes ? `Guardadas ${durationText(stopped.minutes)} en ${entryTitle(e, w)}.` : 'Era menos de un minuto: no se guardó.');
        }
        await push(ops);
        return reply({ pausar: 'En pausa', seguir: 'En marcha otra vez', descartar: 'Descartado' }[args.accion as string] + `: ${entryTitle(e, w)} (${durationText(entryMinutes(e))}).`);
      }
      case 'facturar_horas': {
        const p = findProject(w, args.proyecto);
        const space = byId(w.spaces, p.spaceId);
        if (space && space.invoicing === false) throw fail(`${space.key || space.name} no factura desde la app: solo lleva tareas y horas.`);
        const customer = byId(w.customers, p.customerId);
        if (!customer) throw fail('Ese proyecto no tiene cliente: ponlo con editar_proyecto.');
        const period = args.periodo ? option(PERIODS, args.periodo, 'El periodo') : 'all';
        const group = args.agrupar ? option(GROUPS, args.agrupar, 'Agrupar') : 'task';
        const { entries, tasks } = unbilledWork(p, w, period, today);
        if (!entries.length && !tasks.length) throw fail(`${p.name} no tiene nada por facturar${period === 'all' ? '' : ' en ese periodo'}.`);
        // Todo en una sola operación: la factura y lo que entra en ella, para no facturar dos veces.
        if (entries.length + tasks.length + 1 > MAX_OPS) throw fail(`Son ${entries.length + tasks.length} registros, más de los que caben de una vez (${MAX_OPS - 1}): factura por periodos.`);
        const templates = await store(ctx).load('crm_paytemplates');
        const billing = space ? billingProfileFor(space, customer) : null;
        const doc: Row = {
          ...newDoc(w.s, templates, 'invoice', customer, today),
          currency: projectCurrency(p, w), projectId: p.id, ...(p.spaceId ? { spaceId: p.spaceId } : {}), customer: billing ? docCustomerWith(snapshotCustomer(customer), billing) : snapshotCustomer(customer),
          items: billLines(p, w, entries, tasks, group), ...origin(conn), createdAt: nowIso(), updatedAt: nowIso(),
        };
        const mark = (x: Row) => ({ ...x, invoiceId: doc.id, updatedAt: nowIso() });
        await push([upsert('crm_docs', doc), ...entries.map((e) => upsert('crm_time_entries', mark(e))), ...tasks.map((t) => upsert('crm_tasks', mark(t)))]);
        return reply(`Factura en borrador de ${p.name}: ${durationText(entries.reduce((s, e) => s + entryMinutes(e), 0))}${tasks.length ? ` y ${tasks.length} tareas a precio cerrado` : ''}, total ${money(docTotals(doc).total, doc.currency)} · id ${doc.id}. Revísala con ver_documento; emitirla es aparte, cuando el dueño lo pida. Si se borra el borrador, las horas vuelven a quedar por facturar.`);
      }
      case 'borrar': {
        if (args.confirmado !== true) throw fail('Solo se borra si el dueño lo pidió y lo confirmó: entonces manda confirmado = true.');
        ctx.need(conn, 'trabajo:escribir');
        if (args.tipo === 'horas') {
          const e = w.time.find((x) => x.id === args.id);
          if (!e) throw fail('No hay ningún registro de horas con ese id.');
          notBilled(e, w);
          await push([remove('crm_time_entries', e.id)]);
          return reply(`Quitadas ${durationText(entryMinutes(e))} de ${entryTitle(e, w)}. Se puede recuperar desde Supabase.`);
        }
        if (args.tipo === 'tarea') {
          const t = findTaskByKey(w, args.id) ?? byId(w.tasks, args.id);
          if (!t) throw fail('No hay ninguna tarea con ese id o esa clave.');
          const gone = familyOf(w, t);
          const ids = new Set(gone.map((x) => x.id));
          const billed = gone.find((x) => billedDocOf(x, w));
          if (billed) throw fail(`${taskName(billed, w)} ya está en ${docName(billedDocOf(billed, w)!, w)}: no se borra.`);
          const p = byId(w.projects, t.projectId);
          const ops: Row[] = [];
          // Como las apps: sus horas se quedan en el proyecto, sin tarea, y las relaciones con ella se quitan.
          ops.push(...w.time.filter((e) => ids.has(e.taskId)).map((e) => upsert('crm_time_entries', { ...e, taskId: '', updatedAt: nowIso() })));
          ops.push(...w.tasks.filter((x) => !ids.has(x.id) && list(x.links).some((l) => ids.has(l.to))).map((x) => upsert('crm_tasks', { ...x, links: list(x.links).filter((l) => !ids.has(l.to)), updatedAt: nowIso() })));
          if (p) ops.push(upsert('crm_projects', { ...logProject(p, 'task-deleted', `Se eliminó la tarea «${str(t.title).trim() || 'Sin título'}»`), updatedAt: nowIso() }));
          ops.push(...gone.map((x) => remove('crm_tasks', x.id)));
          await push(ops);
          return reply(`Quitada ${taskName(t, w)}${gone.length > 1 ? ` con ${gone.length - 1} subtareas` : ''}. Sus horas siguen en el proyecto. Se puede recuperar desde Supabase.`);
        }
        const p = byId(w.projects, args.id) ?? w.projects.find((x) => projectCode(x) === String(args.id ?? '').trim().toUpperCase());
        if (!p) throw fail('No hay ningún proyecto con ese id o esa clave.');
        const docs = w.docs.filter((d) => d.projectId === p.id);
        const issued = docs.filter((d) => d.status !== 'draft' || d.number);
        if (issued.length) throw fail(`${p.name} tiene ${issued.length} documentos emitidos: no se borra. Márcalo como completado con editar_proyecto.`);
        const pages = (await store(ctx).load('crm_pages')).filter((x) => x.projectId === p.id);
        const tasks = w.tasks.filter((t) => t.projectId === p.id);
        const time = w.time.filter((e) => e.projectId === p.id);
        // Como las apps: se van sus tareas y sus horas; los borradores y las páginas se quedan sin proyecto.
        await push([
          ...docs.map((d) => upsert('crm_docs', { ...d, projectId: '', updatedAt: nowIso() })),
          ...pages.map((x) => upsert('crm_pages', { ...x, projectId: '', updatedAt: nowIso() })),
          ...time.map((e) => remove('crm_time_entries', e.id)),
          ...tasks.map((t) => remove('crm_tasks', t.id)),
          remove('crm_projects', p.id),
        ]);
        return reply(`Quitado el proyecto ${projectCode(p)} · ${p.name}, con ${tasks.length} tareas y ${time.length} registros de horas. Se puede recuperar desde Supabase.`);
      }
    }
    return null;
  }

  return { run };
}
