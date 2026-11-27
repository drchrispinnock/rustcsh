setenv FOO bar
printenv FOO
echo $FOO
unsetenv FOO
printenv FOO
echo $status
setenv PATH /bin:/usr/bin
echo $path
set path = (/usr/bin /bin)
printenv PATH
