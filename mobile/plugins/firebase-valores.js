// Pasa los datos de Firebase (mobile/google-services.json) a los recursos de Android.
//
// Es lo mismo que hace el plugin de Gradle de Google, sin añadirlo: Firebase los busca por su
// nombre al arrancar. El archivo lo descarga el dueño de la consola de Firebase y no se sube a Git.
// Sin él la app funciona igual, pero los avisos no llegan al instante.
//
// Lo llaman with-app-updater.js (al regenerar android/) y scripts/build-android.ps1 (en cada
// compilación): `node plugins/firebase-valores.js`.

const fs = require("node:fs");
const path = require("node:path");

const PACKAGE = "com.schwarckdev.portal";
const OUT = ["app", "src", "main", "res", "values", "firebase.xml"];
const escape = (v) => String(v).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/'/g, "\\'");

/** Los valores que necesita Firebase, o un error que dice qué está mal. */
function readValues(json) {
  const app = (json.client || []).find((c) => c.client_info?.android_client_info?.package_name === PACKAGE);
  if (!app) throw new Error(`google-services.json no es de la app ${PACKAGE}: en Firebase, registra la app de Android con ese nombre de paquete.`);
  const values = {
    google_app_id: app.client_info.mobilesdk_app_id,
    gcm_defaultSenderId: json.project_info?.project_number,
    project_id: json.project_info?.project_id,
    google_api_key: app.api_key?.[0]?.current_key,
  };
  const missing = Object.keys(values).filter((k) => !values[k]);
  if (missing.length) throw new Error(`A google-services.json le falta: ${missing.join(", ")}. Descárgalo otra vez.`);
  return values;
}

/** Escribe o quita firebase.xml según haya archivo. Devuelve si los avisos serán al instante. */
function writeFirebaseValues(mobileRoot, androidRoot = path.join(mobileRoot, "android")) {
  const from = path.join(mobileRoot, "google-services.json");
  const to = path.join(androidRoot, ...OUT);
  if (!fs.existsSync(from)) {
    fs.rmSync(to, { force: true });
    return false;
  }
  const values = readValues(JSON.parse(fs.readFileSync(from, "utf8").replace(/^\uFEFF/, "")));
  const lines = Object.entries(values).map(([k, v]) => `    <string name="${k}" translatable="false">${escape(v)}</string>`);
  fs.mkdirSync(path.dirname(to), { recursive: true });
  fs.writeFileSync(to, `<?xml version="1.0" encoding="utf-8"?>\n<!-- Lo escribe plugins/firebase-valores.js -->\n<resources>\n${lines.join("\n")}\n</resources>\n`, "utf8");
  return true;
}

module.exports = { readValues, writeFirebaseValues };

if (require.main === module) {
  try {
    const on = writeFirebaseValues(path.join(__dirname, ".."));
    console.log(on ? "Firebase: configurado, los avisos llegan al instante." : "Firebase: falta mobile/google-services.json. Los avisos llegarán con unos minutos de margen.");
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}
