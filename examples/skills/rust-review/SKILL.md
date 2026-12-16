---
name: rust-review
description: Review kode Rust (ownership, error handling, unsafe, performa) dan beri saran konkret. Gunakan saat user minta review/audit file .rs.
---

# Rust Review

1. Baca file target dengan `read`, lalu `bash: cargo check` untuk melihat warning.
2. Periksa berurutan:
   - `unwrap()/expect()` di jalur produksi -> ganti dengan `?` atau error bermakna
   - clone berlebihan, alokasi di loop panas
   - `unsafe` tanpa komentar SAFETY
   - blocking call di dalam async
3. Keluarkan temuan sebagai daftar: `file:baris - masalah - perbaikan`.
4. Jangan mengubah kode kecuali user meminta; tawarkan patch via `edit`.
