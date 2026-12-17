#!/usr/bin/env node
// Membuat paket npm dari binary hasil build:
//   node scripts/build-npm.mjs --version 0.1.0 --artifacts dist --out npm-out [--strict]
// Mengharapkan <artifacts>/bin-<target>/cakra[.exe]. Tanpa --strict, platform yang binary-nya
// tidak ada dilewati (berguna untuk uji lokal).
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const opt = (n, d) => (args.includes(`--${n}`) ? args[args.indexOf(`--${n}`) + 1] : d);
const version = opt("version");
const artifacts = path.resolve(opt("artifacts", "dist"));
const out = path.resolve(opt("out", "npm-out"));
const strict = args.includes("--strict"); // tanpa flag / dengan --partial: platform tanpa binary dilewati
if (!version || !/^\d+\.\d+\.\d+([-+].+)?$/.test(version)) {
  console.error("gunakan --version X.Y.Z");
  process.exit(1);
}

const PLATFORMS = [
  { name: "linux-x64", target: "x86_64-unknown-linux-musl", os: ["linux"], cpu: ["x64"], exe: "cakra" },
  { name: "linux-arm64", target: "aarch64-unknown-linux-musl", os: ["linux", "android"], cpu: ["arm64"], exe: "cakra" },
  { name: "darwin-x64", target: "x86_64-apple-darwin", os: ["darwin"], cpu: ["x64"], exe: "cakra" },
  { name: "darwin-arm64", target: "aarch64-apple-darwin", os: ["darwin"], cpu: ["arm64"], exe: "cakra" },
  { name: "win32-x64", target: "x86_64-pc-windows-msvc", os: ["win32"], cpu: ["x64"], exe: "cakra.exe" },
];

const base = JSON.parse(fs.readFileSync(path.join(root, "npm/cakra-cli/package.json"), "utf8"));
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });

const built = [];
for (const p of PLATFORMS) {
  const src = path.join(artifacts, `bin-${p.target}`, p.exe);
  if (!fs.existsSync(src)) {
    if (strict) {
      console.error(`binary tidak ditemukan: ${src}`);
      process.exit(1);
    }
    console.warn(`lewati ${p.name} (tidak ada ${src})`);
    continue;
  }
  const name = `cakra-cli-${p.name}`;
  const dir = path.join(out, name);
  fs.mkdirSync(path.join(dir, "bin"), { recursive: true });
  fs.copyFileSync(src, path.join(dir, "bin", p.exe));
  fs.chmodSync(path.join(dir, "bin", p.exe), 0o755);
  fs.copyFileSync(path.join(root, "LICENSE"), path.join(dir, "LICENSE"));
  fs.writeFileSync(
    path.join(dir, "package.json"),
    JSON.stringify(
      {
        name,
        version,
        description: `Binary Cakra untuk ${p.name} (dipasang otomatis oleh cakra-cli)`,
        license: "MIT",
        author: "Zyvex",
        os: p.os,
        cpu: p.cpu,
        files: ["bin", "LICENSE"],
        repository: base.repository,
      },
      null,
      2
    ) + "\n"
  );
  fs.writeFileSync(path.join(dir, "README.md"), `# ${name}\n\nBinary native Cakra. Pasang \`cakra-cli\`, bukan paket ini.\n`);
  built.push(name);
}

const main = path.join(out, "cakra-cli");
fs.mkdirSync(path.join(main, "bin"), { recursive: true });
fs.copyFileSync(path.join(root, "npm/cakra-cli/bin/cakra.js"), path.join(main, "bin/cakra.js"));
fs.chmodSync(path.join(main, "bin/cakra.js"), 0o755);
fs.copyFileSync(path.join(root, "README.md"), path.join(main, "README.md"));
fs.copyFileSync(path.join(root, "LICENSE"), path.join(main, "LICENSE"));
base.version = version;
base.optionalDependencies = Object.fromEntries(built.map((n) => [n, version]));
fs.writeFileSync(path.join(main, "package.json"), JSON.stringify(base, null, 2) + "\n");

console.log(`dibuat di ${out}: ${built.join(", ")} + cakra-cli`);
// urutan publish: paket platform dulu, paket utama terakhir
fs.writeFileSync(path.join(out, "publish-order.txt"), [...built, "cakra-cli"].join("\n") + "\n");
