foreach v (1 2 3 x)
switch ($v)
case 1:
  echo one
case 2:
  echo two
  breaksw
case [3-9]:
  echo digit
  breaksw
default:
  echo dflt
endsw
end
