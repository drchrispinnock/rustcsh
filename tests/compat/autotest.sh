#!/bin/sh
# Run the C autotest suite (tests/*.at) against the Rust binary.
# usage: TCSH_SRC=... CBUILD=... autotest.sh [testsuite args, e.g. -k aliases or 12 15-20]
# On macOS tests 49 and 112 fail for the C build too (setgid bits).
. "$(dirname "$0")/env.sh"
: "${TCSH_SRC:?set TCSH_SRC to the tcsh C source tree}"
[ -f "$TCSH_SRC/tests/testsuite" ] || { echo "run 'make check' in $CBUILD first to generate tests/testsuite" >&2; exit 1; }
cp "$CBUILD/atconfig" "$CBUILD/atlocal" "$WORK/"
# The .at files run `tcsh` by name, so put the Rust binary on the path under that name.
mkdir -p "$WORK/bin" && ln -sf "$TCSH_RS" "$WORK/bin/tcsh"
cd "$WORK" && env - PATH="$PATH" USER="$USER" LC_ALL=C \
    /bin/sh "$TCSH_SRC/tests/testsuite" AUTOTEST_PATH="$WORK/bin" "$@"
