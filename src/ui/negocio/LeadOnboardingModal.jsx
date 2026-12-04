// Onboarding 1-clic (F1) en Negocio Web:
// «Lead Ganado → Cliente + Portal en Supabase + Proyecto inicial + Propuesta borrador + Invitación y bienvenida».
import { useState } from 'react';
import { ArrowUpRightFromSquare, Check, Copy, Link as LinkIcon, Rocket } from '@gravity-ui/icons';
import { Button, Card, Chip, Input, Label, Modal, ScrollShadow, TextArea, TextField, toast } from '@heroui/react';
import { find, newDoc, put, state, uid } from '../../negocio-core.js';
import { autoStudioLogin, linkedPortals, must, portalOfCustomer, sb, studioSession } from '../../negocio-puente.js';
import { PROPOSAL_TEMPLATES, applyTemplate } from '../../negocio-propuesta.js';
import { newProject } from '../../negocio-work.js';
import { COLORS, PERMS, permDefault } from '../../portal/brand.js';
import { FUNCTION_URL, SUPABASE_KEY } from '../../portal/config.js';
import { copyText } from '../kit/csv.js';
import { SwitchField } from '../kit/SwitchField.jsx';
import { SelectField } from './fields.jsx';
import { leadName, leadToCustomer, logActivity, setLeadStage } from './domain.js';
import { go } from './store.js';

const ALL_KEYS = PERMS.flatMap(([, list]) => list.map(([k]) => k));
const PRESETS = [
  ['base', 'Estándar', () => ({})],
  [
    'colabora',
    'Colaborar',
    () =>
      Object.fromEntries(
        ALL_KEYS.map((k) => [
          k,
          permDefault(k) || ['content.propose', 'posts.create', 'resources.upload', 'leads.add', 'leads.edit'].includes(k),
        ]),
      ),
  ],
  ['ver', 'Solo ver', () => Object.fromEntries(ALL_KEYS.map((k) => [k, k.endsWith('.view')]))],
  ['todo', 'Todo', () => Object.fromEntries(ALL_KEYS.map((k) => [k, true]))],
];

async function callPortalAdmin(action, body = {}) {
  let s = await studioSession();
  if (!s?.admin) {
    s = await autoStudioLogin();
  }
  const res = await fetch(FUNCTION_URL, {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      apikey: SUPABASE_KEY,
      authorization: `Bearer ${s?.token}`,
    },
    body: JSON.stringify({ action, ...body }),
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(data.error || `Error ${res.status}`);
  return data;
}

function buildShareMessage({ contactName, portalName, studioName, email, password, existed, magicLink }) {
  const first = String(contactName || '').trim().split(/\s+/)[0] || '';
  const studio = studioName || state.settings?.name || 'Schwarck';
  const portalUrl = `${location.origin}/cliente-nuevo/`;
  const lines = [
    `Hola${first ? ` ${first}` : ''}: ¡bienvenido/a! Ya tienes listo tu portal${portalName ? ` de ${portalName}` : ''} con ${studio}.`,
    '',
    `Acceso al portal: ${portalUrl}`,
  ];
  if (email) {
    lines.push(`Correo: ${email}`);
    if (password) lines.push(`Contraseña temporal: ${password}`);
    else if (existed) lines.push('Usa tu contraseña habitual (ya tenías cuenta activa).');
  }
  if (magicLink) {
    lines.push('', 'Entrar directo sin contraseña (caduca en 1 hora):', magicLink);
  }
  lines.push('', 'Ábrelo desde el teléfono, toca «Instalar» y activa las notificaciones para seguir cada avance del proyecto.');
  return lines.join('\n');
}

function waHref(phone, text) {
  const digits = String(phone || '').replace(/\D+/g, '');
  if (digits.length < 7) return '';
  return `https://wa.me/${digits}?text=${encodeURIComponent(text)}`;
}

async function runWebLeadOnboarding(opts) {
  const { lead, onStep } = opts;
  const warnings = [];

  // 1. Marcar como Ganado y convertir a Cliente
  onStep?.('Creando cliente en Negocio…');
  if (lead.stage !== 'won') setLeadStage(lead, 'won');
  const cleanEmail = String(opts.email || '').trim();
  if (cleanEmail && !lead.email) lead.email = cleanEmail;
  const [customer, customerCreated] = leadToCustomer(lead);
  if (cleanEmail && !customer.email) {
    customer.email = cleanEmail;
    put('customers', customer);
  }

  // 2. Proyecto inicial
  let project = null;
  if (opts.createProject) {
    onStep?.('Creando proyecto inicial…');
    project = {
      ...newProject(customer),
      name: String(opts.projectName || '').trim() || lead.interest?.trim() || `${customer.company || customer.name} · Proyecto`,
      status: 'active',
      currency: lead.currency || customer.currency || state.settings.currency || 'USD',
      budget: Number(lead.value) || 0,
      description: lead.interest?.trim() || '',
    };
    put('projects', project);
    logActivity(lead, 'note', `Proyecto inicial creado: ${project.name}`);
  }

  // 3. Propuesta borrador
  let proposal = null;
  if (opts.createProposal) {
    onStep?.('Preparando propuesta borrador…');
    const doc = newDoc('proposal', customer);
    applyTemplate(doc, opts.proposalTemplate || 'blank');
    const itemTitle = lead.interest?.trim() || project?.name || `Propuesta para ${customer.company || customer.name}`;
    doc.title = lead.interest?.trim() || doc.title || itemTitle;
    doc.currency = lead.currency || doc.currency;
    doc.leadId = lead.id;
    if (project) doc.projectId = project.id;
    doc.items = [
      {
        id: uid(),
        name: itemTitle,
        description: String(lead.notes || '').trim().slice(0, 240),
        qty: 1,
        price: Number(lead.value) || 0,
      },
    ];
    proposal = doc;
    put('docs', proposal);
    logActivity(lead, 'note', `Propuesta borrador preparada: ${proposal.title}`);
  }

  // 4. Portal en Supabase + proyecto + invitación + bienvenida
  let portal = null;
  let invite = null;
  if (opts.createPortal) {
    try {
      onStep?.('Conectando con Supabase…');
      let s = await studioSession();
      if (!s?.admin) s = await autoStudioLogin();
      const c = await sb();

      onStep?.('Creando portal del cliente…');
      const existingList = await linkedPortals({ fresh: true }).catch(() => []);
      const found = portalOfCustomer(existingList, customer.id);
      if (found) {
        portal = { id: found.id, name: found.name, created: false };
      } else {
        const pName = String(opts.portalName || '').trim() || customer.company || customer.name;
        const makePerms = PRESETS.find(([id]) => id === opts.portalPreset)?.[2] || (() => ({}));
        const created = must(
          await c
            .from('portal_clients')
            .insert({
              name: pName.slice(0, 120),
              crm_customer_id: customer.id,
              accent: /^#[0-9a-f]{6}$/i.test(opts.portalAccent) ? opts.portalAccent : COLORS[0],
              welcome: String(opts.welcome || '').trim() || null,
              email: cleanEmail || null,
              phone: customer.phone?.trim() || null,
              website: customer.website?.trim() || null,
              perms: makePerms(),
            })
            .select('id,name')
            .single(),
        );
        portal = { id: created.id, name: created.name, created: true };
        logActivity(lead, 'note', `Portal creado en Supabase: ${portal.name}`);
      }

      if (project && portal) {
        onStep?.('Sincronizando proyecto en el portal…');
        const { error: projErr } = await c.from('portal_projects').upsert(
          {
            client_id: portal.id,
            crm_project_id: project.id,
            name: project.name,
            status: project.status,
            start_date: project.startDate || null,
            due_date: project.dueDate || null,
            stages: (project.stages || []).map((st) => ({
              id: st.id,
              name: st.name,
              done: Boolean(st.done),
              done_at: st.doneAt || null,
            })),
            tasks_total: 0,
            tasks_done: 0,
            minutes_total: 0,
            minutes_month: 0,
            next_items: [],
          },
          { onConflict: 'crm_project_id' },
        );
        if (projErr) warnings.push(`Proyecto creado en Negocio, pero faltó en portal: ${projErr.message}`);
      }

      if (opts.inviteClient && cleanEmail && portal) {
        if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(cleanEmail)) {
          warnings.push('El correo no parece válido: el portal se creó sin invitación.');
        } else {
          onStep?.('Creando acceso e invitación…');
          try {
            const inv = await callPortalAdmin('invite', {
              client_id: portal.id,
              email: cleanEmail,
              name: String(opts.contactName || '').trim() || customer.name,
              role: 'owner',
            });
            let magicLink = null;
            try {
              const lnk = await callPortalAdmin('link', {
                email: cleanEmail,
                redirect_to: `${location.origin}/cliente-nuevo/`,
              });
              magicLink = lnk.link || null;
            } catch {
              // enlace mágico opcional
            }
            invite = {
              email: cleanEmail.toLowerCase(),
              password: inv.password || null,
              existed: Boolean(inv.existed),
              magicLink,
            };
            logActivity(lead, 'note', `Invitación enviada al portal para ${invite.email}`);
          } catch (err) {
            warnings.push(`El portal se creó, pero falló la invitación: ${err.message}`);
          }
        }
      }

      if (opts.sendWelcomeChat && portal) {
        onStep?.('Publicando bienvenida en el chat…');
        const first = String(opts.contactName || customer.name || '').trim().split(/\s+/)[0] || '';
        const { error: chatErr } = await c.from('portal_comments').insert({
          client_id: portal.id,
          target: 'portal',
          target_id: portal.id,
          body: `¡Hola${first ? ` ${first}` : ''}! Bienvenido/a a tu portal de ${portal.name}. Por este chat podemos coordinar cualquier detalle del proyecto en tiempo real.`,
          from_studio: true,
          author: state.settings?.name || 'Schwarck',
        });
        if (chatErr) warnings.push(`No se pudo publicar el saludo en el chat: ${chatErr.message}`);
      }
    } catch (err) {
      warnings.push(`Cliente creado en Negocio, pero el portal falló: ${err.message}`);
    }
  }

  put('leads', lead);

  const welcomeMessage = buildShareMessage({
    contactName: opts.contactName || customer.name,
    portalName: portal?.name || customer.company || customer.name,
    studioName: state.settings?.name || 'Schwarck',
    email: invite?.email || cleanEmail || undefined,
    password: invite?.password,
    existed: invite?.existed,
    magicLink: invite?.magicLink,
  });

  return { customer, customerCreated, portal, project, proposal, invite, welcomeMessage, warnings };
}

export function LeadOnboardingModal({ lead, onClose }) {
  const defaultName = lead.company?.trim() || lead.name?.trim() || 'Cliente';
  const brand = lead.brandId ? find('brands', lead.brandId) : null;
  const brandHex = typeof brand?.colors?.primary === 'string' && /^#[0-9a-f]{6}$/i.test(brand.colors.primary) ? brand.colors.primary : COLORS[0];
  const hasProposal = (state.docs || []).some((d) => d.leadId === lead.id || (lead.customerId && d.customerId === lead.customerId && d.type === 'proposal'));

  const [createPortal, setCreatePortal] = useState(true);
  const [portalName, setPortalName] = useState(defaultName);
  const [portalAccent, setPortalAccent] = useState(brandHex);
  const [portalPreset, setPortalPreset] = useState('base');
  const [welcome, setWelcome] = useState(`Hola, ${defaultName}: aquí verás cada avance de tu proyecto, los entregables y lo que necesites de nosotros.`);
  const [createProject, setCreateProject] = useState(true);
  const [projectName, setProjectName] = useState(lead.interest?.trim() || `${defaultName} · Proyecto`);
  const [createProposal, setCreateProposal] = useState(!hasProposal);
  const [proposalTemplate, setProposalTemplate] = useState('blank');
  const [inviteClient, setInviteClient] = useState(Boolean(lead.email?.trim()));
  const [email, setEmail] = useState(lead.email || '');
  const [contactName, setContactName] = useState(lead.name || defaultName);
  const [sendWelcomeChat, setSendWelcomeChat] = useState(true);
  const [busy, setBusy] = useState(false);
  const [stepLabel, setStepLabel] = useState('');
  const [result, setResult] = useState(null);

  const run = async () => {
    setBusy(true);
    setStepLabel('Iniciando onboarding…');
    try {
      const res = await runWebLeadOnboarding({
        lead,
        createPortal,
        portalName,
        portalAccent,
        portalPreset,
        welcome,
        createProject,
        projectName,
        createProposal,
        proposalTemplate,
        inviteClient,
        email,
        contactName,
        sendWelcomeChat,
        onStep: setStepLabel,
      });
      setResult(res);
      toast.success(res.warnings.length ? 'Onboarding completado con avisos' : '¡Cliente activado y listo!');
    } catch (err) {
      toast.danger(err.message || 'No se pudo completar el onboarding');
    } finally {
      setBusy(false);
      setStepLabel('');
    }
  };

  const whatsapp = result ? waHref(lead.phone, result.welcomeMessage) : '';

  return (
    <Modal isOpen onOpenChange={(o) => !o && !busy && onClose()}>
      <Modal.Backdrop>
        <Modal.Container>
          <Modal.Dialog className="sm:max-w-[660px]">
            <Modal.CloseTrigger />
            <Modal.Header>
              <span className="sw-eyebrow">Onboarding 1-clic</span>
              <Modal.Heading>{result ? '¡Cliente activado!' : `Activar a ${leadName(lead)}`}</Modal.Heading>
              <p className="text-xs text-muted">
                {result ? 'Todo quedó enlazado entre Negocio y el Portal.' : 'Cliente en Negocio, portal en Supabase, proyecto inicial, propuesta e invitación en un clic.'}
              </p>
            </Modal.Header>
            <Modal.Body className="px-0">
              <ScrollShadow className="max-h-[68dvh]" size={20} hideScrollBar>
                <div className="flex flex-col gap-4 px-1 py-1">
                  {result ? (
                    <>
                      <Card variant="secondary" className="gap-3 p-4">
                        <div className="flex flex-wrap items-center gap-2">
                          <Chip size="sm" variant="soft" color="success">
                            <Check className="size-3" />
                            <Chip.Label>{result.customerCreated ? 'Cliente creado' : 'Cliente enlazado'}</Chip.Label>
                          </Chip>
                          {result.portal && (
                            <Chip size="sm" variant="soft" color="success">
                              <Check className="size-3" />
                              <Chip.Label>{result.portal.created ? 'Portal creado' : 'Portal enlazado'}</Chip.Label>
                            </Chip>
                          )}
                          {result.project && (
                            <Chip size="sm" variant="soft" color="accent">
                              <Chip.Label>Proyecto activo</Chip.Label>
                            </Chip>
                          )}
                          {result.proposal && (
                            <Chip size="sm" variant="soft" color="accent">
                              <Chip.Label>Propuesta lista</Chip.Label>
                            </Chip>
                          )}
                          {result.invite && (
                            <Chip size="sm" variant="soft" color="success">
                              <Chip.Label>Acceso creado</Chip.Label>
                            </Chip>
                          )}
                        </div>
                        {result.warnings.length > 0 && (
                          <div className="rounded-xl bg-warning/15 p-3 text-xs text-foreground">
                            {result.warnings.map((w, i) => (
                              <p key={i}>• {w}</p>
                            ))}
                          </div>
                        )}
                      </Card>

                      {result.portal && (
                        <Card variant="secondary" className="gap-3 p-4">
                          <span className="sw-eyebrow">Mensaje de bienvenida y accesos</span>
                          {result.invite && (
                            <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
                              <dt className="text-muted">Correo</dt>
                              <dd className="font-medium">{result.invite.email}</dd>
                              {result.invite.password && (
                                <>
                                  <dt className="text-muted">Contraseña</dt>
                                  <dd>
                                    <code className="rounded bg-surface px-1.5 py-0.5">{result.invite.password}</code>
                                  </dd>
                                </>
                              )}
                            </dl>
                          )}
                          <pre className="whitespace-pre-wrap rounded-2xl bg-surface p-3 text-xs">{result.welcomeMessage}</pre>
                          <div className="flex flex-wrap gap-2">
                            <Button
                              size="sm"
                              onPress={async () => {
                                if (await copyText(result.welcomeMessage)) toast.success('Mensaje y accesos copiados');
                              }}
                            >
                              <Copy />
                              Copiar mensaje
                            </Button>
                            {whatsapp && (
                              <Button size="sm" variant="secondary" onPress={() => window.open(whatsapp, '_blank', 'noopener')}>
                                <ArrowUpRightFromSquare />
                                Enviar por WhatsApp
                              </Button>
                            )}
                            {result.invite?.magicLink && (
                              <Button
                                size="sm"
                                variant="secondary"
                                onPress={async () => {
                                  if (await copyText(result.invite.magicLink)) toast.success('Enlace mágico copiado');
                                }}
                              >
                                <LinkIcon />
                                Copiar enlace mágico
                              </Button>
                            )}
                          </div>
                        </Card>
                      )}

                      <div className="flex flex-wrap gap-2">
                        {result.portal && (
                          <Button size="sm" variant="secondary" onPress={() => window.open(`/cliente-nuevo/?p=${result.portal.id}`, '_blank', 'noopener')}>
                            <ArrowUpRightFromSquare />
                            Abrir portal
                          </Button>
                        )}
                        {result.proposal && (
                          <Button
                            size="sm"
                            variant="secondary"
                            onPress={() => {
                              onClose();
                              go(`#/documentos/${result.proposal.id}`);
                            }}
                          >
                            Ver propuesta
                          </Button>
                        )}
                        {result.project && (
                          <Button
                            size="sm"
                            variant="secondary"
                            onPress={() => {
                              onClose();
                              go(`#/proyectos/${result.project.id}`);
                            }}
                          >
                            Ver proyecto
                          </Button>
                        )}
                        <Button
                          size="sm"
                          variant="tertiary"
                          onPress={() => {
                            onClose();
                            go(`#/clientes/${result.customer.id}`);
                          }}
                        >
                          Ver cliente
                        </Button>
                      </div>
                    </>
                  ) : (
                    <>
                      <Card variant="secondary" className="gap-3 p-4">
                        <SwitchField
                          isSelected={createPortal}
                          onChange={setCreatePortal}
                          label="Crear portal del cliente en Supabase"
                          description="Espacio privado con avances, calendario, entregas y chat (o reutiliza el suyo si ya tiene)."
                        />
                        {createPortal && (
                          <div className="grid gap-3 pt-1 sm:grid-cols-2">
                            <TextField value={portalName} onChange={setPortalName} maxLength={120}>
                              <Label>Nombre en el portal</Label>
                              <Input />
                            </TextField>
                            <SelectField
                              label="Permisos iniciales"
                              value={portalPreset}
                              onChange={setPortalPreset}
                              options={PRESETS.map(([k, label]) => [k, label])}
                            />
                            <div className="flex flex-col gap-1.5 sm:col-span-2">
                              <Label>Color del portal</Label>
                              <div className="flex flex-wrap gap-2">
                                {COLORS.map((c) => {
                                  const on = c.toLowerCase() === portalAccent.toLowerCase();
                                  return (
                                    <button
                                      key={c}
                                      type="button"
                                      onClick={() => setPortalAccent(c)}
                                      aria-label={c}
                                      className={`size-7 rounded-full outline-none ring-offset-2 ring-offset-surface ${on ? 'ring-2 ring-foreground' : ''}`}
                                      style={{ background: c }}
                                    />
                                  );
                                })}
                              </div>
                            </div>
                            <TextField value={welcome} onChange={setWelcome} maxLength={500} className="sm:col-span-2">
                              <Label>Bienvenida</Label>
                              <TextArea rows={2} />
                            </TextField>
                          </div>
                        )}
                      </Card>

                      <Card variant="secondary" className="gap-3 p-4">
                        <SwitchField
                          isSelected={createProject}
                          onChange={setCreateProject}
                          label="Crear proyecto inicial"
                          description="Con etapas estándar y sincronizado al portal del cliente."
                        />
                        {createProject && (
                          <TextField value={projectName} onChange={setProjectName} maxLength={140}>
                            <Label>Nombre del proyecto</Label>
                            <Input />
                          </TextField>
                        )}
                        <SwitchField
                          isSelected={createProposal}
                          onChange={setCreateProposal}
                          label="Preparar propuesta borrador"
                          description="Precargada con el interés y valor del lead."
                        />
                        {createProposal && (
                          <SelectField
                            label="Plantilla de propuesta"
                            value={proposalTemplate}
                            onChange={setProposalTemplate}
                            options={Object.entries(PROPOSAL_TEMPLATES).map(([k, t]) => [k, t.label, t.note])}
                          />
                        )}
                      </Card>

                      {createPortal && (
                        <Card variant="secondary" className="gap-3 p-4">
                          <SwitchField
                            isSelected={inviteClient}
                            onChange={setInviteClient}
                            label="Invitar cliente al portal (owner)"
                            description="Crea su cuenta, contraseña temporal y enlace mágico de entrada directa."
                          />
                          {inviteClient && (
                            <div className="grid gap-3 sm:grid-cols-2">
                              <TextField type="email" value={email} onChange={setEmail} maxLength={160}>
                                <Label>Correo del cliente</Label>
                                <Input placeholder="cliente@empresa.com" />
                              </TextField>
                              <TextField value={contactName} onChange={setContactName} maxLength={120}>
                                <Label>Nombre del contacto</Label>
                                <Input />
                              </TextField>
                            </div>
                          )}
                          <SwitchField
                            isSelected={sendWelcomeChat}
                            onChange={setSendWelcomeChat}
                            label="Primer mensaje de bienvenida en el chat"
                            description="Deja el primer saludo en el canal directo del portal."
                          />
                        </Card>
                      )}
                    </>
                  )}
                </div>
              </ScrollShadow>
            </Modal.Body>
            <Modal.Footer>
              {result ? (
                <Button onPress={onClose}>Listo</Button>
              ) : (
                <>
                  <Button variant="secondary" isDisabled={busy} onPress={onClose}>
                    Cancelar
                  </Button>
                  <Button isPending={busy} onPress={run}>
                    <Rocket />
                    {busy ? stepLabel || 'Activando…' : 'Activar todo'}
                  </Button>
                </>
              )}
            </Modal.Footer>
          </Modal.Dialog>
        </Modal.Container>
      </Modal.Backdrop>
    </Modal>
  );
}
