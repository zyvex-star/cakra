# Cara rilis

Satu sumber versi: `Cargo.toml`. Tag git, paket npm, dan wheel PyPI mengikutinya (workflow menolak jika tag ≠ versi).

## Sekali saja

1. Buat repo GitHub, lalu ganti `zyvex-star/cakra` dengan `USER/REPO` kamu:
   ```sh
   grep -rl "zyvex-star/cakra" . --exclude-dir=target --exclude-dir=.git | xargs sed -i 's#zyvex-star/cakra#USER/REPO#g'
   ```
   (macOS: `sed -i ''`). Ganti juga `zyvex` di `LICENSE`/`authors` bila perlu.
2. **npm**: buat *Automation token* di npmjs.com, simpan di GitHub → Settings → Secrets → `NPM_TOKEN`.
   Nama paket: `cakra-cli` + `cakra-cli-<platform>` (5 paket). Pastikan nama masih bebas.
3. **PyPI**: pakai *Trusted Publishing* (disarankan): pypi.org → Publishing → add pending publisher
   (owner/repo, workflow `release.yml`, environment `pypi`). Alternatif: secret `PYPI_API_TOKEN`.
4. Di GitHub buat Environment bernama `pypi` (Settings → Environments).

## Tiap rilis

```sh
# 1. naikkan versi di Cargo.toml, perbarui CHANGELOG.md
cargo check                       # memperbarui Cargo.lock
git commit -am "release 0.1.0"
git tag v0.1.0
git push origin main v0.1.0
```
Workflow `Release` lalu: membangun 5 binary (Linux x64/arm64 musl, macOS x64/arm64, Windows x64), membuat GitHub Release
+ `SHA256SUMS`, menerbitkan paket npm, dan menerbitkan wheel + sdist ke PyPI. Installer `curl`/PowerShell langsung
memakai rilis terbaru.

## Cek manual sebelum tag

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
python -m unittest discover -s agent/tests -v
maturin build --release && pip install --force-reinstall target/wheels/*.whl && cakra doctor
```

## Jika sebuah job gagal

Job npm/PyPI hanya jalan setelah GitHub Release berhasil, jadi gagal di sana tidak merusak rilis binary. Perbaiki lalu
jalankan ulang job dari tab Actions. Versi yang sudah terbit di npm/PyPI tidak bisa ditimpa: naikkan patch (0.1.1).

## Runner macOS tidak tersedia

Gejala: job macOS "Cancelled" dengan annotation *"The job was not acquired by Runner of type hosted even after multiple
attempts"*. Itu GitHub yang tidak menyediakan runner macOS untuk akunmu (bukan bug kode). Lewati macOS:

- **Selalu** (disarankan sampai runner macOS tersedia): simpan repo variable
  ```sh
  gh variable set SKIP_MACOS --body true -R USER/REPO
  ```
- **Sekali saja**: Actions -> Release -> Run workflow, pilih tag di "Use workflow from", centang `skip_macos`.

Dampaknya: binary dan paket untuk Linux (x64/arm64) dan Windows terbit; npm tanpa paket darwin; wheel macOS tidak ada.
Pengguna macOS tetap bisa: `pipx install cakra-cli` (membangun dari sdist bila Rust terpasang) atau `install.sh`
(membangun dari source bila `cargo` ada) atau `cargo install --git https://github.com/USER/REPO`.
Hapus variable `SKIP_MACOS` kalau runner macOS sudah tersedia (cek: Settings -> Billing, tambahkan metode pembayaran).

## Memindahkan tag setelah memperbaiki kode

Aman hanya jika belum ada versi itu di npm/PyPI:
```sh
git tag -f v0.1.0 && git push -f origin v0.1.0
```

## Membersihkan versi npm yang salah terbit

Versi npm tidak bisa ditimpa. Beri tanda usang (jangan unpublish):
```sh
npm login
npm deprecate "cakra-cli@<0.1.0" "placeholder tanpa binary, pakai versi 0.1.0 atau lebih baru"
```
`latest` otomatis pindah ke 0.1.0 saat rilis CI terbit.
