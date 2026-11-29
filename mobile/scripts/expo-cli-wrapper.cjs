#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const realCli = require.resolve("@expo/cli", {
  paths: [require.resolve("expo/package.json")],
});

const args = process.argv.slice(2);
const startedAt = Date.now();
const res = spawnSync(process.execPath, [realCli, ...args], {
  stdio: "inherit",
});

const code = res.status ?? 1;
if (code === 0) process.exit(0);

// En Windows con Node 24, los addons nativos N-API de Tailwind/LightningCSS pueden
// lanzar STATUS_ACCESS_VIOLATION (0xC0000005) al cerrar el proceso DESPUÉS de escribir
// completamente el bundle y el sourcemap. Verificamos integridad de los archivos antes
// de aceptar la salida como válida.
const isWinTeardownCrash =
  process.platform === "win32" && (code === -1073741819 || code === 3221225477);

if (isWinTeardownCrash && args[0] === "export:embed") {
  const getArg = (flag) => {
    const idx = args.indexOf(flag);
    return idx >= 0 && idx + 1 < args.length ? args[idx + 1] : null;
  };
  const bundleOut = getArg("--bundle-output");
  const mapOut = getArg("--sourcemap-output");

  const isFreshAndNonEmpty = (filePath, minBytes) => {
    if (!filePath) return true;
    const abs = path.resolve(filePath);
    if (!fs.existsSync(abs)) return false;
    const stat = fs.statSync(abs);
    return stat.size >= minBytes && stat.mtimeMs >= startedAt - 2000;
  };

  if (bundleOut && isFreshAndNonEmpty(bundleOut, 50_000) && isFreshAndNonEmpty(mapOut, 1000)) {
    process.exit(0);
  }
}

process.exit(code);
