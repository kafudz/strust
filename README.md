# Strust

A small Rust port of suckless `st` — winit/softbuffer window,
portable-pty child processes, software rendering. This crate's own code
forbids `unsafe` (`#![forbid(unsafe_code)]`); platform dependencies
(winit, x11rb, portable-pty, arboard, swash) contain unsafe code internally,
as any FFI-backed stack must.

## Build

```sh
cargo build --release
cargo test
tic -sx -o "$HOME/.terminfo" strust.info   # terminfo for strust-256color
```

## Usage

```
Strust [-aiv] [-c class] [-f font] [-g geometry] [-n name] [-o iofile]
        [-t title] [-T title] [-w windowid] [[-e] command [args ...]]
```

`-a` disables the alternate screen; `-l`/`-i` are accepted but unsupported.
Defaults live in `src/config.rs`: JetBrainsMono Nerd Font Mono (real SemiBold
for bold, Nerd/CJK/color-emoji fallbacks when installed), pastel theme on a
`#121314` background, 15px internal border. Rasterization is swash-first
(hinted) and is the only rasterizer; fontdue is retained solely for font
parsing/metrics (`has_glyph`, advances, line metrics). Glyphs swash cannot
rasterize (color/oversized outlines) render a visible `.notdef` substitute.

Environment: `ST_RS_FONT`, `ST_RS_BOLD_FONT`, `ST_RS_FALLBACK_FONTS`,
`ST_RS_CJK_FONT` / `ST_RS_CJK_REGION`, `ST_RS_COLOR_EMOJI_FONT`,
`ST_RS_OSC52` (`write`/`read-write`, off by default). The legacy `ST_RUST_*`
spellings are still accepted as fallbacks (renamed from st-rs, originally st-rust).

Keys: copy/paste `Ctrl+Shift+C/V`, `Shift+Insert` / `Ctrl+Shift+Y` (PRIMARY),
middle-click paste (PRIMARY), mouse select (double-click word, triple-click
line), `Alt`+drag or `Ctrl+Shift`+drag block selection, `Shift+PgUp/PgDn`
scrollback, `Ctrl+Shift+PgUp/PgDn` zoom, `Ctrl+Shift+Home` reset zoom.

Also supported: IRM insert mode (`CSI 4h`), DECSCNM reverse video
(`CSI ?5h`), word delimiters (`config::WORD_DELIMITERS`,
`STRUST_WORD_DELIMITERS` (legacy `ST_RS_*`/`ST_RUST_*` also accepted)), key remaps (`ST_RS_KEYMAP="F9=\e[20~;q=quit"`),
DEC printer spooling (`CSI 5i` / `?5i` / `4i` → `ST_RS_PRINTER_FILE`,
default `$XDG_RUNTIME_DIR/Strust-printer.log`, falling back to
`/tmp/Strust-printer.log`; opened `O_NOFOLLOW` with `0600` perms), window
operations (`CSI …t` reports and
resizes), sixel images, simplified bidirectional text (unified RTL run
reversal at draw time; logical order preserved for copy), and COLRv1 color
fonts via a bounded painter fallback (solid/gradient fills, transforms,
clips, layers; separable blend modes fall back to SourceOver).

Not yet: full UAX #9 bidi embedding, COLRv1 gradient focal points, extensive
COLR blend modes.

## License

MIT — see `LICENSE` (upstream `st` notice retained).
