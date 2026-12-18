# Changelog

## 0.2.0

Breaking rename from `st-rs` (see 0.1.0): this release is **not**
drop-in compatible with packages/shims using the old names. Bump
intentionally (minor, pre-1.0) rather than a patch/pkgrel change.

- Binary renamed `st-rs` → `strust`; package `st-rs` → `strust`;
  crate `st-rs` → `strust`. The PKGBUILD no longer provides/replaces/
  conflicts `st-rs`, so existing `st-rs` installations do **not**
  auto-upgrade — remove `st-rs` and install `strust` (or keep both;
  they are independent packages).
- `TERM` is now `strust-256color`; the `st-rs`/`st-rs-256color`
  terminfo entries were removed. Shells exporting
  `TERM=st-rs-256color` will get "unknown terminal type" until
  updated (e.g. `export TERM=strust-256color`, or delete the export
  and let strust set it).
- Environment variables: `STRUST_*` only. The former `ST_RS_*` and
  `ST_RUST_*` spellings are no longer read; rename them in shell
  configs (`STRUST_FONT`, `STRUST_KEYMAP`, `STRUST_OSC52`, …).
- Printer spool default is now `strust-printer.log` (was
  `st-rs-printer.log`).
- Renderer fixes: ghost cursor / stale sixel damage after overlay
  moves; black bars on top/bottom after surface resize.

## 0.1.0

Initial tagged release (as `st-rs`): terminal emulator with winit/
softbuffer rendering, PTY sessions, sixel, COLRv1 color fonts,
DECRQSS, and the full test/fuzz/CI suite.
