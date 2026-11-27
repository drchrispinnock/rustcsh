foreach i (a b c)
  if ($i == b) continue
  echo item $i
end
set i = 0
while ($i < 10)
  @ i++
  if ($i == 4) break
  echo w $i
end
switch (foo.c)
case *.h:
  echo header
  breaksw
case *.c:
  echo source
  breaksw
default:
  echo other
endsw
goto skip
echo notprinted
skip:
echo after goto
if (1) then
  echo yes
else if (0) then
  echo no
else
  echo no2
endif
repeat 3 echo rep
