echo hello | tr a-z A-Z
echo a b c > out1; cat out1; echo more >> out1; cat < out1
set x = (one two three four)
echo $x[2-3] $x[$#x] $#x $%x[1] ${x[1]}y
echo $x:q
set y = /usr/local/lib/libfoo.so.1
echo $y:h $y:t $y:r $y:e $y:h:t
echo $y:s/lib/LIB/ $y:gs/lib/LIB/
set z = "a b c"
echo $z:q $#z
@ n = 10 / 3; echo $n
@ n += 5 ; echo $n
@ n++ ; echo $n
@ m = ( 2 + 3 ) * 4 ; echo $m
@ b = ( 5 > 3 ) && ( 2 < 1 ) ; echo $b
echo $?x $?nonexistent
