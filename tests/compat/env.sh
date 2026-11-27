# Shared settings for the compat scripts. Override any of these in the environment.
#   CBUILD   configured C build directory (has tcsh, atconfig, atlocal; `make check` run once)
#   TCSH_C   C tcsh binary            (default: $CBUILD/tcsh)
#   TCSH_SRC tcsh C source tree (has tests/testsuite after `make check`; used by autotest.sh)
#   TCSH_RS  Rust binary              (default: target/release/rustcsh in this repo)
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)              # this repo
: "${CBUILD:?set CBUILD to a configured C build directory}"
CBUILD=$(cd "$CBUILD" && pwd)
TCSH_C=${TCSH_C:-$CBUILD/tcsh}
TCSH_RS=${TCSH_RS:-$ROOT/target/release/rustcsh}
WORK=${WORK:-${TMPDIR:-/tmp}/tcsh-compat.$$}
mkdir -p "$WORK"
