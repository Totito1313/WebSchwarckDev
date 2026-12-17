// Documentos de ejemplo: /documento/#ejemplo-factura, -cotizacion, -propuesta y -recibo.
//
// Se pintan con el mismo visor que abre un cliente de verdad, pero con datos
// inventados: no pasan por el servidor y, si se firman, no se guarda nada.
// Los enseña el panel (Negocio › Documentos en línea).

const day = (n) => {
  const d = new Date();
  d.setDate(d.getDate() + n);
  return d.toLocaleDateString('en-CA');
};
const row = (fields, i) => ({ id: `i${i}`, qty: 1, unit: '', ...fields });
const block = (kind, fields) => ({ id: kind, kind, ...fields });

const FROM = { name: 'Schwarck Studio', signature: 'Schwarck Studio', email: 'soporte@schwarckdev.com', website: 'schwarckdev.com', address: 'Caracas, Venezuela' };
const CUSTOMER = { name: 'Elena Marín', company: 'Panadería La Espiga', email: 'elena@laespiga.example', phone: '+58 412 555 01 23', address: 'Av. Principal 24, Caracas' };
const STYLE = { layout: 'clean', font: 'inter', accent: 'ink', cover: 'none', logoSize: 52 };
const PAYMENT = {
  name: 'Transferencia en dólares',
  fields: [
    { label: 'Banco', value: 'Banco de ejemplo' },
    { label: 'Titular', value: 'Schwarck Studio' },
    { label: 'Cuenta', value: '0000 1234 5678' },
  ],
  link: 'https://schwarckdev.com/',
};

const make = {
  factura: () => ({
    type: 'invoice', number: 'FAC-2026-0024', status: 'sent', currency: 'USD', issueDate: day(-3), dueDate: day(12),
    style: STYLE, from: FROM, customer: CUSTOMER, payment: PAYMENT,
    items: [
      { name: 'Página web con pedidos', description: 'Diseño, desarrollo y puesta en marcha', price: 980 },
      { name: 'Gestión de redes', description: '12 publicaciones al mes, con diseño y textos', qty: 2, unit: 'mes', price: 240 },
      { name: 'Sesión de fotos', description: '20 fotos editadas de productos', price: 160 },
    ].map(row),
    discount: { type: 'percent', value: 5 }, tax: { label: 'IVA', rate: 16 },
    payments: [{ id: 'p1', amount: 600, date: day(-2) }],
    notes: 'Gracias por tu confianza. Si tienes dudas sobre esta factura, responde al correo donde la recibiste.',
  }),
  cotizacion: () => ({
    type: 'quote', number: 'COT-2026-0041', status: 'sent', currency: 'USD', issueDate: day(-1), validUntil: day(14),
    style: STYLE, from: FROM, customer: CUSTOMER, payment: null,
    items: [
      { name: 'Identidad de marca', description: 'Logo, colores, tipografía y manual de uso', price: 540 },
      { name: 'Empaques', description: 'Diseño de bolsas y etiquetas para 6 productos', qty: 6, unit: 'ud', price: 45 },
      { name: 'Lanzamiento en redes', description: 'Campaña de dos semanas con 8 piezas', price: 380 },
    ].map(row),
    tax: { label: 'IVA', rate: 16 },
    sections: [{ title: 'Condiciones', body: 'La mitad para empezar y la otra mitad al entregar. Incluye dos rondas de cambios.' }],
  }),
  propuesta: () => ({
    type: 'proposal', number: 'PRO-2026-0012', status: 'sent', currency: 'USD', issueDate: day(-2), validUntil: day(20),
    title: 'La Espiga en tu teléfono: pedidos sin llamadas',
    style: STYLE, from: FROM, customer: CUSTOMER, payment: null,
    items: [
      { name: 'App de pedidos para Android', description: 'Catálogo, carrito y avisos de recogida', price: 2400 },
      { name: 'Panel para el equipo', description: 'Pedidos del día y productos', price: 900 },
    ].map(row),
    blocks: [
      block('intro', { title: 'Introducción', body: 'Hola [nombre]:\n\nTus clientes ya te escriben para apartar el pan. Esta propuesta convierte esos mensajes en pedidos ordenados, con su hora de recogida y sin llamadas.' }),
      block('numbers', { title: 'De un vistazo', items: [{ id: 'n1', value: '6 sem', label: 'De la idea a la tienda', note: '' }, { id: 'n2', value: '2', label: 'Rondas de cambios', note: '' }, { id: 'n3', value: '60 días', label: 'Acompañamiento', note: 'Tras el lanzamiento' }] }),
      block('goals', { title: 'Objetivos', items: [{ id: 'g1', title: 'Pedidos antes de las 8', text: 'El equipo sabe qué hornear al abrir.' }, { id: 'g2', title: 'Clientes que vuelven', text: 'Repetir el último pedido, en dos toques.' }] }),
      block('timeline', { title: 'Calendario', items: [{ id: 't1', when: 'Semana 1', title: 'Diseño', text: 'Pantallas para revisar juntos.' }, { id: 't2', when: 'Semana 4', title: 'Primera versión', text: 'La pruebas en tu teléfono.' }, { id: 't3', when: 'Semana 6', title: 'Lanzamiento', text: 'Publicada y con tu equipo formado.' }] }),
      block('pricing', { title: 'Inversión' }),
    ],
  }),
  recibo: () => ({
    type: 'receipt', number: 'REC-2026-0018', status: 'paid', currency: 'USD', issueDate: day(0), invoiceNumber: 'FAC-2026-0024',
    style: STYLE, from: FROM, customer: CUSTOMER, method: 'Transferencia en dólares', balanceAfter: 1058.31,
    items: [{ name: 'Abono a la factura FAC-2026-0024', price: 600 }].map(row),
    notes: 'Guarda este recibo para tus cuentas.',
  }),
};

/** Lo que contestaría el servidor para ese ejemplo, o null si no existe. */
export function ejemplo(id) {
  const doc = make[id]?.();
  if (!doc) return null;
  const business = { name: FROM.name, logo: '/cliente/icon-192.png' };
  return { doc: { ...doc, updatedAt: new Date().toISOString() }, business, response: { acceptedAt: '', declinedAt: '' }, drawn: null };
}
