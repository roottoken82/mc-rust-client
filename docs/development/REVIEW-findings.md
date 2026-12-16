# Security/correctness review — findings

Reviewer: `code-review` agent (deepseek-flash), read-only, against commit `01449d3`.
Verdicts per file. Severity HIGH/MED/LOW.

## auth/src/lib.rs — token storage

Core crypto sound: AES-256-GCM (ring), random 96-bit nonces, machine key or
PBKDF2-HMAC-SHA256 passphrase key, header bound as AAD, 0600 files, `create_new`.

- LOW `auth/src/lib.rs:125` — PBKDF2 100_000 iterations below ~600k guidance;
  count hard-coded in header. Fix: raise to ≥600k + write KDF params in header.
- LOW `auth/src/lib.rs:54-63` — `Account`/`AccountStore` derive `Debug` → tokens
  print verbatim. Fix: manual redacting `Debug`.

## minecraft + process — launch command

Shell injection: safe (`std::process::Command`, `.arg()` per value, no shell).

- MED `platform/src/process.rs:29` — spawn failure embeds full argv incl.
  `--accessToken <token>`; shown in UI banner. Fix: redact args after
  `--accessToken`/`--session`.
- MED `minecraft/src/lib.rs` — library paths from remote JSON not validated;
  absolute/`..` paths escape `libraries_dir` (download + classpath + natives).
  Fix: reject absolute/root/`..` components; verify `libraries_dir.join(rel)`
  stays under `libraries_dir`.

## modpacks/src/lib.rs — safe_extract / mrpack

- MED `safe_relative_path` misses Windows trailing dot/space and reserved names
  (`CON`, `NUL`, `COM1`). Fix: reject components whose trim of `.`/` ` is empty
  or `..`, reject `:`, reject reserved names case-insensitively.
- MED `file.hashes["sha1"]` optional → unverified download into `mods/`. Fix:
  require `sha1` (or a supported strong hash) or fail; https-only for untrusted.
- LOW pre-existing symlink inside dest followed by `File::create`. Optional.

## downloads/src/lib.rs — checksum / atomic rename

- MED resume parses only total from `Content-Range`, never validates range start
  == existing nor final == total. Fix: parse `start-end/total`, require start ==
  existing (else fresh request), verify downloaded == total.
- LOW non-Unix replace fallback deletes existing then renames (loss on crash).
  Fix: backup-then-rename, or `ReplaceFileW` on Windows.

## core/src/sync.rs vs Java mirror — contract

Consistent: schema v1, field names, merge rule, future-schema rejection,
atomic save.

- LOW Java `normalize()` clamps (x/y 0..1, scale>0, fps>=0, renderDistance
  0.5..1.0); Rust does not → round-trip divergence. Fix: clamp in Rust too.
- LOW serde hard-fails on unknown enum/null map values; Gson tolerates →
  malformed payload can block launch on Rust only. Fix: tolerant defaults.
