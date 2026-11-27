set echo_style = sysv
echo 'a\tb\nc'
echo 'x\c'
echo
set echo_style = bsd
echo -n 'a\tb'
echo
set echo_style = both
echo -n 'p\tq'
echo
glob a b c
echo
