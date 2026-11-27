# rustcsh

A port of [tcsh](https://github.com/tcsh-org/tcsh), the Berkeley C shell with a
command-line editor and programmable completion, to Rust. It follows the C
code module by module and reproduces its behaviour, including error messages
and csh quirks. It passes the tcsh autotest suite.

```sh
cargo build --release
./target/release/rustcsh
```

It needs a Unix with ncurses (for the termcap builtins). Development has been on macOS.

Not yet ported: NLS message catalogs (messages are tcsh's default English
texts), and the editor redraws with ANSI escape sequences rather than the
terminal's termcap strings.

See `CLAUDE.md` for the source layout and the conformance test harnesses.

## License

BSD 3-clause, inherited from tcsh. See [LICENSE.md](LICENSE.md).
