// Conversaciones (Chat v2): canal directo con Schwarck e hilos por publicación, petición,
// anuncio, trabajo o reunión. Compatible al 100 % con la app móvil:
//   · Fotos adjuntas (reducidas a JPEG en cliente y subidas a <client_id>/chat/<uid>/…)
//   · Menciones clicables (refs a publicaciones, peticiones, anuncios o reuniones)
//   · Estado «Visto» (portal_chat_reads) e indicador «Escribiendo…» (Broadcast privado)
//   · Hub de conversaciones (#/chat) con selector de hilos y canal directo (#/hilo/portal/<id>).
import { useEffect, useMemo, useRef, useState } from 'react';
import { ArrowRight, Calendar, Check, Comments, Link as LinkIcon, Megaphone, PaperPlane, Picture, Tray, Xmark } from '@gravity-ui/icons';
import { Avatar, Button, Chip, Input, Link, TextArea, toast } from '@heroui/react';
import { ago } from '../../../portal/kit.js';
import { app, can, commentsOf, memberOf, myName, signPaths, targetTitle, upsertLocal, urlOf, visibleContent } from '../../../portal/state.js';
import { refresh, usePortal } from '../store.js';
import { Hoja } from '../ui.jsx';

const KIND = {
  portal: 'Chat directo',
  content: 'Publicación',
  task: 'Petición',
  post: 'Tablón',
  work: 'Trabajo',
  meeting: 'Reunión',
  submission: 'Envío',
};

const WHERE = {
  content: (id) => `#/marketing/pieza/${id}`,
  task: () => '#/peticiones',
  post: () => '#/cronologia',
  work: () => '#/cronologia/reportes',
  meeting: () => '#/reuniones',
};

const REF_ICON = {
  content: Calendar,
  task: Tray,
  post: Megaphone,
  meeting: Calendar,
};

const MAX_PHOTOS = 4;
const MAX_REFS = 4;

/** Texto automático cuando se envían fotos o menciones sin escribir texto (igual que móvil). */
function autoBody(photoCount, refs) {
  if (photoCount > 0) return photoCount === 1 ? 'Foto' : `${photoCount} fotos`;
  if (refs.length === 1) return `Sobre ${refs[0].title}`;
  if (refs.length > 1) return `Sobre ${refs.length} elementos`;
  return '';
}

/** Reduce una imagen seleccionada a JPEG (lado mayor 1600 px) en el navegador. */
function compressChatImage(file) {
  return new Promise((resolve, reject) => {
    const img = new Image();
    const objUrl = URL.createObjectURL(file);
    img.onload = () => {
      URL.revokeObjectURL(objUrl);
      const maxSide = 1600;
      const scale = Math.min(1, maxSide / Math.max(img.width || 1, img.height || 1));
      const width = Math.max(1, Math.round((img.width || 1) * scale));
      const height = Math.max(1, Math.round((img.height || 1) * scale));
      const canvas = document.createElement('canvas');
      canvas.width = width;
      canvas.height = height;
      const ctx = canvas.getContext('2d');
      ctx.drawImage(img, 0, 0, width, height);
      canvas.toBlob(
        (blob) => {
          if (!blob) return reject(new Error('No se pudo procesar la foto.'));
          resolve({ blob, width, height, preview: URL.createObjectURL(blob), name: file.name.replace(/\.[^.]+$/, '.jpg') || 'foto.jpg' });
        },
        'image/jpeg',
        0.82,
      );
    };
    img.onerror = () => {
      URL.revokeObjectURL(objUrl);
      reject(new Error('Ese archivo no es una imagen válida.'));
    };
    img.src = objUrl;
  });
}

function Face({ c }) {
  if (c.from_studio) {
    return (
      <Avatar size="sm" className="shrink-0">
        <Avatar.Image alt="Schwarck" src="/favicon.svg" />
        <Avatar.Fallback>S</Avatar.Fallback>
      </Avatar>
    );
  }
  const m = memberOf(c.user_id);
  const name = c.author || m?.name || 'Cliente';
  const src = urlOf(m?.avatar_path);
  return (
    <Avatar size="sm" color="accent" variant="soft" className="shrink-0">
      {src && <Avatar.Image alt={name} src={src} />}
      <Avatar.Fallback>{name.slice(0, 1).toUpperCase()}</Avatar.Fallback>
    </Avatar>
  );
}

/** Catálogo de elementos mencionables del portal actual (publicaciones, peticiones, anuncios y reuniones). */
function refCatalog() {
  const out = [];
  if (can('calendario')) {
    for (const c of visibleContent().slice(0, 20)) out.push({ target: 'content', id: c.id, title: c.title, sub: 'Publicación' });
  }
  if (can('peticiones')) {
    for (const t of (app.data?.tasks || []).slice(0, 20)) out.push({ target: 'task', id: t.id, title: t.title, sub: 'Petición' });
  }
  if (can('cronologia')) {
    for (const p of (app.data?.posts || []).slice(0, 15)) out.push({ target: 'post', id: p.id, title: p.title, sub: 'Anuncio' });
  }
  for (const m of (app.data?.meetings || []).slice(0, 12)) out.push({ target: 'meeting', id: m.id, title: m.topic, sub: 'Reunión' });
  return out;
}

/** La conversación de algo: mensajes con fotos/menciones, visto, escribiendo… y compositor. */
export function Conversacion({ target, id, title = true, onNavigate }) {
  usePortal();
  const [text, setText] = useState('');
  const [busy, setBusy] = useState(false);
  const [fresh, setFresh] = useState(null);
  const [draftPhotos, setDraftPhotos] = useState([]);
  const [draftRefs, setDraftRefs] = useState([]);
  const [pickingRef, setPickingRef] = useState(false);
  const [refQuery, setRefQuery] = useState('');
  const [lightbox, setLightbox] = useState(null);
  const [reads, setReads] = useState([]);
  const [typingName, setTypingName] = useState(null);

  const end = useRef(null);
  const fileRef = useRef(null);
  const liveRef = useRef(null);
  const typingTimer = useRef(null);
  const lastReadRef = useRef('');

  const threadKey = `${target}:${id}`;
  const items = [...commentsOf(target, id)].sort((a, b) => new Date(a.created_at) - new Date(b.created_at));
  const lastAt = items.length ? items[items.length - 1].created_at : '';
  const lastMineId = [...items].reverse().find((c) => c.from_studio === app.studio)?.id || null;

  // Firma cualquier adjunto nuevo que llegó por Realtime.
  useEffect(() => {
    const paths = items.flatMap((c) => (c.attachments || []).map((a) => a?.path).filter(Boolean));
    if (paths.length) void signPaths(paths).then(refresh);
  }, [items.length]);

  // Canal en vivo: «escribiendo…» (Broadcast privado) y «visto» (portal_chat_reads).
  useEffect(() => {
    if (!app.client?.id || !app.user?.id || !app.backend?.chatLive) return undefined;
    const client = app.backend.chatLive(app.client.id, {
      userId: app.user.id,
      studio: app.studio,
      onReads: (rows) => setReads(rows || []),
      onTyping: (p) => {
        if (p.thread !== threadKey) return;
        setTypingName(p.name || (p.studio ? 'Schwarck' : 'El cliente'));
        clearTimeout(typingTimer.current);
        typingTimer.current = setTimeout(() => setTypingName(null), 5000);
      },
    });
    liveRef.current = client;
    return () => {
      clearTimeout(typingTimer.current);
      liveRef.current = null;
      client.close();
    };
  }, [app.client?.id, app.user?.id, app.studio, threadKey]);

  // Marca como leído hasta el último mensaje visible.
  useEffect(() => {
    if (!lastAt || !app.client?.id || lastReadRef.current >= lastAt) return;
    lastReadRef.current = lastAt;
    void app.backend?.markChatRead?.(app.client.id, threadKey, lastAt, app.studio);
  }, [lastAt, threadKey]);

  useEffect(() => {
    if (!fresh || !end.current) return;
    const body = end.current.closest('[data-slot=sheet-body]');
    if (body) body.scrollTo({ top: body.scrollHeight, behavior: 'smooth' });
    else end.current.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  }, [fresh]);

  const seenAt = useMemo(() => {
    let top = null;
    for (const r of reads) {
      if (r.thread !== threadKey || Boolean(r.from_studio) === Boolean(app.studio)) continue;
      if (!top || r.read_at > top) top = r.read_at;
    }
    return top;
  }, [reads, threadKey]);

  const catalog = useMemo(() => refCatalog(), [app.data]);
  const filteredCatalog = useMemo(() => {
    const q = refQuery.trim().toLowerCase();
    return catalog.filter((x) => !draftRefs.some((r) => r.target === x.target && r.id === x.id) && (!q || `${x.title} ${x.sub}`.toLowerCase().includes(q))).slice(0, 12);
  }, [catalog, draftRefs, refQuery]);

  const onPickFiles = async (files) => {
    const list = [...(files || [])].slice(0, MAX_PHOTOS - draftPhotos.length);
    if (!list.length) return;
    try {
      const prepared = await Promise.all(list.map(compressChatImage));
      setDraftPhotos((prev) => [...prev, ...prepared].slice(0, MAX_PHOTOS));
    } catch (err) {
      toast.danger('No se pudo cargar la foto', { description: err.message });
    }
  };

  const removeDraftPhoto = (idx) => {
    setDraftPhotos((prev) => {
      const removed = prev[idx];
      if (removed?.preview) URL.revokeObjectURL(removed.preview);
      return prev.filter((_, i) => i !== idx);
    });
  };

  const openRef = (ref) => {
    const dest = WHERE[ref.target]?.(ref.id);
    if (!dest) return;
    if (onNavigate) onNavigate(dest);
    else location.hash = dest;
  };

  const send = async () => {
    const trimmed = text.trim();
    const body = trimmed || autoBody(draftPhotos.length, draftRefs);
    if (!body || busy) return;
    setBusy(true);
    try {
      const attachments = [];
      for (const ph of draftPhotos) {
        if (app.backend.mode === 'demo') {
          attachments.push({ path: '', uri: ph.preview, name: ph.name, mime: 'image/jpeg', width: ph.width, height: ph.height });
        } else {
          const path = `${app.client.id}/chat/${app.user.id}/${Date.now()}-${Math.random().toString(36).slice(2, 8)}.jpg`;
          await app.backend.upload(path, ph.blob);
          await signPaths([path]);
          attachments.push({ path, name: ph.name, mime: 'image/jpeg', width: ph.width, height: ph.height });
        }
      }
      const row = await app.backend.comment(app.client.id, target, id, body, {
        studio: app.studio,
        author: myName(),
        attachments,
        refs: draftRefs,
      });
      upsertLocal('comments', row);
      app.data.comments.sort((a, b) => new Date(a.created_at) - new Date(b.created_at));
      if (app.backend.mode !== 'demo') {
        for (const ph of draftPhotos) if (ph.preview) URL.revokeObjectURL(ph.preview);
      }
      setText('');
      setDraftPhotos([]);
      setDraftRefs([]);
      setPickingRef(false);
      setRefQuery('');
      setFresh(row.id);
      refresh();
    } catch (err) {
      toast.danger('No se envió', { description: err.message });
    } finally {
      setBusy(false);
    }
  };

  let prev = null;
  const canSendNow = Boolean(text.trim() || draftPhotos.length || draftRefs.length);

  return (
    <section className="flex flex-col gap-3" aria-label="Conversación">
      {title && (
        <h3 className="flex items-center gap-2 text-sm font-semibold">
          Conversación
          {items.length > 0 && <span className="rounded-full bg-default px-2 text-xs font-medium text-muted">{items.length}</span>}
        </h3>
      )}
      <div role="log" aria-live="polite" className="flex flex-col gap-1.5">
        {items.length === 0 && (
          <p className="rounded-2xl bg-surface-secondary px-3 py-2.5 text-sm text-muted">
            {app.studio ? 'Sin mensajes todavía.' : target === 'portal' ? 'Escríbenos directamente aquí: fotos, dudas o referencias del proyecto.' : '¿Dudas o cambios? Escríbenos aquí: te respondemos en este mismo hilo.'}
          </p>
        )}
        {items.map((c) => {
          const mine = c.from_studio === app.studio;
          const who = c.from_studio ? 'Schwarck' : c.author || memberOf(c.user_id)?.name || 'Cliente';
          const grouped = prev && prev.from_studio === c.from_studio && prev.user_id === c.user_id && new Date(c.created_at) - new Date(prev.created_at) < 300_000;
          prev = c;
          const photos = (c.attachments || [])
            .map((a, i) => ({
              key: `${c.id}-p${i}`,
              src: a?.path ? urlOf(a.path) : app.backend?.mode === 'demo' && a?.uri ? a.uri : null,
              name: a?.name || 'Foto',
            }))
            .filter((p) => p.src);
          const refs = Array.isArray(c.refs) ? c.refs.filter((r) => r?.id && r?.title) : [];
          const hideSynthetic = (photos.length || refs.length) && c.body === autoBody(photos.length, photos.length ? [] : refs);
          const isSeen = mine && c.id === lastMineId && Boolean(seenAt && seenAt >= c.created_at);

          const bubbleContent = (
            <div className={`flex flex-col gap-1.5 ${mine ? 'items-end' : 'items-start'}`}>
              {photos.length > 0 && (
                <div className={`grid gap-1.5 ${photos.length === 1 ? 'grid-cols-1' : 'grid-cols-2'}`}>
                  {photos.map((ph) => (
                    <button
                      key={ph.key}
                      type="button"
                      onClick={() => setLightbox(ph.src)}
                      className="overflow-hidden rounded-2xl border border-border bg-surface-secondary outline-none focus-visible:ring-2 focus-visible:ring-focus"
                    >
                      <img src={ph.src} alt={ph.name} className={photos.length === 1 ? 'max-h-60 max-w-[240px] object-cover' : 'size-28 object-cover'} />
                    </button>
                  ))}
                </div>
              )}
              {refs.length > 0 && (
                <div className={`flex flex-wrap gap-1 ${mine ? 'justify-end' : 'justify-start'}`}>
                  {refs.map((r) => {
                    const RIcon = REF_ICON[r.target] || LinkIcon;
                    return (
                      <button
                        key={`${r.target}:${r.id}`}
                        type="button"
                        onClick={() => openRef(r)}
                        className="inline-flex max-w-[240px] items-center gap-1.5 rounded-full border border-border bg-surface px-2.5 py-1 text-xs font-medium text-foreground transition-colors hover:bg-surface-secondary"
                      >
                        <RIcon className="size-3.5 shrink-0 text-accent" />
                        <span className="truncate">{r.title}</span>
                      </button>
                    );
                  })}
                </div>
              )}
              {!hideSynthetic && c.body && (
                <p
                  className={`whitespace-pre-line break-words rounded-[1.25rem] px-3.5 py-2 text-sm ${
                    mine ? 'rounded-br-md bg-accent text-accent-foreground' : 'rounded-bl-md bg-surface-secondary text-foreground'
                  }`}
                >
                  {c.body}
                </p>
              )}
            </div>
          );

          return mine ? (
            <div key={c.id} className={`flex flex-col items-end ${grouped ? '' : 'mt-1.5'} ${fresh === c.id ? 'sw-pop' : ''}`}>
              <div className="max-w-[82%]">{bubbleContent}</div>
              <span className="inline-flex items-center gap-1 px-1 pt-0.5 text-[11px] text-muted">
                {ago(c.created_at)}
                {isSeen && (
                  <span className="inline-flex items-center gap-0.5 font-medium text-accent">
                    · <Check className="size-3" /> Visto
                  </span>
                )}
              </span>
            </div>
          ) : (
            <div key={c.id} className={`flex items-end gap-2 ${grouped ? '' : 'mt-1.5'}`}>
              {grouped ? <span className="w-8 shrink-0" /> : <Face c={c} />}
              <div className="flex min-w-0 max-w-[82%] flex-col">
                {!grouped && <span className="px-1 pb-0.5 text-xs font-medium text-muted">{who}</span>}
                {bubbleContent}
                <span className="px-1 pt-0.5 text-[11px] text-muted">{ago(c.created_at)}</span>
              </div>
            </div>
          );
        })}
        {typingName && (
          <p className="mt-1 flex items-center gap-2 px-2 text-xs text-muted">
            <span className="inline-flex gap-0.5" aria-hidden>
              <span className="size-1.5 animate-pulse rounded-full bg-accent" />
              <span className="size-1.5 animate-pulse rounded-full bg-accent [animation-delay:150ms]" />
              <span className="size-1.5 animate-pulse rounded-full bg-accent [animation-delay:300ms]" />
            </span>
            {typingName} está escribiendo…
          </p>
        )}
        <span ref={end} />
      </div>

      {can('comment') ? (
        <div className="flex flex-col gap-2">
          {pickingRef && (
            <div className="flex flex-col gap-2 rounded-2xl border border-border bg-surface-secondary p-3">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-semibold">Mencionar algo del proyecto</span>
                <Button isIconOnly size="sm" variant="ghost" aria-label="Cerrar menciones" onPress={() => setPickingRef(false)}>
                  <Xmark className="size-4" />
                </Button>
              </div>
              <Input value={refQuery} onChange={(e) => setRefQuery(e.target.value)} placeholder="Buscar publicación, petición, anuncio o reunión…" aria-label="Buscar elemento" />
              <div className="flex max-h-40 flex-col gap-1 overflow-y-auto">
                {filteredCatalog.length === 0 ? (
                  <span className="py-2 text-center text-xs text-muted">Sin resultados.</span>
                ) : (
                  filteredCatalog.map((item) => (
                    <button
                      key={`${item.target}:${item.id}`}
                      type="button"
                      onClick={() => {
                        setDraftRefs((prev) => [...prev, { target: item.target, id: item.id, title: item.title }].slice(0, MAX_REFS));
                        setPickingRef(false);
                        setRefQuery('');
                      }}
                      className="flex items-center justify-between gap-2 rounded-xl px-2.5 py-1.5 text-start text-xs hover:bg-surface"
                    >
                      <span className="truncate font-medium">{item.title}</span>
                      <span className="shrink-0 text-[11px] text-muted">{item.sub}</span>
                    </button>
                  ))
                )}
              </div>
            </div>
          )}

          {(draftPhotos.length > 0 || draftRefs.length > 0) && (
            <div className="flex flex-wrap items-center gap-2">
              {draftPhotos.map((ph, idx) => (
                <div key={ph.preview} className="relative">
                  <img src={ph.preview} alt={ph.name} className="size-14 rounded-xl border border-border object-cover" />
                  <button
                    type="button"
                    aria-label="Quitar foto"
                    onClick={() => removeDraftPhoto(idx)}
                    className="absolute -end-1.5 -top-1.5 flex size-5 items-center justify-center rounded-full bg-foreground text-background shadow"
                  >
                    <Xmark className="size-3" />
                  </button>
                </div>
              ))}
              {draftRefs.map((r) => (
                <Chip key={`${r.target}:${r.id}`} size="sm" variant="soft" color="accent">
                  <Chip.Label className="max-w-[160px] truncate">{r.title}</Chip.Label>
                  <button
                    type="button"
                    aria-label={`Quitar ${r.title}`}
                    onClick={() => setDraftRefs((prev) => prev.filter((x) => !(x.target === r.target && x.id === r.id)))}
                    className="ms-1 inline-flex"
                  >
                    <Xmark className="size-3" />
                  </button>
                </Chip>
              ))}
            </div>
          )}

          <div className="flex items-end gap-1.5 rounded-3xl bg-surface-secondary p-1.5 shadow-[var(--surface-shadow)]">
            <input
              ref={fileRef}
              type="file"
              accept="image/*"
              multiple
              className="hidden"
              onChange={(e) => {
                void onPickFiles(e.target.files);
                e.target.value = '';
              }}
            />
            <Button
              isIconOnly
              size="sm"
              variant="ghost"
              aria-label="Adjuntar foto"
              isDisabled={busy || draftPhotos.length >= MAX_PHOTOS}
              onPress={() => fileRef.current?.click()}
              className="size-9 shrink-0 rounded-full text-muted"
            >
              <Picture className="size-[18px]" />
            </Button>
            <Button
              isIconOnly
              size="sm"
              variant={pickingRef ? 'secondary' : 'ghost'}
              aria-label="Mencionar elemento"
              isDisabled={busy || draftRefs.length >= MAX_REFS}
              onPress={() => setPickingRef((v) => !v)}
              className="size-9 shrink-0 rounded-full text-muted"
            >
              <LinkIcon className="size-[18px]" />
            </Button>
            <TextArea
              aria-label="Escribe un comentario"
              placeholder={app.studio ? 'Responde al cliente…' : 'Escribe un mensaje…'}
              rows={1}
              maxLength={4000}
              value={text}
              onChange={(e) => {
                setText(e.target.value);
                if (e.target.value.trim()) liveRef.current?.notifyTyping(threadKey, myName());
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) void send();
              }}
              className="max-h-40 min-h-9 flex-1 resize-none border-0 bg-transparent shadow-none"
              fullWidth
            />
            <Button isIconOnly size="sm" aria-label="Enviar" isDisabled={!canSendNow} isPending={busy} onPress={send} className="size-9 shrink-0 rounded-full">
              <PaperPlane />
            </Button>
          </div>
        </div>
      ) : (
        <p className="text-xs text-muted">Puedes leer la conversación, pero tu acceso no deja escribir en ella.</p>
      )}

      {lightbox && (
        <div
          role="dialog"
          aria-label="Foto ampliada"
          onClick={() => setLightbox(null)}
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/85 p-4"
        >
          <button
            type="button"
            aria-label="Cerrar foto"
            onClick={() => setLightbox(null)}
            className="absolute end-4 top-4 flex size-10 items-center justify-center rounded-full bg-white/15 text-white"
          >
            <Xmark className="size-5" />
          </button>
          <img src={lightbox} alt="" className="max-h-[90dvh] max-w-[94vw] rounded-2xl object-contain" onClick={(e) => e.stopPropagation()} />
        </div>
      )}
    </section>
  );
}

/** La conversación sola, en una hoja (desde la cronología, la campana, el buscador o #/chat). */
export function HiloHoja({ target, id, onClose }) {
  usePortal();
  const [active, setActive] = useState({ target: target || 'portal', id: id || app.client?.id });

  // Si llegan otros props por ruta (#/hilo/...), sincroniza el hilo activo.
  useEffect(() => {
    setActive({ target: target || 'portal', id: id || app.client?.id });
  }, [target, id]);

  // Hilos activos del portal para saltar rápido entre Chat directo e hilos de piezas/peticiones/reuniones.
  const threads = useMemo(() => {
    const map = new Map();
    if (app.client?.id) {
      map.set(`portal:${app.client.id}`, {
        target: 'portal',
        id: app.client.id,
        title: 'Chat directo',
        lastAt: '',
        count: 0,
      });
    }
    for (const c of app.data?.comments || []) {
      const k = `${c.target}:${c.target_id}`;
      const prev = map.get(k) || {
        target: c.target,
        id: c.target_id,
        title: c.target === 'portal' ? 'Chat directo' : targetTitle(c.target, c.target_id),
        lastAt: '',
        count: 0,
      };
      prev.count += 1;
      if (!prev.lastAt || c.created_at > prev.lastAt) prev.lastAt = c.created_at;
      map.set(k, prev);
    }
    return [...map.values()].sort((a, b) => {
      if (a.target === 'portal') return -1;
      if (b.target === 'portal') return 1;
      return String(b.lastAt).localeCompare(String(a.lastAt));
    });
  }, [app.data?.comments, app.client?.id]);

  const where = WHERE[active.target]?.(active.id);
  const heading = active.target === 'portal' ? (app.studio ? `Chat con ${app.client?.name || 'el cliente'}` : 'Chat con Schwarck') : targetTitle(active.target, active.id);

  return (
    <Hoja eyebrow={KIND[active.target] || 'Conversación'} title={heading} onClose={onClose}>
      {(close) => (
        <>
          {threads.length > 1 && (
            <div className="flex gap-1.5 overflow-x-auto pb-1">
              {threads.slice(0, 8).map((t) => {
                const isOn = t.target === active.target && t.id === active.id;
                return (
                  <button
                    key={`${t.target}:${t.id}`}
                    type="button"
                    onClick={() => setActive({ target: t.target, id: t.id })}
                    className={`inline-flex shrink-0 items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium transition-colors ${
                      isOn ? 'bg-accent text-accent-foreground' : 'bg-surface-secondary text-muted hover:text-foreground'
                    }`}
                  >
                    <Comments className="size-3.5" />
                    <span className="max-w-[140px] truncate">{t.title}</span>
                    {t.count > 0 && <span className="opacity-75">· {t.count}</span>}
                  </button>
                );
              })}
            </div>
          )}
          {where && (
            <Link
              href={where}
              className="w-fit text-sm"
              onClick={(e) => {
                e.preventDefault();
                close(where);
              }}
            >
              Ver {KIND[active.target]?.toLowerCase() || 'el original'}
              <ArrowRight className="size-3.5" />
            </Link>
          )}
          <Conversacion target={active.target} id={active.id} title={false} onNavigate={(dest) => close(dest)} />
        </>
      )}
    </Hoja>
  );
}
