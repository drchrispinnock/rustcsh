# License

rustcsh is a port to Rust of tcsh (<https://github.com/tcsh-org/tcsh>). It is
a derivative work of the tcsh C sources and keeps their licence: the
three-clause BSD licence of the Regents of the University of California. The
copyright notices and licence below must be kept in every copy of this
software, in source and binary form.

## Original tcsh / csh code

The Rust modules in `src/` are translated from the tcsh C sources, which carry
the following notices. The tables in `src/errors.rs`, `src/cmap_table.rs` and
`src/gen/` are generated from those C sources by `tools/gen_tables.py`.

```
Copyright (c) 1980, 1991 The Regents of the University of California.
All rights reserved.
```

`src/glob.rs` also contains code ported from `glob.c`:

```
Copyright (c) 1989 The Regents of the University of California.
All rights reserved.

This code is derived from software contributed to Berkeley by
Guido van Rossum.
```

`src/lsf.rs` also contains code ported from `tw.color.c`:

```
Copyright (c) 1998 The Regents of the University of California.
All rights reserved.
```

All three notices are under this licence:

```
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
1. Redistributions of source code must retain the above copyright
   notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the distribution.
3. Neither the name of the University nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE REGENTS AND CONTRIBUTORS ``AS IS'' AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED.  IN NO EVENT SHALL THE REGENTS OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS
OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
SUCH DAMAGE.
```

## The Rust port

The Rust translation, the test harness in `tests/` and the scripts in
`tools/` are distributed under the same three-clause BSD licence as above.
They add no further conditions.

```
Copyright (c) 2026 Chris Pinnock.
All rights reserved.
```

## Not included

The tcsh distribution also contains files under other licences: Carnegie
Mellon University (`ma.setp.c`), Joypace Ltd (`vms.termcap.c`), Christos
Zoulas (`dotlock.c`), and the GNU autoconf/gettext build scripts (FSF, GPL
with exception, X11). None of that code is ported into or shipped with this
repository. The tcsh test suite (`tests/*.at`) and man page, which the
harness in `tests/compat/` uses as a reference, are also not included. Get
them from the tcsh distribution.

rustcsh is not endorsed by the University of California or the tcsh
maintainers.
