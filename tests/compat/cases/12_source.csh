echo 'echo sourced $argv' > s1.csh
source s1.csh a b
echo 'set foo = 42' > s2.csh
source s2.csh
echo $foo
eval 'echo evaluated; set e = 1'
echo $e
