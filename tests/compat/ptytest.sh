#!/bin/sh
# Drive both shells through a pseudo-terminal (editor, completion, spelling,
# job control, autologout) and compare what ends up on the screen.
# usage: CBUILD=... ptytest.sh [jobs complete complete2 spell autologout]
# autologout takes about a minute.
. "$(dirname "$0")/env.sh"
PTY_FIXTURE=$WORK/fixture; export PTY_FIXTURE
rm -rf "$PTY_FIXTURE"; mkdir -p "$PTY_FIXTURE/adir" "$PTY_FIXTURE/bdir"
touch "$PTY_FIXTURE/afile.c" "$PTY_FIXTURE/bfile.h"
rc=0
for t in ${@:-jobs complete complete2 spell}; do
  python3 "$HERE/pty/$t.py" "$TCSH_C"  2>/dev/null | sed 's/([0-9]*,/(PID,/' > "$WORK/$t.C"
  python3 "$HERE/pty/$t.py" "$TCSH_RS" 2>/dev/null | sed 's/([0-9]*,/(PID,/' > "$WORK/$t.R"
  if cmp -s "$WORK/$t.C" "$WORK/$t.R"; then echo "SAME $t"; else echo "DIFF $t"; diff "$WORK/$t.C" "$WORK/$t.R" | head -20; rc=1; fi
done
exit $rc
