import os, pty, sys, time, select
shell=sys.argv[1]
pid, fd = pty.fork()
if pid == 0:
    os.chdir(os.environ['PTY_FIXTURE'])
    os.execve(shell, [shell, '-f'], {'PATH':'/bin:/usr/bin','HOME':'/tmp','TERM':'dumb','USER':'tester','LC_ALL':'C'})
out=b''
def drain(t):
    global out
    end=time.time()+t
    while time.time()<end:
        r,_,_=select.select([fd],[],[],0.1)
        if r:
            try: d=os.read(fd,4096)
            except OSError: return
            if not d: return
            out+=d
drain(0.5); os.write(fd,b"set autologout=1\n"); drain(64)
print(out.decode()); print(os.waitpid(pid, os.WNOHANG))
