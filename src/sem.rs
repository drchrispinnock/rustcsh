//! sh.sem.c: command execution, forking and i/o redirection.
use crate::chars::*;
use crate::errors::*;
use crate::func::{Biltin, B};
use crate::glob::*;
use crate::parse::*;
use crate::printf::Arg;
use crate::set::*;
use crate::shell::*;

impl Shell {
    pub fn execute(
        &mut self,
        t: Option<&mut Command>,
        mut wanttty: i32,
        pipein: Option<[i32; 2]>,
        pipeout: Option<&mut [i32; 2]>,
        do_glob: bool,
    ) {
        let t = match t {
            None => return,
            Some(t) => t,
        };
        let mut pipeout = pipeout;
        // implicit cd
        if self.implicit_cd != 0
            && (self.intty || self.intact)
            && t.dcom.len() == 1
            && !t.dcom[0].is_empty()
            && !self.noexec
        {
            let w0 = t.dcom[0].clone();
            let mut s_cname: Option<Str> = self.dollar(&w0);
            if let Some(sc) = s_cname.clone() {
                if sc.first() == Some(&('~' as Char)) {
                    let mut e = 1;
                    while e < sc.len() && sc[e] != '/' as Char {
                        e += 1;
                    }
                    let mut buf: Str = Vec::new();
                    if e != 1 {
                        let name: Str = sc[1..e].to_vec();
                        match self.gethdir(&name) {
                            Some(h) => buf.extend(h),
                            None => buf.extend(name),
                        }
                    } else {
                        buf.extend(self.varval("home"));
                    }
                    buf.extend_from_slice(&sc[e..]);
                    s_cname = Some(buf);
                }
            }
            if let Some(sc) = s_cname {
                let p = c2bytes(&sc);
                if crate::exp::stat_path(&p).map(|st| (st.st_mode & libc::S_IFMT) == libc::S_IFDIR).unwrap_or(false) {
                    let mut nv = vec![s2c("cd")];
                    nv.extend(t.dcom.drain(..));
                    t.dcom = nv;
                    if self.implicit_cd > 1 {
                        let d = t.dcom.clone();
                        self.blkpr(&d);
                        self.xputchar('\n' as i32);
                    }
                }
            }
        }

        if t.dflg & F_AMPERSAND != 0 {
            wanttty = 0;
        }
        let mut pv: [i32; 2] = [-1, -1];
        match t.dtyp {
            NODE_COMMAND | NODE_PAREN => {
                if t.dtyp == NODE_COMMAND {
                    if let Some(w) = t.dcom.first_mut() {
                        if !w.is_empty() && (w[0] & (QUOTE | TRIM)) == QUOTE {
                            w.remove(0);
                        }
                    }
                    if t.dflg & F_REPEAT == 0 {
                        self.dfix(t);
                    }
                    if t.dcom.is_empty() {
                        return;
                    }
                }
                if t.dflg & F_PIPEOUT != 0 {
                    if let Some(po) = pipeout.as_deref_mut() {
                        *po = self.mypipe();
                    }
                }
                if t.dflg & F_READ != 0 {
                    unsafe { libc::close(0) };
                    let l = t.dlef.clone().unwrap_or_default();
                    self.heredoc(&l);
                    if self.noexec {
                        unsafe { libc::close(0) };
                    }
                }
                self.setstatus(0);
                // prefix builtins: nice, nohup, hup, time
                while t.dtyp == NODE_COMMAND && !t.dcom.is_empty() {
                    let w0 = &t.dcom[0];
                    if eq(w0, "nice") {
                        if t.dcom.len() > 1 {
                            if any("+-", t.dcom[1].first().copied().unwrap_or(0)) {
                                if t.dcom.len() > 2 {
                                    self.setname("nice");
                                    let n = t.dcom[1].clone();
                                    t.nice = self.getn(&n) as i8 as i32;
                                    t.dcom.drain(0..2);
                                    t.dflg |= F_NICE;
                                } else {
                                    break;
                                }
                            } else {
                                t.nice = 4;
                                t.dcom.remove(0);
                                t.dflg |= F_NICE;
                            }
                        } else {
                            break;
                        }
                    } else if eq(w0, "nohup") {
                        if t.dcom.len() > 1 {
                            t.dflg |= F_NOHUP;
                            t.dcom.remove(0);
                        } else {
                            break;
                        }
                    } else if eq(w0, "hup") {
                        if t.dcom.len() > 1 {
                            t.dflg |= F_HUP;
                            t.dcom.remove(0);
                        } else {
                            break;
                        }
                    } else if eq(w0, "time") {
                        if t.dcom.len() > 1 {
                            t.dflg |= F_TIME;
                            t.dcom.remove(0);
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
                let bifunc: Option<Biltin>;
                if t.dtyp == NODE_COMMAND {
                    bifunc = self.isbfunc(t);
                    if self.noexec {
                        match &bifunc {
                            None => return self.execute_tail(t),
                            Some(b) => {
                                if !matches!(
                                    b.id,
                                    B::Break
                                        | B::Continue
                                        | B::Else
                                        | B::End
                                        | B::Foreach
                                        | B::Goto
                                        | B::If
                                        | B::Repeat
                                        | B::Breaksw
                                        | B::Switch
                                        | B::While
                                        | B::Zip
                                        | B::Case
                                        | B::Default
                                        | B::Endif
                                        | B::Endsw
                                        | B::Label
                                ) {
                                    return self.execute_tail(t);
                                }
                            }
                        }
                    }
                } else {
                    bifunc = None;
                    if self.noexec {
                        return self.execute_tail(t);
                    }
                }
                if t.dtyp == NODE_COMMAND && bifunc.is_none() && !self.noexec && self.intty && self.isoutatty {
                    let cmd = self.unparse(t);
                    self.job_cmd(&cmd);
                }
                if bifunc.is_some() && t.dflg & F_PIPEIN != 0 {
                    t.dflg &= !F_NOFORK;
                }
                if let Some(b) = &bifunc {
                    if matches!(b.id, B::Cd | B::Pushd | B::Popd) {
                        t.dflg &= !F_NICE;
                    }
                }
                let mut forked = false;
                let mut pid: libc::pid_t = 0;
                let need_fork = (t.dflg & (F_TIME | F_FORK)) != 0
                    || ((t.dflg & F_NOFORK) == 0
                        && (bifunc.is_none() || t.dflg & (F_PIPEOUT | F_AMPERSAND | F_NICE | F_NOHUP | F_HUP) != 0))
                    || (bifunc.as_ref().map(|b| b.id == B::Eval).unwrap_or(false) && t.dflg & F_PIPEIN != 0);
                if need_fork {
                    forked = true;
                    let mut csigset: libc::sigset_t = unsafe { std::mem::zeroed() };
                    let mut blocked = false;
                    if wanttty >= 0 && !self.nosigchld {
                        unsafe {
                            let mut set: libc::sigset_t = std::mem::zeroed();
                            libc::sigemptyset(&mut set);
                            libc::sigaddset(&mut set, libc::SIGCHLD);
                            libc::sigprocmask(libc::SIG_BLOCK, &set, &mut csigset);
                        }
                        self.csigset = csigset;
                        self.nosigchld = true;
                        blocked = true;
                    }
                    let _ = blocked;
                    pid = self.pfork(t, wanttty);
                    if pid == 0 && self.nosigchld {
                        unsafe { libc::sigprocmask(libc::SIG_SETMASK, &self.csigset, std::ptr::null_mut()) };
                        self.nosigchld = false;
                    } else if pid != 0 && t.dflg & F_AMPERSAND != 0 {
                        self.backpid = pid;
                    }
                }
                if pid != 0 {
                    if !self.didfds && t.dflg & F_PIPEIN != 0 {
                        if let Some(pi) = pipein {
                            unsafe {
                                libc::close(pi[0]);
                                libc::close(pi[1]);
                            }
                        }
                    }
                    if t.dflg & F_PIPEOUT != 0 {
                        return self.execute_tail(t);
                    }
                    if self.nosigchld {
                        unsafe { libc::sigprocmask(libc::SIG_SETMASK, &self.csigset, std::ptr::null_mut()) };
                        self.nosigchld = false;
                    }
                    if t.dflg & F_AMPERSAND == 0 {
                        self.pwait();
                    }
                    return self.execute_tail(t);
                }
                let po: Option<[i32; 2]> = pipeout.as_deref().copied();
                self.doio(t, pipein, po);
                if t.dflg & F_PIPEOUT != 0 {
                    if let Some(p) = po {
                        unsafe {
                            libc::close(p[0]);
                            libc::close(p[1]);
                        }
                    }
                }
                if let Some(b) = bifunc {
                    if forked {
                        let r = self.catch_reset(|s| s.func(t, &b));
                        if r.is_err() {
                            // error in a forked builtin: exit
                            self.xexit(1);
                        }
                        self.exitstat();
                    } else {
                        // C: getexit/setexit around func(); an error lands
                        // here, haderr is restored and execution continues;
                        // the process loop then notices the reset
                        // (cleanup_reset) and sets haderr.
                        let ohaderr = self.haderr;
                        let r = self.catch_reset(|s| s.func(t, &b));
                        self.haderr = ohaderr;
                        if let Err(e) = r {
                            if e.downcast_ref::<crate::shell::Reset>().is_none() {
                                std::panic::resume_unwind(e);
                            }
                            if self.doneinp {
                                std::panic::resume_unwind(e);
                            }
                            self.pending_reset = true;
                        }
                        if self.adrof("printexitvalue").is_some() {
                            let rv = self.getstatus();
                            if rv != 0 {
                                self.xprintf("Exit %d\n", &[Arg::I(rv as i64)]);
                            }
                        }
                    }
                    return self.execute_tail(t);
                }
                if t.dtyp != NODE_PAREN {
                    self.doexec(t, do_glob);
                }
                // For () commands must put new 0,1,2 in FSH* and recurse
                self.oldstd = self.dcopy(0, FOLDSTD);
                if self.oldstd >= 0 {
                    close_on_exec(self.oldstd, true);
                }
                self.shout = self.dcopy(1, FSHOUT);
                if self.shout >= 0 {
                    close_on_exec(self.shout, true);
                    self.isoutatty = unsafe { libc::isatty(self.shout) } == 1;
                }
                self.shdiag = self.dcopy(2, FSHDIAG);
                if self.shdiag >= 0 {
                    close_on_exec(self.shdiag, true);
                    self.isdiagatty = unsafe { libc::isatty(self.shdiag) } == 1;
                }
                unsafe { libc::close(self.shin) };
                self.shin = -1;
                close_on_exec(FSHOUT, true);
                close_on_exec(FSHDIAG, true);
                close_on_exec(FOLDSTD, true);
                self.didfds = false;
                let flags = t.dflg & (F_NOINTERRUPT | F_BACKQ);
                if let Some(sp) = t.dspr.as_deref_mut() {
                    sp.dflg |= flags;
                }
                self.execute(t.dspr.as_deref_mut(), -1, None, None, do_glob);
                self.exitstat();
            }
            NODE_PIPE => {
                let f = t.dflg;
                if let Some(car) = t.dcar.as_deref_mut() {
                    car.dflg |= F_PIPEOUT | (f & (F_PIPEIN | F_AMPERSAND | F_STDERR | F_NOINTERRUPT | F_BACKQ));
                }
                self.execute(t.dcar.as_deref_mut(), wanttty, pipein, Some(&mut pv), do_glob);
                if let Some(cdr) = t.dcdr.as_deref_mut() {
                    cdr.dflg |= F_PIPEIN | (f & (F_PIPEOUT | F_AMPERSAND | F_NOFORK | F_NOINTERRUPT | F_BACKQ));
                }
                self.execute(t.dcdr.as_deref_mut(), wanttty, Some(pv), pipeout, do_glob);
            }
            NODE_LIST => {
                let f = t.dflg;
                if t.dcar.is_some() {
                    t.dcar.as_deref_mut().unwrap().dflg |= f & (F_NOINTERRUPT | F_BACKQ);
                    self.execute(t.dcar.as_deref_mut(), wanttty, None, None, do_glob);
                    let car_amp = t.dcar.as_ref().unwrap().dflg & F_AMPERSAND != 0;
                    if car_amp && t.dcdr.is_some() && t.dcdr.as_ref().unwrap().dflg & F_AMPERSAND == 0 {
                        self.pendjob();
                    }
                }
                if t.dcdr.is_some() {
                    t.dcdr.as_deref_mut().unwrap().dflg |= f & (F_NOFORK | F_NOINTERRUPT | F_BACKQ);
                    self.execute(t.dcdr.as_deref_mut(), wanttty, None, None, do_glob);
                }
            }
            NODE_OR | NODE_AND => {
                let f = t.dflg;
                if t.dcar.is_some() {
                    t.dcar.as_deref_mut().unwrap().dflg |= f & (F_NOINTERRUPT | F_BACKQ);
                    self.execute(t.dcar.as_deref_mut(), wanttty, None, None, do_glob);
                    if (self.getstatus() == 0) != (t.dtyp == NODE_AND) {
                        return;
                    }
                }
                if t.dcdr.is_some() {
                    t.dcdr.as_deref_mut().unwrap().dflg |= f & (F_NOFORK | F_NOINTERRUPT | F_BACKQ);
                    self.execute(t.dcdr.as_deref_mut(), wanttty, None, None, do_glob);
                }
            }
            _ => {}
        }
        self.execute_tail(t);
    }

    fn execute_tail(&mut self, t: &Command) {
        if self.didfds && t.dflg & F_REPEAT == 0 {
            self.donefds();
        }
    }

    fn splicepipe(&mut self, t: &mut Command, cp: &[Char]) -> Str {
        if self.adrof("noambiguous").is_some() {
            let b0 = self.dfix1(cp);
            let blk = vec![b0.clone()];
            let gflag = self.tglob(&blk);
            if gflag != 0 {
                match self.globall(&blk, gflag) {
                    None => {
                        self.setname(&c2s(&b0));
                        self.stderror(ERR_NAME | ERR_NOMATCH, &[]);
                    }
                    Some(pv) => {
                        if pv.len() > 1 {
                            t.dcom.extend_from_slice(&pv[1..]);
                        }
                        return pv.into_iter().next().unwrap_or_default();
                    }
                }
            }
            b0
        } else {
            let buf = self.dfix1(cp);
            self.globone(&buf, G_ERROR)
        }
    }

    fn doio(&mut self, t: &mut Command, pipein: Option<[i32; 2]>, pipeout: Option<[i32; 2]>) {
        let flags = t.dflg;
        if flags & F_FORK == 0 && (self.didfds || flags & F_REPEAT != 0) {
            return;
        }
        if flags & F_READ == 0 {
            if let Some(l) = t.dlef.clone() {
                self.dcopy(self.shin, 0);
                self.dcopy(self.shout, 1);
                self.dcopy(self.shdiag, 2);
                let cp = self.splicepipe(t, &l);
                let tmp = c2bytes(&cp);
                let c = std::ffi::CString::new(tmp.clone()).unwrap_or_default();
                let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY) };
                if fd < 0 {
                    let e = strerror_last();
                    self.stderror(ERR_SYSTEM, &[Arg::S(&tmp), Arg::S(e.as_bytes())]);
                }
                self.dmove(fd, 0);
            } else if flags & F_PIPEIN != 0 {
                let pi = pipein.unwrap_or([-1, -1]);
                unsafe {
                    libc::close(0);
                    libc::dup(pi[0]);
                    libc::close(pi[0]);
                    libc::close(pi[1]);
                }
            } else if flags & F_NOINTERRUPT != 0 && self.tpgrp == -1 {
                unsafe {
                    libc::close(0);
                    libc::open(b"/dev/null\0".as_ptr() as *const libc::c_char, libc::O_RDONLY);
                }
            } else {
                unsafe {
                    libc::close(0);
                    libc::dup(self.oldstd);
                }
            }
        }
        if let Some(r) = t.drit.clone() {
            let cp = self.splicepipe(t, &r);
            let tmp = c2bytes(&cp);
            self.dcopy(self.shout, 1);
            self.dcopy(self.shdiag, 2);
            let c = std::ffi::CString::new(tmp.clone()).unwrap_or_default();
            let mut fd: i32 = 0;
            if flags & F_APPEND != 0 {
                fd = unsafe { libc::open(c.as_ptr(), libc::O_WRONLY | libc::O_APPEND) };
            }
            if flags & F_APPEND == 0 || fd == -1 {
                if flags & F_OVERWRITE == 0 && self.no_clobber != 0 {
                    if flags & F_APPEND != 0 {
                        let e = strerror_last();
                        self.stderror(ERR_SYSTEM, &[Arg::S(&tmp), Arg::S(e.as_bytes())]);
                    }
                    self.chkclob(&tmp);
                }
                fd = unsafe { libc::open(c.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC, 0o666 as libc::c_uint) };
                if fd < 0 {
                    let e = strerror_last();
                    self.stderror(ERR_SYSTEM, &[Arg::S(&tmp), Arg::S(e.as_bytes())]);
                }
            }
            self.dmove(fd, 1);
            self.is1atty = unsafe { libc::isatty(1) } == 1;
        } else if flags & F_PIPEOUT != 0 {
            let po = pipeout.unwrap_or([-1, -1]);
            unsafe {
                libc::close(1);
                libc::dup(po[1]);
            }
            self.is1atty = false;
        } else {
            unsafe {
                libc::close(1);
                libc::dup(self.shout);
            }
            self.is1atty = self.isoutatty;
        }
        unsafe { libc::close(2) };
        if flags & F_STDERR != 0 {
            unsafe { libc::dup(1) };
            self.is2atty = self.is1atty;
        } else {
            unsafe { libc::dup(self.shdiag) };
            self.is2atty = self.isdiagatty;
        }
        self.didfds = true;
    }

    pub fn mypipe(&mut self) -> [i32; 2] {
        let mut pv = [0i32; 2];
        if unsafe { libc::pipe(pv.as_mut_ptr()) } < 0 {
            self.stderror(ERR_PIPE, &[]);
        }
        pv[0] = self.dmove(pv[0], -1);
        close_on_exec(pv[0], true);
        pv[1] = self.dmove(pv[1], -1);
        close_on_exec(pv[1], true);
        if pv[0] >= 0 && pv[1] >= 0 {
            return pv;
        }
        unsafe {
            if pv[0] >= 0 {
                libc::close(pv[0]);
            }
            if pv[1] >= 0 {
                libc::close(pv[1]);
            }
        }
        self.stderror(ERR_PIPE, &[]);
    }

    fn chkclob(&mut self, cp: &[u8]) {
        let st = match crate::exp::stat_path(cp) {
            None => return,
            Some(s) => s,
        };
        if (st.st_mode & libc::S_IFMT) == libc::S_IFCHR {
            return;
        }
        if self.no_clobber & NOCLOBBER_NOTEMPTY != 0 && st.st_size == 0 {
            return;
        }
        if self.no_clobber & NOCLOBBER_ASK != 0 {
            if self.get_yn("Do you really want to overwrite an existing file? [N/y] ") {
                return;
            }
        }
        self.stderror(ERR_EXISTS, &[Arg::S(cp)]);
    }
}
