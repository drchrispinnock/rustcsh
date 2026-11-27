//! sh.exec.c: command search and execution, hashing, which/where.
use crate::chars::*;
use crate::errors::*;
use crate::func::BFUNC;
use crate::glob::*;
use crate::parse::*;
use crate::printf::Arg;
use crate::shell::*;
use std::ffi::CString;

const HSHMUL: u64 = 241;

#[derive(Default)]
pub struct HashState {
    pub xhash: Vec<u8>,
    pub hashlength: u32,
    pub uhashlength: u32,
    pub hashwidth: u32,
    pub uhashwidth: u32,
    pub hashdebug: i32,
}

impl HashState {
    fn hash(&self, a: u64, b: u64) -> u64 {
        (a.wrapping_mul(HSHMUL).wrapping_add(b)) % (self.hashlength as u64)
    }
    pub fn hashname(&self, cp: &[Char]) -> u64 {
        let mut h: u64 = 0;
        for &c in cp {
            h = self.hash(h, c as u64);
        }
        h
    }
    fn bit(&self, f: u64, i: usize) -> bool {
        let w = self.hashwidth as usize;
        let bits = w * 8;
        let bitn = i & (bits - 1);
        let byte = f as usize * w + bitn / 8;
        self.xhash.get(byte).map(|b| b & (1 << (bitn % 8)) != 0).unwrap_or(false)
    }
    fn bis(&mut self, f: u64, i: usize) {
        let w = self.hashwidth as usize;
        let bits = w * 8;
        let bitn = i & (bits - 1);
        let byte = f as usize * w + bitn / 8;
        if let Some(b) = self.xhash.get_mut(byte) {
            *b |= 1 << (bitn % 8);
        }
    }
}

fn absolutep(p: &[Char]) -> bool {
    p.first() == Some(&('/' as Char))
}

impl Shell {
    pub fn doexec(&mut self, t: &mut Command, do_glob: bool) -> ! {
        let blk = vec![t.dcom[0].clone()];
        let mut gflag = 0;
        if do_glob {
            gflag = self.tglob(&blk);
        }
        let mut pv = if gflag != 0 {
            match self.globall(&blk, gflag) {
                None => {
                    self.setname(&c2s(&blk[0]));
                    self.stderror(ERR_NAME | ERR_NOMATCH, &[]);
                }
                Some(v) => v,
            }
        } else {
            blk
        };
        trim(&mut pv);
        self.exerr = None;
        self.expath = pv.first().cloned();
        let v = self.adrof("path");
        let ep0 = self.expath.clone().unwrap_or_default();
        if v.is_none() && ep0.first() != Some(&('/' as Char)) && ep0.first() != Some(&('.' as Char)) {
            self.pexerr();
        }
        let slash = ep0.contains(&('/' as Char));
        let mut gflag = 0;
        let args: Vec<Str> = t.dcom[1..].to_vec();
        if do_glob {
            gflag = self.tglob(&args);
        }
        let av = if gflag != 0 {
            match self.globall(&args, gflag) {
                None => {
                    self.setname(&c2s(&ep0));
                    self.stderror(ERR_NAME | ERR_NOMATCH, &[]);
                }
                Some(v) => v,
            }
        } else {
            args
        };
        let mut nd = pv;
        nd.extend(av);
        trim(&mut nd);
        t.dcom = nd;
        let av = t.dcom.clone();
        if av.is_empty() || av[0].is_empty() {
            self.pexerr();
        }
        self.xechoit(&av);
        self.flush();
        self.shin = 0;
        self.shout = 1;
        self.shdiag = 2;
        self.oldstd = 0;
        self.isoutatty = unsafe { libc::isatty(1) } == 1;
        self.isdiagatty = unsafe { libc::isatty(2) } == 1;
        unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGINT);
            libc::sigaddset(&mut set, libc::SIGCHLD);
            libc::sigprocmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
        }
        self.pintr_disabled = 0;
        self.pchild_disabled = 0;
        let justabs = vec![Vec::new()];
        let opv: Vec<Str> = match &v {
            Some(p) if !p.is_empty() && !slash => p.clone(),
            _ => justabs.clone(),
        };
        let is_justabs = !matches!(&v, Some(p) if !p.is_empty() && !slash);
        let sav = spl(&s2c("/"), &av[0]);
        let mut hashval = if self.havhash { self.hs.hashname(&av[0]) } else { 0 };
        let mut rehashed = false;
        loop {
            for (i, dir) in opv.iter().enumerate() {
                if !slash && absolutep(dir) && self.havhash && !self.hs.bit(hashval, i) {
                    continue;
                }
                if dir.is_empty() || eq(dir, ".") {
                    self.texec(&av[0].clone(), &av);
                } else {
                    let dp = spl(dir, &sav);
                    self.texec(&dp, &av);
                }
            }
            if self.adrof("autorehash").is_some() && !rehashed && self.havhash && !is_justabs {
                self.dohash(None);
                hashval = self.hs.hashname(&av[0]);
                rehashed = true;
                continue;
            }
            break;
        }
        self.pexerr();
    }

    fn pexerr(&mut self) -> ! {
        match self.expath.take() {
            Some(e) => self.setname(&c2s(&e)),
            None => self.setname(""),
        }
        if let Some(e) = self.exerr.clone() {
            self.stderror(ERR_NAME | ERR_STRING, &[Arg::S(e.as_bytes())]);
        }
        self.stderror(ERR_NAME | ERR_COMMAND, &[]);
    }

    fn texec(&mut self, sf: &[Char], st: &[Str]) {
        let f = c2bytes(sf);
        let cf = CString::new(f.clone()).unwrap_or_default();
        let args: Vec<CString> = st.iter().map(|w| c2cstring(w)).collect();
        let envp = self.build_envp();
        unsafe { *libc::__error() = 0 };
        exec_with(&cf, &args, &envp);
        let errno = unsafe { *libc::__error() };
        match errno {
            libc::ENOEXEC => {
                let fd = unsafe { libc::open(cf.as_ptr(), libc::O_RDONLY) };
                let mut pref = [0u8; 2];
                if fd != -1 {
                    let n = unsafe { libc::read(fd, pref.as_mut_ptr() as *mut libc::c_void, 2) };
                    if n == 2 {
                        let p0 = pref[0];
                        let isprint = (0x20..0x7f).contains(&p0);
                        if !isprint && p0 != b'\n' && p0 != b'\t' {
                            unsafe { libc::close(fd) };
                            let e = strerror_of_errno(libc::ENOEXEC);
                            self.stderror(ERR_ARCH, &[Arg::S(&f), Arg::S(e.as_bytes())]);
                        }
                    } else if n >= 0 {
                        pref[0] = b'#';
                        pref[1] = 0;
                    }
                }
                let vp: Vec<Str> = match self.aliases.get(&s2c("shell")) {
                    Some(a) if !a.vec.is_empty() => a.vec.clone(),
                    _ => {
                        let mut sh = if self.is_set("shell") { self.varval("shell") } else { s2c(PATH_TCSHELL) };
                        if fd != -1 && pref[0] != b'#' {
                            sh = s2c(PATH_BSHELL);
                        }
                        vec![sh]
                    }
                };
                if fd != -1 {
                    unsafe { libc::close(fd) };
                }
                let mut nst: Vec<Str> = vp;
                let mut rest = st.to_vec();
                rest[0] = sf.to_vec();
                nst.extend(rest);
                let f2 = c2bytes(&nst[0]);
                let cf2 = CString::new(f2.clone()).unwrap_or_default();
                let args2: Vec<CString> = nst.iter().map(|w| c2cstring(w)).collect();
                exec_with(&cf2, &args2, &envp);
                let e = strerror_last();
                self.stderror(ERR_SYSTEM, &[Arg::S(&f2), Arg::S(e.as_bytes())]);
            }
            libc::ENOMEM => {
                let e = strerror_last();
                self.stderror(ERR_SYSTEM, &[Arg::S(&f), Arg::S(e.as_bytes())]);
            }
            libc::ENOENT => {}
            _ => {
                if self.exerr.is_none() {
                    self.exerr = Some(strerror_of_errno(errno));
                    self.expath = Some(sf.to_vec());
                }
            }
        }
    }

    pub fn build_envp(&self) -> Vec<CString> {
        self.str_environ.iter().map(|e| c2cstring(e)).collect()
    }

    pub fn execash(&mut self, kp: &mut Command) {
        if self.chkstop == 0 && self.setintr {
            self.panystop(false);
        }
        let sh = self.adrof("savehist").is_some();
        self.rechist(None, sh);
        unsafe {
            libc::sigaction(libc::SIGINT, &self.parintr, std::ptr::null_mut());
            libc::sigaction(libc::SIGQUIT, &self.parintr, std::ptr::null_mut());
            libc::sigaction(libc::SIGTERM, &self.parterm, std::ptr::null_mut());
        }
        let s_didfds = self.didfds;
        let (s_in, s_out, s_diag, s_std) = (self.shin, self.shout, self.shdiag, self.oldstd);
        let save_in = self.dcopy_cloexec(self.shin);
        let save_out = self.dcopy_cloexec(self.shout);
        let save_diag = self.dcopy_cloexec(self.shdiag);
        let save_std = self.dcopy_cloexec(self.oldstd);
        kp.dcom.remove(0);
        self.shin = self.dcopy_cloexec(0);
        self.shout = self.dcopy_cloexec(1);
        self.shdiag = self.dcopy_cloexec(2);
        self.didfds = false;
        if self.mainpid == unsafe { libc::getpid() } {
            self.shlvl(-1);
        }
        let r = self.catch_reset(|s| s.doexec(kp, true));
        // execash_cleanup
        crate::sig::restore_after_execash(self);
        self.doneinp = false;
        self.didfds = s_didfds;
        unsafe {
            libc::close(self.shin);
            libc::close(self.shout);
            libc::close(self.shdiag);
            libc::close(self.oldstd);
        }
        self.shin = self.dmove(save_in, s_in);
        close_on_exec(self.shin, true);
        self.shout = self.dmove(save_out, s_out);
        close_on_exec(self.shout, true);
        self.shdiag = self.dmove(save_diag, s_diag);
        close_on_exec(self.shdiag, true);
        self.oldstd = self.dmove(save_std, s_std);
        close_on_exec(self.oldstd, true);
        if let Err(e) = r {
            std::panic::resume_unwind(e);
        }
    }

    pub fn xechoit(&mut self, t: &[Str]) {
        if self.adrof("echo").is_some() {
            let odidfds = self.didfds;
            self.flush();
            self.set_haderr(true);
            self.didfds = false;
            self.blkpr(t);
            self.xputchar('\n' as i32);
            self.flush();
            self.didfds = odidfds;
            self.set_haderr(false);
        }
    }

    pub fn dohash(&mut self, vv: Option<&[Str]>) {
        if let Some(vv) = vv {
            if vv.len() > 1 {
                self.hs.uhashlength = atoi_u(&vv[1]);
                if vv.len() > 2 {
                    self.hs.uhashwidth = atoi_u(&vv[2]);
                    if ![1, 2, 8].contains(&self.hs.uhashwidth) {
                        self.hs.uhashwidth = 0;
                    }
                    if vv.len() > 3 {
                        self.hs.hashdebug = atoi_u(&vv[3]) as i32;
                    }
                }
            }
        }
        let v = self.adrof("path");
        if self.hs.uhashwidth != 0 {
            self.hs.hashwidth = self.hs.uhashwidth;
        } else {
            let v = match &v {
                None => return,
                Some(v) => v,
            };
            let n = v.len() as u32;
            self.hs.hashwidth = if n <= 8 {
                1
            } else if n <= 16 {
                2
            } else if n <= 32 {
                4
            } else {
                8
            };
        }
        self.hs.hashlength = if self.hs.uhashlength != 0 { self.hs.uhashlength } else { self.hs.hashwidth * (8 * 64) };
        self.hs.xhash = vec![0u8; (self.hs.hashlength * self.hs.hashwidth) as usize];
        self.tilde_cache.clear();
        self.havhash = true;
        let v = match v {
            None => return,
            Some(v) => v,
        };
        for (i, dir) in v.iter().enumerate() {
            if !absolutep(dir) {
                continue;
            }
            let names = match read_dir_names(&c2bytes(dir)) {
                None => continue,
                Some(n) => n,
            };
            for name in names {
                if name == b"." || name == b".." {
                    continue;
                }
                let wn = bytes2c(&name);
                let hv = self.hs.hashname(&wn);
                self.hs.bis(hv, i);
                if self.hs.hashdebug & 1 != 0 {
                    self.xprintf(
                        "hash=%-4d dir=%-2d prog=%s\n",
                        &[Arg::I(hv as i64), Arg::I(i as i64), Arg::S(&name)],
                    );
                }
            }
        }
    }

    pub fn dounhash(&mut self) {
        self.havhash = false;
        self.hs.xhash.clear();
    }

    pub fn hashstat(&mut self) {
        if self.havhash && self.hs.hashlength != 0 && self.hs.hashwidth != 0 {
            self.xprintf(
                "%d hash buckets of %d bits each\n",
                &[Arg::I(self.hs.hashlength as i64), Arg::I((self.hs.hashwidth * 8) as i64)],
            );
        }
        if self.hs.hashdebug != 0 {
            self.xprintf("debug mask = 0x%08x\n", &[Arg::U(self.hs.hashdebug as u64)]);
        }
    }

    fn iscommand(&mut self, name: &[Char]) -> usize {
        let slash = name.contains(&('/' as Char));
        let v = self.adrof("path");
        let (opv, justabs) = match &v {
            Some(p) if !p.is_empty() && !slash => (p.clone(), false),
            _ => (vec![Vec::new()], true),
        };
        let sav = spl(&s2c("/"), name);
        let mut rehashed = false;
        loop {
            let hashval = if self.havhash { self.hs.hashname(name) } else { 0 };
            for (i, dir) in opv.iter().enumerate() {
                if !slash && absolutep(dir) && self.havhash && !self.hs.bit(hashval, i) {
                    continue;
                }
                if dir.is_empty() || eq(dir, ".") {
                    if executable(None, name, false) {
                        return i + 1;
                    }
                } else if executable(Some(dir), &sav, false) {
                    return i + 1;
                }
            }
            if self.adrof("autorehash").is_some() && !rehashed && self.havhash && !justabs {
                self.dohash(None);
                rehashed = true;
                continue;
            }
            return 0;
        }
    }

    /// tellmewhat: used by which.
    pub fn tellmewhat(&mut self, lex: &mut Vec<Str>, want_str: bool) -> (bool, Option<Str>) {
        let mut aliased = false;
        if !lex.is_empty() && self.aliases.contains_key(&lex[0]) {
            self.alias(lex);
            aliased = true;
        }
        let mut w = lex[0].clone();
        if !w.is_empty() && (w[0] & (QUOTE | TRIM)) == QUOTE {
            w.remove(0);
        }
        // do quoting if it hasn't been done
        let mut out: Str = Vec::new();
        let mut i = 0;
        while i < w.len() {
            let c = w[i];
            if c == '\'' as Char || c == '"' as Char {
                let qc = c;
                i += 1;
                while i < w.len() && w[i] != qc {
                    out.push(w[i] | QUOTE);
                    i += 1;
                }
                if i < w.len() {
                    i += 1;
                }
            } else if c == '\\' as Char {
                i += 1;
                if i < w.len() {
                    out.push(w[i] | QUOTE);
                    i += 1;
                }
            } else {
                out.push(c);
                i += 1;
            }
        }
        let word = out;
        let plain = stripped(&word);
        for b in BFUNC {
            if eq(&plain, b.0) {
                if !want_str {
                    if aliased {
                        let l = lex.clone();
                        self.prlex(&l);
                    }
                    self.xprintf("%S: shell built-in command.\n", &[Arg::W(&word)]);
                    self.flush();
                    return (true, None);
                }
                return (true, Some(word));
            }
        }
        let cmd = self.globone(&word, G_IGNORE);
        lex[0] = cmd.clone();
        let i = self.iscommand(&cmd);
        if i != 0 {
            let slash = cmd.contains(&('/' as Char));
            let v = self.adrof("path");
            let pv: Vec<Str> = match &v {
                Some(p) if !p.is_empty() && !slash => p.clone(),
                _ => vec![Vec::new()],
            };
            let dir = &pv[i - 1];
            if dir.is_empty() || eq(dir, ".") {
                if !slash {
                    lex[0] = spl(&s2c("./"), &cmd);
                }
                let l = lex.clone();
                self.prlex(&l);
                (true, None)
            } else {
                let full = spl(&spl(dir, &s2c("/")), &cmd);
                lex[0] = full.clone();
                if !want_str {
                    let l = lex.clone();
                    self.prlex(&l);
                    (true, None)
                } else {
                    (true, Some(full))
                }
            }
        } else {
            if !want_str {
                if aliased {
                    let l = lex.clone();
                    self.prlex(&l);
                }
                self.xprintf("%S: Command not found.\n", &[Arg::W(&cmd)]);
                self.flush();
                (false, None)
            } else {
                (false, Some(cmd))
            }
        }
    }

    pub fn dowhere(&mut self, v: &[Str]) {
        let mut found = true;
        if self.adrof("autorehash").is_some() {
            self.dohash(None);
        }
        for w in &v[1..] {
            found &= self.find_cmd(w, true);
        }
        if !found {
            self.setstatus(1);
        }
    }

    pub fn find_cmd(&mut self, cmd: &[Char], prt: bool) -> bool {
        let mut rval = false;
        if prt && cmd.contains(&('/' as Char)) {
            self.xprintf("%s", &[Arg::S(b"where: / in command makes no sense\n")]);
            return rval;
        }
        if prt {
            if let Some(a) = self.aliases.get(cmd).map(|x| x.vec.clone()) {
                self.xprintf("%S is aliased to ", &[Arg::W(cmd)]);
                self.blkpr(&a);
                self.xputchar('\n' as i32);
                rval = true;
            }
        }
        for b in BFUNC {
            if eq(cmd, b.0) {
                rval = true;
                if prt {
                    self.xprintf("%S is a shell built-in\n", &[Arg::W(cmd)]);
                } else {
                    return rval;
                }
            }
        }
        let var = match self.adrof("path") {
            None => return rval,
            Some(v) => v,
        };
        let sv = spl(&s2c("/"), cmd);
        let mut rehashed = false;
        loop {
            let hashval = if self.havhash { self.hs.hashname(cmd) } else { 0 };
            for (i, dir) in var.iter().enumerate() {
                if self.havhash && !eq(dir, ".") && !self.hs.bit(hashval, i) {
                    continue;
                }
                let mut ex = executable(Some(dir), &sv, false);
                if !ex && self.hs.hashdebug & 2 != 0 {
                    self.xprintf("%s", &[Arg::S(b"hash miss: ")]);
                    ex = true;
                }
                if ex {
                    rval = true;
                    if prt {
                        self.xprintf("%S/", &[Arg::W(dir)]);
                        self.xprintf("%S\n", &[Arg::W(cmd)]);
                    } else {
                        return rval;
                    }
                }
            }
            if !prt && self.adrof("autorehash").is_some() && !rehashed && self.havhash {
                self.dohash(None);
                rehashed = true;
                continue;
            }
            break;
        }
        rval
    }
}

pub fn executable(dir: Option<&[Char]>, name: &[Char], dir_ok: bool) -> bool {
    let path = match dir {
        Some(d) if !d.is_empty() => spl(d, name),
        _ => name.to_vec(),
    };
    let p = c2bytes(&path);
    let c = match CString::new(p) {
        Ok(c) => c,
        Err(_) => return false,
    };
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        if libc::stat(c.as_ptr(), &mut st) == -1 {
            return false;
        }
        let fmt = st.st_mode & libc::S_IFMT;
        (dir_ok && fmt == libc::S_IFDIR)
            || (fmt == libc::S_IFREG
                && (st.st_mode & (libc::S_IXOTH | libc::S_IXGRP | libc::S_IXUSR)) != 0
                && libc::access(c.as_ptr(), libc::X_OK) == 0)
    }
}

fn exec_with(f: &CString, args: &[CString], envp: &[CString]) {
    let mut a: Vec<*const libc::c_char> = args.iter().map(|c| c.as_ptr()).collect();
    a.push(std::ptr::null());
    let mut e: Vec<*const libc::c_char> = envp.iter().map(|c| c.as_ptr()).collect();
    e.push(std::ptr::null());
    unsafe {
        libc::execve(f.as_ptr(), a.as_ptr(), e.as_ptr());
    }
}

fn atoi_u(w: &[Char]) -> u32 {
    crate::proc::atoi(&c2s(w)).max(0) as u32
}
