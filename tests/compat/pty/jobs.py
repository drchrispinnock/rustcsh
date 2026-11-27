import os, pty, sys, time, select, re
def run(shell, inputs, delay=0.4):
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(os.environ['PTY_FIXTURE'])
        os.execve(shell, [shell, '-f'], {'PATH':'/bin:/usr/bin','HOME':'/tmp','TERM':'dumb','USER':'tester','LC_ALL':'C'})
    out = b''
    def drain(t):
        nonlocal out
        end = time.time()+t
        while time.time() < end:
            r,_,_ = select.select([fd],[],[],0.05)
            if r:
                try: d = os.read(fd, 4096)
                except OSError: return
                if not d: return
                out += d
    drain(0.5)
    for s in inputs:
        if isinstance(s, float): drain(s); continue
        os.write(fd, s.encode() if isinstance(s,str) else s)
        drain(delay)
    drain(0.5)
    try: os.kill(pid, 9)
    except: pass
    return out
shell = sys.argv[1]
inputs = ["sleep 30\n", 0.3, b"\x1a", "jobs\n", "bg\n", "jobs\n", "fg %1\n", 0.3, b"\x1a", "kill -9 %1\n", 0.3, "\n", "echo $status\n", "sleep 1 | sleep 30\n", 0.3, b"\x03", "jobs\n", "exit\n"]
o = run(shell, inputs).decode('utf8','replace')
o = re.sub(r'\[(\d)\] \d+', r'[\1] PID', o)
print(o)
