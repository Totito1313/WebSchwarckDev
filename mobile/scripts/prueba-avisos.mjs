// Los avisos al instante: qué se lee del mensaje, a dónde lleva y cuándo es repetido.
// `npm run test:avisos`
import assert from "node:assert/strict";
import { createRequire } from "node:module";

import { parsePush, pushRef, pushTarget, samePush } from "../src/lib/push-mensaje.ts";

const { readValues } = createRequire(import.meta.url)("../plugins/firebase-valores.js");
const CID = "11111111-1111-4111-8111-111111111111";
const ID = "22222222-2222-4222-8222-222222222222";
const url = (route) => `/cliente-nuevo/?p=${CID}#/${route}`;
const message = (aviso) => ({ data: { aviso: JSON.stringify(aviso), dataString: null }, notification: null });

// Leer el mensaje
const good = { title: "Schwarck te respondió", body: "Hola", url: url(`hilo/content/${ID}`), tag: `comment-${ID}`, urgent: false, user: "u1" };
assert.deepEqual(parsePush(message(good)), good);
for (const bad of [null, {}, { data: {} }, { data: { aviso: "{" } }, message({ ...good, title: " " }), message({ ...good, user: undefined })]) assert.equal(parsePush(bad), null);
assert.equal(parsePush(message({ ...good, body: "x".repeat(900), urgent: "sí" })).body.length, 400);
assert.equal(parsePush(message({ ...good, urgent: "sí" })).urgent, false);

// A dónde lleva cada uno de los que manda el servidor
const to = (route, tag) => pushTarget({ url: url(route), tag });
assert.deepEqual(to(`hilo/portal/${CID}`, `comment-${CID}`), { kind: "portal-chat", clientId: CID, target: "portal", targetId: CID });
assert.deepEqual(to(`marketing/pieza/${ID}`, `content-${ID}`), { kind: "portal-pieza", clientId: CID, id: ID });
assert.deepEqual(to("peticiones", `task-${ID}`), { kind: "portal-task", clientId: CID, id: ID });
assert.deepEqual(to("documentos", `doc-${ID}`), { kind: "portal-doc", clientId: CID, id: ID });
assert.deepEqual(to("reuniones", `meet-${ID}`), { kind: "portal-meeting", clientId: CID, id: ID });
assert.deepEqual(to("reuniones", `meet-today-${CID}`), { kind: "portal-meeting", clientId: CID });
assert.deepEqual(to("peticiones", `reminder-${CID}`), { kind: "portal-open", clientId: CID });
assert.deepEqual(to("", `sub-${ID}`), { kind: "portal-open", clientId: CID });
assert.equal(pushTarget({ url: "/cliente-nuevo/", tag: "test" }), undefined);

// No repetir: lo mismo sí coincide; otra cosa del mismo portal, no
assert.equal(pushRef("test"), null);
assert.ok(samePush(ID, { id: `c-task-${ID}`, target: { kind: "portal-enviar", clientId: CID, taskId: ID } }));
assert.ok(samePush(ID, { id: "c-msg-otro", target: { kind: "portal-chat", clientId: CID, target: "content", targetId: ID } }));
assert.ok(!samePush(CID, { id: "c-task-otra", target: { kind: "portal-enviar", clientId: CID, taskId: "otra" } }));
assert.ok(!samePush(ID, { id: "c-doc-otro", target: { kind: "portal-doc", clientId: CID, id: "otro" } }));

// google-services.json
const json = { project_info: { project_number: "123", project_id: "prueba" }, client: [{ client_info: { mobilesdk_app_id: "1:123:android:abc", android_client_info: { package_name: "com.schwarckdev.portal" } }, api_key: [{ current_key: "clave" }] }] };
assert.deepEqual(readValues(json), { google_app_id: "1:123:android:abc", gcm_defaultSenderId: "123", project_id: "prueba", google_api_key: "clave" });
assert.throws(() => readValues({ ...json, client: [] }), /com\.schwarckdev\.portal/);
assert.throws(() => readValues({ ...json, client: [{ ...json.client[0], api_key: [] }] }), /google_api_key/);

console.log("Avisos al instante: todo bien.");
