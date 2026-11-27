set i = 0
while ($i < 3)
  echo line $i | sed 's/line/LINE/'
  @ i++
end
foreach x (`seq 1 3`)
  foreach y (a b)
    echo $x$y
  end
end
