if ( -d /tmp ) echo isdir
if ( ! -f /nonexistent ) echo notfile
if ( abc =~ a* ) echo match
if ( abc !~ b* ) echo nomatch
@ x = 7 % 3 ; echo $x
@ x = 1 << 4 ; echo $x
@ x = ~ 0 ; echo $x
@ x = -5 + 2 ; echo $x
echo { true } { false }
if ( { grep -q root /etc/passwd } ) echo found
