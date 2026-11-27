//! sh.dir.c: directory stack, cd/pushd/popd/dirs and path canonicalization.
//!
//! The C code keeps a circular doubly-linked list with a sentinel "dhead".
//! We store the ring as `dring`, ordered by following `di_prev` links from
//! `dhead.di_prev`, and `dcwd` as an index into it.
use crate::chars::*;
use crate::errors::*;
use crate::glob::*;
use crate::printf::Arg;
use crate::set::*;
use crate::shell::*;

const DIR_PRINT: i32 = 0x01;
const DIR_LONG: i32 = 0x02;
const DIR_VERT: i32 = 0x04;
const DIR_LINE: i32 = 0x08;
const DIR_SAVE: i32 = 0x10;
const DIR_LOAD: i32 = 0x20;
const DIR_CLEAR: i32 = 0x40;
const DIR_OLD: i32 = 0x80;

fn agetcwd() -> Option<Str> {
    match std::env::current_dir() {
        Ok(p) => {
            use std::os::unix::ffi::OsStrExt;
            let b = p.as_os_str().as_bytes();
            if b.is_empty() {
                None
            } else {
                Some(bytes2c(b))
            }
        }
        Err(_) => None,
    }
}

fn chdir(p: &[Char]) -> bool {
    let c = c2cstring(p);
    unsafe { libc::chdir(c.as_ptr()) >= 0 }
}

fn stat_dev_ino(p: &[u8]) -> Option<(u64, u64)> {
    crate::exp::stat_path(p).map(|s| (s.st_dev as u64, s.st_ino as u64))
}

pub fn readlink_c(p: &[Char]) -> Option<Str> {
    use std::os::unix::ffi::OsStrExt;
    let s = c2bytes(p);
    let os = std::ffi::OsStr::from_bytes(&s);
    std::fs::read_link(os).ok().map(|l| bytes2c(l.as_os_str().as_bytes()))
}

impl Shell {
    pub fn dcwd_name(&self) -> Str {
        self.dring.get(self.dcwd).cloned().unwrap_or_default()
    }
    pub fn dirstack_len(&self) -> usize {
        self.dring.len()
    }

    pub fn dinit(&mut self, hp: Option<&Str>) {
        let tcp = agetcwd();
        let cp: Str = match tcp {
            None => {
                let e = strerror_last();
                let pn = self.progname.clone();
                self.xprintf("%s: %s\n", &[Arg::S(pn.as_bytes()), Arg::S(e.as_bytes())]);
                let mut cp = None;
                if let Some(h) = hp {
                    if !h.is_empty() {
                        let hb = c2s(h);
                        self.dstart(&hb);
                        if chdir(h) {
                            cp = Some(h.clone());
                        }
                    }
                }
                match cp {
                    Some(c) => c,
                    None => {
                        self.dstart("/");
                        if !chdir(&s2c("/")) {
                            self.xexit(1);
                        }
                        s2c("/")
                    }
                }
            }
            Some(tcp) => {
                let swd = stat_dev_ino(&c2bytes(&tcp));
                let hp_match = match (swd, hp) {
                    (Some(s), Some(h)) if !h.is_empty() => stat_dev_ino(&c2bytes(h)) == Some(s),
                    _ => false,
                };
                if hp_match {
                    hp.unwrap().clone()
                } else {
                    let mut t = tcp;
                    if swd.is_some() {
                        if let Ok(pwd) = std::env::var("PWD") {
                            if stat_dev_ino(pwd.as_bytes()) == swd {
                                t = s2c(&pwd);
                            }
                        }
                    }
                    self.dcanon(&t)
                }
            }
        };
        self.dring = vec![cp.clone()];
        self.dcwd = 0;
        self.printd = false;
        self.dnewcwd(0, 0);
        self.setcopy("dirstack", &cp, VAR_READWRITE | VAR_NOGLOB);
    }

    fn dstart(&mut self, from: &str) {
        let pn = self.progname.clone();
        self.xprintf("%s: Trying to start from \"%s\"\n", &[Arg::S(pn.as_bytes()), Arg::S(from.as_bytes())]);
    }

    fn dset(&mut self, dp: &[Char]) {
        let c = self.varval("cwd");
        self.setcopy("owd", &c, VAR_READWRITE | VAR_NOGLOB);
        self.setcopy("cwd", dp, VAR_READWRITE | VAR_NOGLOB);
        self.tsetenv("PWD", dp);
    }

    fn skipargs(&mut self, v: &[Str], dstr: &str, s: &str) -> (i32, usize) {
        let mut dflag = 0;
        let mut n = 1;
        while n < v.len() && v[n].first() == Some(&('-' as Char)) {
            let w = &v[n];
            if w.len() == 1 {
                dflag |= DIR_OLD;
            } else if w.len() == 2 && w[1] == '-' as Char {
                n += 1;
                break;
            } else {
                for &c in &w[1..] {
                    match dstr.bytes().position(|b| b as Char == c) {
                        Some(p) => dflag |= 1 << p,
                        None => {
                            let a0 = c2bytes(&v[0]);
                            self.stderror(ERR_DIRUS, &[Arg::S(&a0), Arg::S(dstr.as_bytes()), Arg::S(s.as_bytes())]);
                        }
                    }
                }
            }
            n += 1;
        }
        if n < v.len() && dflag & DIR_OLD != 0 {
            let a0 = c2bytes(&v[0]);
            self.stderror(ERR_DIRUS, &[Arg::S(&a0), Arg::S(dstr.as_bytes()), Arg::S(s.as_bytes())]);
        }
        if dflag & (DIR_LONG | DIR_VERT | DIR_LINE) != 0 {
            dflag |= DIR_PRINT;
        }
        (dflag, n)
    }

    pub fn dodirs(&mut self, v: &[Str]) {
        let flags = "plvnSLc";
        let (dflag, mut n) = self.skipargs(v, flags, "");
        if dflag & DIR_CLEAR != 0 {
            let cur = self.dcwd_name();
            self.dring = vec![cur];
            self.dcwd = 0;
        }
        if dflag & DIR_LOAD != 0 {
            self.loaddirs(v.get(n).cloned());
        } else if dflag & DIR_SAVE != 0 {
            self.recdirs(v.get(n).cloned(), true);
        }
        if n < v.len() && dflag & (DIR_SAVE | DIR_LOAD) != 0 {
            n += 1;
        }
        if n < v.len() || dflag & DIR_OLD != 0 {
            self.stderror(ERR_DIRUS, &[Arg::S(b"dirs"), Arg::S(flags.as_bytes()), Arg::S(b"")]);
        }
        if dflag & (DIR_CLEAR | DIR_LOAD | DIR_SAVE) == 0 || dflag & DIR_PRINT != 0 {
            self.printdirs(dflag);
        }
    }

    fn printdirs(&mut self, dflag: i32) {
        let n = self.dring.len();
        let th = self.term_h();
        let mut idx = 0;
        let mut cur = 0i32;
        for k in 0..n {
            let s0 = self.dring[(self.dcwd + k) % n].clone();
            if dflag & DIR_VERT != 0 {
                self.xprintf("%d\t", &[Arg::I(idx)]);
                idx += 1;
                cur = 0;
            }
            let mut s = s0.clone();
            let mut user = None;
            if dflag & DIR_LONG == 0 {
                if let Some((u, rest)) = self.getusername(&s0) {
                    user = Some(u);
                    s = rest;
                }
            }
            let len = match &user {
                Some(u) => (u.len() + s.len() + 2) as i32,
                None => (s.len() + 1) as i32,
            };
            cur += len;
            if dflag & DIR_LINE != 0 && cur >= th - 1 && len < th {
                self.xputchar('\n' as i32);
                cur = len;
            }
            if let Some(u) = &user {
                self.xprintf("~%S", &[Arg::W(u)]);
            }
            let sep = if dflag & DIR_VERT != 0 { '\n' } else { ' ' };
            self.xprintf("%-S%c", &[Arg::W(&s), Arg::C(sep as i64)]);
        }
        if dflag & DIR_VERT == 0 {
            self.xputchar('\n' as i32);
        }
    }

    pub fn dtildepr(&mut self, dir: &[Char]) {
        match self.getusername(dir) {
            Some((u, rest)) => self.xprintf("~%-S%S", &[Arg::W(&u), Arg::W(&rest)]),
            None => self.xprintf("%S", &[Arg::W(dir)]),
        }
    }

    pub fn dtilde(&mut self) {
        let n = self.dring.len();
        for k in 0..n {
            let i = (self.dcwd + k) % n;
            let d = self.dring[i].clone();
            self.dring[i] = self.dcanon(&d);
        }
        let c = self.dcwd_name();
        self.dset(&c);
    }

    pub fn dnormalize(&mut self, cp: &[Char], expnd: bool) -> Str {
        if !expnd {
            return cp.to_vec();
        }
        let start = cp;
        let is_dotdot = |p: usize| -> bool {
            p + 1 < start.len()
                && start[p] == '.' as Char
                && start[p + 1] == '.' as Char
                && (p + 2 >= start.len() || start[p + 2] == '/' as Char)
                && (p == 0 || start[p - 1] == '/' as Char)
        };
        let is_dot = |p: usize| -> bool {
            p < start.len()
                && start[p] == '.' as Char
                && (p + 1 >= start.len() || start[p + 1] == '/' as Char)
                && (p == 0 || start[p - 1] == '/' as Char)
        };
        let mut dotdot = 0;
        let mut k = 0;
        while k + 1 < start.len() {
            if is_dotdot(k) {
                dotdot += 1;
            }
            k += 1;
        }
        if dotdot == 0 {
            return start.to_vec();
        }
        let mut cwd: Str = self.dcwd_name();
        if start.first() == Some(&('/' as Char)) {
            cwd.clear();
        }
        let mut p = 0usize;
        loop {
            let mut dd = 0;
            let mut buf: Str = Vec::new();
            while p < start.len() {
                if is_dot(p) {
                    p += 1;
                    if p < start.len() {
                        p += 1;
                    }
                } else if is_dotdot(p) {
                    if !buf.is_empty() {
                        break;
                    }
                    dd += 1;
                    p += 2;
                    if p < start.len() {
                        p += 1;
                    }
                } else {
                    buf.push(start[p]);
                    p += 1;
                }
            }
            while dd > 0 {
                match strrchr(&cwd, '/') {
                    Some(i) => {
                        cwd.truncate(i);
                        dd -= 1;
                    }
                    None => break,
                }
            }
            if cwd.is_empty() {
                cwd = s2c("/");
            }
            if !buf.is_empty() {
                if cwd.last().map(|&c| c & TRIM) != Some('/' as Char) {
                    cwd.push('/' as Char);
                }
                let b: &[Char] = if buf[0] & TRIM == '/' as Char { &buf[1..] } else { &buf };
                cwd.extend_from_slice(b);
                if cwd.last().map(|&c| c & TRIM) == Some('/' as Char) {
                    cwd.pop();
                }
            }
            if !cwd.is_empty() && crate::exp::stat_path(&c2bytes(&cwd)).is_none() {
                return start.to_vec();
            }
            if p >= start.len() {
                break;
            }
        }
        cwd
    }

    pub fn dochngd(&mut self, v: &[Str]) {
        let (dflag, n) = self.skipargs(v, "plvn", "[-|<dir>]");
        self.printd = false;
        let cp: Option<Str> = if dflag & DIR_OLD != 0 { Some(self.varval("owd")) } else { v.get(n).cloned() };
        let newdir: Str;
        match cp {
            None => {
                if !self.cdtohome {
                    self.stderror(ERR_NAME | ERR_TOOFEW, &[]);
                }
                let h = self.varval("home");
                if h.is_empty() {
                    self.stderror(ERR_NAME | ERR_NOHOMEDIR, &[]);
                }
                if !chdir(&h) {
                    self.stderror(ERR_NAME | ERR_CANTCHANGE, &[]);
                }
                newdir = h;
            }
            Some(cp) => {
                if dflag & DIR_OLD == 0 && n + 1 < v.len() {
                    self.stderror(ERR_NAME | ERR_TOOMANY, &[]);
                }
                if let Some(dp) = self.dfind(&cp) {
                    self.printd = true;
                    let name = self.dring[dp].clone();
                    if !chdir(&name) {
                        let e = strerror_last();
                        let nb = c2bytes(&name);
                        self.stderror(ERR_SYSTEM, &[Arg::S(&nb), Arg::S(e.as_bytes())]);
                    }
                    // remove dcwd, then dp index may shift
                    let old = self.dcwd;
                    self.dring.remove(old);
                    let ndp = if dp > old { dp - 1 } else { dp };
                    self.dnewcwd(ndp, dflag);
                    return;
                }
                match self.dfollow(&cp, dflag & DIR_OLD != 0) {
                    None => return,
                    Some(c) => newdir = c,
                }
            }
        }
        let i = self.dcwd;
        self.dring[i] = newdir;
        self.dnewcwd(i, dflag);
    }

    fn dgoto(&mut self, cp: Str) -> Str {
        let (full, start) = if cp.first() != Some(&('/' as Char)) {
            let mut cwdlen = self.dcwd_name().len();
            if cwdlen == 1 {
                cwdlen = 0;
            }
            let mut dp: Str = if cwdlen > 0 { self.dcwd_name() } else { Vec::new() };
            if cwdlen > 0 {
                dp.push('/' as Char);
            }
            dp.extend_from_slice(&cp);
            (dp, cwdlen)
        } else {
            (cp, 0)
        };
        let _ = start;
        self.dcanon(&full)
    }

    fn dfollow(&mut self, cp0: &[Char], old: bool) -> Option<Str> {
        let cp = if old { cp0.to_vec() } else { self.globone(cp0, G_ERROR) };
        let dp = self.dnormalize(&cp, self.symlinks == SYM_IGNORE);
        if chdir(&dp) {
            return Some(self.dgoto(dp));
        }
        if chdir(&cp) {
            return Some(self.dgoto(cp));
        }
        let errno = unsafe { *libc::__error() };
        if errno != libc::ENOENT && errno != libc::ENOTDIR {
            let e = strerror_of_errno(errno);
            let cb = c2bytes(&cp);
            self.stderror(ERR_SYSTEM, &[Arg::S(&cb), Arg::S(e.as_bytes())]);
        }
        let serrno = errno;
        if cp.first() != Some(&('/' as Char)) && !starts_with(&cp, "./") && !starts_with(&cp, "../") {
            if let Some(c) = self.adrof("cdpath") {
                for cdp in &c {
                    let mut buf: Str = Vec::new();
                    if !cdp.is_empty() {
                        buf.extend_from_slice(cdp);
                        if cdp.last() != Some(&('/' as Char)) {
                            buf.push('/' as Char);
                        }
                    }
                    buf.extend_from_slice(&cp);
                    let dp = self.dnormalize(&buf, self.symlinks == SYM_IGNORE || self.symlinks == SYM_EXPAND);
                    if chdir(&dp) {
                        self.printd = true;
                        return Some(self.dgoto(dp));
                    } else if chdir(&cp) {
                        self.printd = true;
                        return Some(self.dgoto(cp));
                    }
                }
            }
        }
        let dp = self.varval_c(&cp);
        if (dp.first() == Some(&('/' as Char)) || dp.first() == Some(&('.' as Char))) && chdir(&dp) {
            self.printd = true;
            return Some(self.dgoto(dp));
        }
        if !self.bequiet {
            let e = strerror_of_errno(serrno);
            let cb = c2bytes(&cp);
            self.stderror(ERR_SYSTEM, &[Arg::S(&cb), Arg::S(e.as_bytes())]);
        }
        None
    }

    pub fn dopushd(&mut self, v: &[Str]) {
        let (dflag, n) = self.skipargs(v, "plvn", " [-|<dir>|+<n>]");
        self.printd = true;
        let cp: Option<Str> = if dflag & DIR_OLD != 0 { Some(self.varval("owd")) } else { v.get(n).cloned() };
        let dp: usize;
        match cp {
            None => {
                if self.adrof("pushdtohome").is_some() {
                    let h = self.varval("home");
                    if h.is_empty() {
                        self.stderror(ERR_NAME | ERR_NOHOMEDIR, &[]);
                    }
                    if !chdir(&h) {
                        self.stderror(ERR_NAME | ERR_CANTCHANGE, &[]);
                    }
                    let c = match self.dfollow(&h, dflag & DIR_OLD != 0) {
                        None => return,
                        Some(c) => c,
                    };
                    let i = self.dcwd;
                    self.dring.insert(i, c);
                    dp = i;
                } else {
                    let len = self.dring.len();
                    let d = (self.dcwd + 1) % len;
                    if d == self.dcwd {
                        self.stderror(ERR_NAME | ERR_NODIR, &[]);
                    }
                    let name = self.dring[d].clone();
                    if !chdir(&name) {
                        let e = strerror_last();
                        let nb = c2bytes(&name);
                        self.stderror(ERR_SYSTEM, &[Arg::S(&nb), Arg::S(e.as_bytes())]);
                    }
                    let x = self.dring.remove(d);
                    if d < self.dcwd {
                        self.dcwd -= 1;
                    }
                    let i = self.dcwd;
                    self.dring.insert(i, x);
                    dp = i;
                }
            }
            Some(cp) => {
                if dflag & DIR_OLD == 0 && n + 1 < v.len() {
                    self.stderror(ERR_NAME | ERR_TOOMANY, &[]);
                }
                if let Some(d) = self.dfind(&cp) {
                    let name = self.dring[d].clone();
                    if !chdir(&name) {
                        let e = strerror_last();
                        let nb = c2bytes(&name);
                        self.stderror(ERR_SYSTEM, &[Arg::S(&nb), Arg::S(e.as_bytes())]);
                    }
                    if self.adrof("dextract").is_some() {
                        dp = self.dextract(d);
                    } else {
                        dp = d;
                    }
                } else {
                    let c = match self.dfollow(&cp, dflag & DIR_OLD != 0) {
                        None => return,
                        Some(c) => c,
                    };
                    let i = self.dcwd;
                    self.dring.insert(i, c);
                    dp = i;
                }
            }
        }
        self.dnewcwd(dp, dflag);
    }

    fn dfind(&mut self, cp: &[Char]) -> Option<usize> {
        if cp.first() != Some(&('+' as Char)) {
            return None;
        }
        let rest = &cp[1..];
        if !rest.iter().all(|&c| is_digit(c)) {
            return None;
        }
        let i = self.getn(rest);
        if i <= 0 {
            return None;
        }
        let n = self.dring.len();
        if i as usize >= n {
            self.stderror(ERR_NAME | ERR_DEEP, &[]);
        }
        Some((self.dcwd + i as usize) % n)
    }

    pub fn dopopd(&mut self, v: &[Str]) {
        let (dflag, n) = self.skipargs(v, "plvn", " [-|+<n>]");
        self.printd = true;
        let cp: Option<Str> = if dflag & DIR_OLD != 0 { Some(self.varval("owd")) } else { v.get(n).cloned() };
        let dp = match cp {
            None => self.dcwd,
            Some(cp) => {
                if dflag & DIR_OLD == 0 && n + 1 < v.len() {
                    self.stderror(ERR_NAME | ERR_TOOMANY, &[]);
                }
                match self.dfind(&cp) {
                    None => self.stderror(ERR_NAME | ERR_BADDIR, &[]),
                    Some(d) => d,
                }
            }
        };
        if self.dring.len() == 1 {
            self.stderror(ERR_NAME | ERR_EMPTY, &[]);
        }
        let len = self.dring.len();
        if dp == self.dcwd {
            let p = (dp + 1) % len;
            let name = self.dring[p].clone();
            if !chdir(&name) {
                let e = strerror_last();
                let nb = c2bytes(&name);
                self.stderror(ERR_SYSTEM, &[Arg::S(&nb), Arg::S(e.as_bytes())]);
            }
            self.dring.remove(dp);
            let np = if p > dp { p - 1 } else { p };
            self.dnewcwd(np, dflag);
        } else {
            self.dring.remove(dp);
            if dp < self.dcwd {
                self.dcwd -= 1;
            }
            self.printdirs(dflag);
        }
    }

    /// dcanon: canonicalize the pathname, removing excess ./ and ../.
    pub fn dcanon(&mut self, cp0: &[Char]) -> Str {
        let mut cp: Str = cp0.to_vec();
        if cp.first() != Some(&('/' as Char)) {
            let mut p1 = self.varval("cwd");
            if p1.is_empty() || p1[0] != '/' as Char {
                match agetcwd() {
                    None => {
                        let e = strerror_last();
                        let pn = self.progname.clone();
                        self.xprintf("%s: %s\n", &[Arg::S(pn.as_bytes()), Arg::S(e.as_bytes())]);
                        self.setcopy("cwd", &s2c("/"), VAR_READWRITE | VAR_NOGLOB);
                    }
                    Some(c) => self.setv("cwd", c, VAR_READWRITE | VAR_NOGLOB),
                }
                p1 = self.varval("cwd");
            }
            let mut t = p1;
            t.push('/' as Char);
            t.extend_from_slice(&cp);
            cp = t;
        }
        // Work on a component list approach mirroring dcanon_internal.
        let mut res = canon_walk(self, cp);
        // fix home
        let p1 = self.varval("home");
        if !p1.is_empty() && p1[0] == '/' as Char {
            let cc = p1.len();
            let in_home = res.starts_with(&p1) && (res.len() == cc || res[cc] == '/' as Char);
            if !in_home {
                if let Some(hd) = stat_dev_ino(&c2bytes(&p1)) {
                    let mut p2 = res.clone();
                    let mut found = false;
                    while !p2.is_empty() {
                        match stat_dev_ino(&c2bytes(&p2)) {
                            None => break,
                            Some(x) => {
                                if x == hd {
                                    found = true;
                                    break;
                                }
                            }
                        }
                        match strrchr(&p2, '/') {
                            Some(i) => p2.truncate(i),
                            None => break,
                        }
                    }
                    if !p2.is_empty() && found {
                        let mut n = p1.clone();
                        n.extend_from_slice(&res[p2.len()..]);
                        res = n;
                    }
                }
            }
        }
        res
    }

    fn dnewcwd(&mut self, dp: usize, dflag: i32) {
        let mut dp = dp;
        if self.adrof("dunique").is_some() {
            let name = self.dring[dp].clone();
            if let Some(i) = (0..self.dring.len()).find(|&i| i != dp && self.dring[i] == name) {
                self.dring.remove(i);
                if i < dp {
                    dp -= 1;
                }
            }
        }
        self.dcwd = dp;
        let c = self.dcwd_name();
        self.dset(&c);
        self.dgetstack();
        let mut print = self.printd;
        if self.adrof("pushdsilent").is_some() {
            print = false;
        }
        if dflag & DIR_PRINT != 0 {
            print = true;
        }
        if self.bequiet {
            print = false;
        }
        if print {
            self.printdirs(dflag);
        }
        self.cwd_cmd();
    }

    pub fn dsetstack(&mut self) {
        let vp = match self.adrof("dirstack") {
            None => return,
            Some(v) => v,
        };
        let cur = self.dcwd_name();
        self.dring = vec![cur];
        self.dcwd = 0;
        for w in vp.iter() {
            if w.is_empty() {
                break;
            }
            let i = self.dcwd;
            self.dring.insert(i, w.clone());
            self.dcwd += 1;
        }
        self.dgetstack();
    }

    fn dgetstack(&mut self) {
        if self.adrof("dirstack").is_none() {
            return;
        }
        let v = self.dring.clone();
        self.setq(&s2c("dirstack"), v, VAR_READWRITE, false);
    }

    pub fn getstakd(&self, cnt: i32) -> Option<Str> {
        let n = self.dring.len();
        if cnt < 0 {
            return Some(self.dring[(self.dcwd + n - 1) % n].clone());
        }
        if cnt as usize >= n && cnt > 0 {
            return None;
        }
        Some(self.dring[(self.dcwd + cnt as usize) % n].clone())
    }

    fn dextract(&mut self, dp: usize) -> usize {
        if dp == self.dcwd {
            return dp;
        }
        let x = self.dring.remove(dp);
        if dp < self.dcwd {
            self.dcwd -= 1;
        }
        let i = self.dcwd;
        self.dring.insert(i, x);
        self.dcwd += 1;
        i
    }

    pub fn loaddirs(&mut self, fname: Option<Str>) {
        self.bequiet = true;
        let f = match fname {
            Some(f) => f,
            None => {
                let d = self.varval("dirsfile");
                if !d.is_empty() {
                    d
                } else {
                    s2c("~/.cshdirs")
                }
            }
        };
        let cmd = vec![s2c("source"), f];
        let r = self.catch_reset(|s| s.dosource(&cmd));
        self.bequiet = false;
        if let Err(e) = r {
            std::panic::resume_unwind(e);
        }
    }

    pub fn recdirs(&mut self, fname: Option<Str>, def: bool) {
        if fname.is_none() && !def {
            return;
        }
        let ophup = self.phup_disabled;
        self.phup_disabled = true;
        let fname = match fname {
            None => {
                let d = self.varval("dirsfile");
                if d.is_empty() {
                    spl(&self.varval("home"), &s2c("/.cshdirs"))
                } else {
                    d
                }
            }
            Some(f) => self.globone(&f, G_ERROR),
        };
        let c = c2cstring(&fname);
        let fp = unsafe { libc::open(c.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC, 0o600) };
        if fp == -1 {
            self.phup_disabled = ophup;
            return;
        }
        let snum = self.varval("savedirs");
        let mut num: u64 = if snum.is_empty() { u64::MAX } else { crate::proc::atoi(&c2s(&snum)) as u32 as u64 };
        let oldidfds = self.didfds;
        self.didfds = false;
        self.flush();
        let ftmp = self.shout;
        self.shout = fp;
        let n = self.dring.len();
        let mut cdflag = false;
        for k in 0..n {
            let i = (self.dcwd + n - 1 - k) % n;
            let name = quote_meta(&self.dring[i]);
            if !cdflag {
                cdflag = true;
                self.xprintf("cd %S\n", &[Arg::W(&name)]);
            } else {
                self.xprintf("pushd %S\n", &[Arg::W(&name)]);
            }
            if num == 0 {
                break;
            }
            num -= 1;
        }
        self.flush();
        unsafe { libc::close(fp) };
        self.shout = ftmp;
        self.didfds = oldidfds;
        self.phup_disabled = ophup;
    }
}

/// The component walk of dcanon_internal on an absolute path.
fn canon_walk(sh: &mut Shell, cp0: Str) -> Str {
    // Faithful port operating on a mutable buffer with explicit indices.
    let mut cp: Str = cp0;
    cp.push(0);
    let mut p: usize = 0;
    loop {
        if cp[p] == 0 {
            break;
        }
        let mut sp = p;
        // flush extra slashes
        p += 1;
        while cp[p] == '/' as Char {
            p += 1;
        }
        sp += 1;
        if p != sp {
            let tail: Str = cp[p..].to_vec();
            cp.truncate(sp);
            cp.extend(tail);
        }
        p = sp;
        let mut slash = false;
        if cp[p] != 0 {
            p += 1;
            while cp[p] != 0 {
                if cp[p] == '/' as Char {
                    slash = true;
                    cp[p] = 0;
                    break;
                }
                p += 1;
            }
        }
        if cp[sp] == 0 {
            // null component
            sp -= 1;
            if sp == 0 {
                break;
            } else {
                cp[sp] = 0;
            }
        } else if cp[sp] == '.' as Char && cp[sp + 1] == 0 {
            if slash {
                let tail: Str = cp[p + 1..].to_vec();
                cp.truncate(sp);
                cp.extend(tail);
                sp -= 1;
                p = sp;
            } else {
                sp -= 1;
                if sp != 0 {
                    cp[sp] = 0;
                } else {
                    cp[sp + 1] = 0;
                }
            }
        } else if cp[sp] == '.' as Char && cp[sp + 1] == '.' as Char && cp[sp + 2] == 0 {
            sp -= 1;
            cp[sp] = 0; // form the pathname for readlink
            let prefix: Str = cp[..sp].to_vec();
            let link = if sp != 0 { readlink_c(&prefix) } else { None };
            if let Some(mlink) = link {
                if slash {
                    cp[p] = '/' as Char;
                }
                p = sp;
                cp[p] = '/' as Char;
                let rest: Str = cstr(&cp[p..]);
                let newcp: Str;
                let newp: usize;
                if mlink.first() != Some(&('/' as Char)) {
                    let mut s2 = sp;
                    loop {
                        s2 -= 1;
                        if cp[s2] == '/' as Char {
                            break;
                        }
                    }
                    s2 += 1;
                    let mut n: Str = cp[..s2].to_vec();
                    n.extend_from_slice(&mlink);
                    n.extend_from_slice(&rest);
                    newp = s2 - 1;
                    newcp = n;
                } else {
                    let mut n = mlink.clone();
                    n.extend_from_slice(&rest);
                    newcp = n;
                    newp = 0;
                }
                cp = newcp;
                cp.push(0);
                p = newp;
                continue;
            }
            cp[sp] = '/' as Char;
            if sp != 0 {
                loop {
                    sp -= 1;
                    if cp[sp] == '/' as Char {
                        break;
                    }
                }
            }
            if slash {
                let tail: Str = cp[p + 1..].to_vec();
                cp.truncate(sp + 1);
                cp.extend(tail);
                p = sp;
            } else if sp == 0 {
                cp[sp + 1] = 0;
            } else {
                cp[sp] = 0;
            }
        } else {
            // normal component
            let prefix: Str = cstr(&cp[..]);
            if sp != 0 && sh.symlinks == SYM_CHASE {
                if let Some(mlink) = readlink_c(&prefix) {
                    if slash {
                        cp[p] = '/' as Char;
                    }
                    let mut s2 = p;
                    let rest: Str = cstr(&cp[p..]);
                    let newcp: Str;
                    let newp: usize;
                    if mlink.first() != Some(&('/' as Char)) {
                        loop {
                            s2 -= 1;
                            if cp[s2] == '/' as Char {
                                break;
                            }
                        }
                        s2 += 1;
                        let mut n: Str = cp[..s2].to_vec();
                        n.extend_from_slice(&mlink);
                        n.extend_from_slice(&rest);
                        newp = s2 - 1;
                        newcp = n;
                    } else {
                        let mut n = mlink.clone();
                        n.extend_from_slice(&rest);
                        newcp = n;
                        newp = 0;
                    }
                    cp = newcp;
                    cp.push(0);
                    p = newp;
                    continue;
                }
            }
            if slash {
                cp[p] = '/' as Char;
            }
        }
    }
    cstr(&cp)
}

fn cstr(s: &[Char]) -> Str {
    s.iter().take_while(|&&c| c != 0).copied().collect()
}

/// quote_meta: backslash-quote shell metacharacters.
pub fn quote_meta(s: &[Char]) -> Str {
    let mut out = Vec::new();
    for &c in s {
        if cmap(c, _META | _QF | _QB | _ESC | _GLOB | _DOL) || c == '!' as Char || c == '^' as Char || c == '{' as Char || c == '}' as Char {
            out.push('\\' as Char);
        }
        out.push(c);
    }
    out
}
