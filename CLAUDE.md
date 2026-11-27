# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

rustcsh: a faithful Rust port of tcsh (C sources: https://github.com/tcsh-org/tcsh). It must reproduce csh quirks and error texts exactly, so port C semantics rather than redesigning them. The spec is the C behaviour itself, the tcsh man page and the tcsh autotest suite (`tests/*.at` in the C tree). The C tree is not in this repo; the harnesses take its location as a setting.

## Build & test

```sh
cargo build --release                     # binary: target/release/rustcsh
# Conformance harnesses compare against a C tcsh. TCSH_SRC = tcsh C source tree,
# CBUILD = a configured C build dir where `make check` has been run once
# (generates $TCSH_SRC/tests/testsuite and $CBUILD/atconfig, atlocal).
TCSH_SRC=<c-src> CBUILD=<c-build> tests/compat/autotest.sh [-k keyword | N]   # tests/*.at vs rustcsh
CBUILD=<c-build> MODE=file|stdin|i tests/compat/difftest.sh  # tests/compat/cases/*.csh, C vs Rust output
CBUILD=<c-build> tests/compat/ptytest.sh [jobs complete complete2 spell autologout]   # editor/job control via a pty
python3 tools/gen_tables.py <c-src> <c-build>   # regenerate errors.rs, cmap_table.rs, gen/*.rs
TCSH_RS_DEBUG=1 rustcsh ...               # print a backtrace for every stderror() (to SHDIAG, since closem() closes fd 2)
```

- autotest.sh symlinks the binary as `tcsh`, because the `.at` tests run `tcsh` by name.
- difftest's `10_jobs` and `36_kill` differ only in PIDs.
- On macOS tests 49 and 112 can fail for both C and Rust when the work dir does not allow setgid bits; they pass from /tmp.
- The binary is named `rustcsh`; `main.rs` treats that name like `tcsh` (C switches to csh behaviour for other names: `%#` prompt char, `echo_style`, `$SHELL`).

## Architecture

Module ↔ C file map: `lex.rs`=sh.lex.c (input buffering, `!` history), `parse.rs`=sh.parse.c (alias + parse tree), `sem.rs`=sh.sem.c, `exec.rs`=sh.exec.c, `dol.rs`=sh.dol.c (+heredoc, `$'..'`), `glob.rs`=sh.glob.c+glob.c (+backquote eval), `set.rs`=sh.set.c, `exp.rs`=sh.exp.c, `func.rs`=sh.func.c+sh.init.c (builtin table, `search()` for if/while/switch/goto), `proc.rs`=sh.proc.c, `dir.rs`=sh.dir.c, `hist.rs`=sh.hist.c, `prompt.rs`=tc.prompt.c+tc.func.c (special aliases, tilde cache), `lsf.rs`=ls-F + tw.color.c, `editor.rs`=ed.* + tw.parse.c/tw.comp.c completion + tw.spell.c + bindkey, `term.rs`=ed.screen.c termcap (via system ncurses) + ed.term.c setty, `who.rs`=tc.who.c watch/log, `sig.rs`=queued signals + setalarm/autologout, `shell.rs`=globals, sh.err.c, sh.print.c, sh.misc.c, the `process()` loop and `source`; `main.rs`=sh.c `main()`. `errors.rs`, `cmap_table.rs`, `gen/keymaps.rs`, `gen/termcaps.rs` and `gen/ttymodes_<os>.rs` (one per OS, picked by `cfg` in main.rs) are generated from sh.err.c, sh.char.c, ed.defns.c, ed.screen.c and ed.term.c (the last two from the preprocessed C, since the masks are OS-specific).

Key design points:
- One `Shell` struct holds every C global; C functions are `impl Shell` methods in the matching module.
- `stderror()` → `reset()` is `std::panic::resume_unwind(Reset)`; `catch_reset()` plays the role of `setexit()`. State the C cleanup stack would restore is restored explicitly around `catch_reset` (e.g. `srcunit`, `doeval`). An error unwinding out of `process_one` sets `haderr` (mirrors C's `cleanup_reset()` check), so errors in sourced files abort enclosing non-interactive levels.
- Strings are `Vec<u32>` (`Str`) with `QUOTE` = 0x8000_0000 exactly as C's wide `Char`; word lists are `Vec<Str>` where index `len` plays the role of the circular-list sentinel.
- Script input is buffered entirely in `fbuf` (never discarded), so loop/goto seek positions are plain indexes (`Ain::File(n)`); position 0 doubles as C's "unknown end" marker.
- `TermH` (`term_h_val`) stays 0 until the editor initialises, as in C; that is why non-interactive `kill -l`/`ls-F` print one item per line.
