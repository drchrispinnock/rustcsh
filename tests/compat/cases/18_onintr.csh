onintr cleanup
echo before
kill -INT $$
echo notreached
cleanup:
echo cleanup ran
