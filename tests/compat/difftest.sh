#!/bin/sh
# Run each script with the C and Rust tcsh and compare stdout, stderr and exit status.
# usage: CBUILD=... [MODE=file|stdin|i] difftest.sh [case.csh ...]
. "$(dirname "$0")/env.sh"
mode=${MODE:-file}
# Run the Rust binary under the name tcsh, so $0 and progname match the C shell.
mkdir -p "$WORK/bin" && ln -sf "$TCSH_RS" "$WORK/bin/tcsh"; RS=$WORK/bin/tcsh
pass=0; fail=0
for c in ${@:-$HERE/cases/*.csh}; do
  name=$(basename $c .csh)
  for which in C R; do
    if [ $which = C ]; then T=$TCSH_C; else T=$RS; fi
    d=$WORK/$name.$which; rm -rf $d; mkdir -p $d; cp $c $d/script.csh
    ( cd $d && case $mode in
        file) env -i PATH=/bin:/usr/bin HOME=$d USER=tester LC_ALL=C $T -f script.csh > out 2> err; echo $? > rc;;
        stdin) env -i PATH=/bin:/usr/bin HOME=$d USER=tester LC_ALL=C $T -f < script.csh > out 2> err; echo $? > rc;;
        i) env -i PATH=/bin:/usr/bin HOME=$d USER=tester LC_ALL=C $T -f -q -i < script.csh > out 2> err; echo $? > rc;;
      esac )
  done
  dc=$WORK/$name.C; dr=$WORK/$name.R
  ok=1
  for f in out err rc; do
    sed -e "s#$dc#WORK#g" -e "s#$TCSH_C#TCSH#g" $dc/$f > $dc/$f.n
    sed -e "s#$dr#WORK#g" -e "s#$RS#TCSH#g" $dr/$f > $dr/$f.n
    cmp -s $dc/$f.n $dr/$f.n || ok=0
  done
  if [ $ok = 1 ]; then pass=$((pass+1)); else fail=$((fail+1)); echo "FAIL $name"
    for f in out err rc; do cmp -s $dc/$f.n $dr/$f.n || { echo "--- $f (C < > Rust)"; diff $dc/$f.n $dr/$f.n | head -${LINES_:-15}; }; done
  fi
done
echo "pass=$pass fail=$fail"
