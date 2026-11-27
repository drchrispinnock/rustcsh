sleep 0.1 &
wait
echo done waiting
(echo sub; exit 3)
echo status $status
true | false
echo $status
false | true
echo $status
echo `exit 4`; echo $status
