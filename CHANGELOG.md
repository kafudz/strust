# Changelog

## Unreleased

Rename from `strust` to `vexterm` — breaking; not drop-in compatible
with `strust` packages/shims using the old names.

- Binary renamed `strust` → `vexterm`; package `strust` → `vexterm`;
  crate `strust` → `vexterm`.
- `TERM` is now `vexterm-256color`; the `strust`/`strust-256color`
  terminfo entries were removed. Shells exporting
  `TERM=strust-256color` will get "unknown terminal type" until
  updated (e.g. `export TERM=vexterm-256color`, or delete the export
  and let vexterm set it).
- Environment variables: `VEXTERM_*` only. The former `STRUST_*`
  spellings are no longer read; rename them in shell configs
  (`VEXTERM_FONT`, `VEXTERM_KEYMAP`, `VEXTERM_OSC52`, …).
- Printer spool default is now `vexterm-printer.log` (was
  `strust-printer.log`).
- PKGBUILD: `conflicts`/`replaces` cover `strust` so existing
  installs upgrade cleanly.

## 0.2.0

Breaking rename from the original `st-rs` name (binary, package,
`TERM`, and environment variables all changed; see git history).

## 0.1.0

Initial tagged release: terminal emulator with winit/softbuffer
rendering, PTY sessions, sixel, COLRv1 color fonts, DECRQSS, and
the full test/CI suite.
