#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const realCli = require.resolve("@expo/cli", {
  paths: [require.resolve("expo/package.json")],
});

const args = process.argv.slice(2);
const MAX_ATTEMPTS = 3;

// En Windows con Node 24, los addons nativos N-API de Tailwind/LightningCSS pueden
// lanzar STATUS_ACCESS_VIOLATION (0xC0000005) al cerrar el proceso. Casi siempre
// ocurre DESPUÉS de escribir el bundle y el sourcemap, pero a veces corta el
// sourcemap a medias (JSON sin cerrar) y el paso compose-source-maps de Gradle
// falla. Por eso se valida que ambos archivos estén completos y, si no, se repite.
const isWinTeardownCrash = (code) =>
  process.platform === "win32" && (code === -1073741819 || code === 3221225477);

const getArg = (flag) => {
  const idx = args.indexOf(flag);
  return idx >= 0 && idx + 1 < args.length ? args[idx + 1] : null;
};

function isFresh(filePath, minBytes, startedAt) {
  if (!filePath) return true;
  const abs = path.resolve(filePath);
  if (!fs.existsSync(abs)) return false;
  const stat = fs.statSync(abs);
  return stat.size >= minBytes && stat.mtimeMs >= startedAt - 2000;
}

/** El sourcemap tiene que ser JSON completo: si el cierre lo cortó, no sirve. */
function isCompleteJson(filePath) {
  if (!filePath) return true;
  try {
    JSON.parse(fs.readFileSync(path.resolve(filePath), "utf8"));
    return true;
  } catch {
    return false;
  }
}

function outputsAreValid(startedAt) {
  const bundleOut = getArg("--bundle-output");
  const mapOut = getArg("--sourcemap-output");
  return Boolean(bundleOut) && isFresh(bundleOut, 50_000, startedAt) && isFresh(mapOut, 1000, startedAt) && isCompleteJson(mapOut);
}

let code = 1;
for (let attempt = 1; attempt <= MAX_ATTEMPTS; attempt += 1) {
  const startedAt = Date.now();
  const res = spawnSync(process.execPath, [realCli, ...args], { stdio: "inherit" });
  code = res.status ?? 1;
  if (code === 0) process.exit(0);
  if (!(isWinTeardownCrash(code) && args[0] === "export:embed")) break;
  if (outputsAreValid(startedAt)) process.exit(0);
  if (attempt < MAX_ATTEMPTS) {
    console.warn(`[expo-cli-wrapper] El bundler se cerró antes de terminar el sourcemap; reintento ${attempt + 1}/${MAX_ATTEMPTS}.`);
  }
}

process.exit(code);
