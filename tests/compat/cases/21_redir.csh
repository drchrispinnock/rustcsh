set noclobber
echo a > f1
echo b > f1
echo c >! f1
cat f1
echo d >> f1
cat f1
ls /nonexistent_dir >& f2
cat f2
ls /nonexistent_dir |& sed s/ls/LS/
echo x >>& f3; cat f3
unset noclobber
(echo out; echo err > /dev/stderr) >& f4; sort f4
