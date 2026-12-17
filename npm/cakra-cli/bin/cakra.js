#!/usr/bin/env node
// Peluncur: memilih binary native sesuai OS/CPU dari paket platform (optionalDependencies).
"use strict";
const { spawn } = require("child_process");
const path = require("path");

const PLATFORMS = {
  "linux-x64": "cakra-cli-linux-x64",
  "linux-arm64": "cakra-cli-linux-arm64",
  "android-arm64": "cakra-cli-linux-arm64", // Termux: binary statis musl
  "darwin-x64": "cakra-cli-darwin-x64",
  "darwin-arm64": "cakra-cli-darwin-arm64",
  "win32-x64": "cakra-cli-win32-x64",
};

const key = `${process.platform}-${process.arch}`;
const pkg = PLATFORMS[key];
if (!pkg) {
  console.error(`cakra: platform ${key} belum didukung. Lihat https://github.com/zyvex-star/cakra#install`);
  process.exit(1);
}

let bin;
try {
  const pj = require.resolve(`${pkg}/package.json`);
  bin = path.join(path.dirname(pj), "bin", process.platform === "win32" ? "cakra.exe" : "cakra");
} catch (_) {
  console.error(
    `cakra: paket binary '${pkg}' tidak terpasang.\n` +
      "Biasanya karena npm dijalankan dengan --omit=optional / --no-optional. Pasang ulang:\n" +
      "  npm install -g cakra-cli\n" +
      "atau pakai installer lain: https://github.com/zyvex-star/cakra#install"
  );
  process.exit(1);
}

const child = spawn(bin, process.argv.slice(2), { stdio: "inherit" });
for (const sig of ["SIGINT", "SIGTERM", "SIGHUP"]) {
  process.on(sig, () => child.kill(sig));
}
child.on("error", (e) => {
  console.error(`cakra: gagal menjalankan ${bin}: ${e.message}`);
  process.exit(1);
});
child.on("exit", (code, signal) => {
  if (signal) process.kill(process.pid, signal);
  else process.exit(code === null ? 1 : code);
});
