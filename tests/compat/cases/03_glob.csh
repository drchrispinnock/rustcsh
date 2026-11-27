mkdir -p gd/sub; touch gd/a.c gd/b.c gd/c.h gd/.hidden gd/sub/x.c
echo gd/*.c
echo gd/{a,b}.c gd/{x,y}z
echo gd/[ab].c gd/?.h
echo gd/*/*.c
set nonomatch; echo gd/*.zz; unset nonomatch
echo gd/*.zz
echo after
