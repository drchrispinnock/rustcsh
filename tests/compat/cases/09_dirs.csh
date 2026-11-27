cd /tmp
echo $cwd
pushd /usr
pushd /bin
dirs
popd
dirs -v
cd -
echo $cwd
