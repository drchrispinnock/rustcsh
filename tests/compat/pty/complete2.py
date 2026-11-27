import os, pty, sys, time, select, re
def run(shell, inputs, delay=0.3):
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(os.environ['PTY_FIXTURE'])
        os.execve(shell, [shell, '-f'], {'PATH':'/bin:/usr/bin','HOME':'/tmp','TERM':'xterm','USER':'tester','LC_ALL':'C'})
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
    drain(0.3)
    try: os.kill(pid, 9)
    except: pass
    return out
def screen(b):
    # crude terminal emulation: track lines, handle \r, \n, ESC[K/J, ESC[nC, ESC[nA, ESC[@ insert
    lines=['']; r=0; c=0
    i=0; s=b.decode('utf8','replace')
    while i < len(s):
        ch=s[i]
        if ch=='\x1b':
            m=re.match(r'\x1b\[(\d*)([A-Za-z@])', s[i:])
            if m:
                n=int(m.group(1) or 1); op=m.group(2)
                if op=='C': c+=n
                elif op=='D': c=max(0,c-n)
                elif op=='A': r=max(0,r-n)
                elif op=='B': r+=n
                elif op=='G': c=n-1
                elif op in 'KJ':
                    lines[r]=lines[r][:c]
                    if op=='J': del lines[r+1:]
                elif op=='@': lines[r]=lines[r][:c]+' '*n+lines[r][c:]
                elif op=='P': lines[r]=lines[r][:c]+lines[r][c+n:]
                i+=len(m.group(0)); continue
            i+=1; continue
        if ch=='\r': c=0
        elif ch=='\n':
            r+=1
            while len(lines)<=r: lines.append('')
        elif ch=='\x07': pass
        elif ch=='\b': c=max(0,c-1)
        else:
            L=lines[r]
            if len(L)<c: L=L+' '*(c-len(L))
            lines[r]=L[:c]+ch+L[c+1:]; c+=1
        i+=1
    return '\n'.join(l.rstrip() for l in lines)
shell = sys.argv[1]
inputs = ["complete echo 'p/1/(alpha beta)/' 'n/-v/s/' 'c/--/(long short)//' 'p/3/f:*.c/'\r", "echo al\t\r", "echo --lo\t\r", "echo -v hist\t\r", "echo a b af\t\r", "complete cd 'p/1/d/'\r", "cd a\t\r", "pwd\r", "cd ..\r", "echo ~roo\t\r", "echo $histo\t\r", "set autolist\r", "echo /usr/li\t\r", "echo xyz\t\r", "exit\r"]
xinputs = ["complete cd 'p/1/d/'\r", "cd a\t", "\x15", "complete foo 'p/1/(alpha beta)/' 'p/2/f:*.c/'\r", "foo al\t", "af\t\x04", "\x15", "complete xx 'n/-v/s/' 'c/--/(long short)//'\r", "xx --lo\t", "\x15", "xx -v his\t", "\x15", "ls b\t\x04", "\x15", "echo $ver\t", "\x15exit\r"]
print(screen(run(shell, inputs)))
