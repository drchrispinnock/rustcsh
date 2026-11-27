set a = `echo one two`
echo $#a $a
set b = "`echo one two`"
echo $#b $b
echo `printf 'x\ny\n'`
echo "`printf 'x\ny\n'`"
set c = `echo '*'`
echo $c
cat << END
line $a[1]
`echo cmd`
END
cat << 'END'
line $a[1]
END
