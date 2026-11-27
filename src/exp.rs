//! sh.exp.c: expression evaluation.
use crate::chars::*;
use crate::errors::*;
use crate::glob::*;
use crate::parse::*;
use crate::printf::Arg;
use crate::shell::*;

const ADDOP: i32 = 1;
const MULOP: i32 = 2;
const EQOP: i32 = 4;
const RELOP: i32 = 8;
const RESTOP: i32 = 16;
const ANYOP: i32 = 31;

const EQEQ: i64 = 1;
const GTR: i64 = 2;
const LSS: i64 = 4;
const NOTEQ: i64 = 6;
const EQMATCH: i64 = 7;
const NOTEQMATCH: i64 = 8;

pub const TEXP_IGNORE: i32 = 1;
pub const TEXP_NOGLOB: i32 = 2;

const FILETESTS: &str = "erwxfdzoplstSXLbcugkmK";
const FILEVALS: &str = "ZAMCDIUGNFPL";

type W<'a> = &'a [Str];

fn cur<'a>(v: W<'a>, p: usize) -> Option<&'a Str> {
    v.get(p)
}

fn isa(cp: Option<&Str>, what: i32) -> i64 {
    let cp = match cp {
        None => return ((what & RESTOP) != 0) as i64,
        Some(c) => c,
    };
    if cp.is_empty() {
        return 0;
    }
    let c0 = cp[0];
    if cp.len() == 1 {
        if what & ADDOP != 0 && (c0 == '+' as Char || c0 == '-' as Char) {
            return 1;
        }
        if what & MULOP != 0 && (c0 == '*' as Char || c0 == '/' as Char || c0 == '%' as Char) {
            return 1;
        }
        if what & RESTOP != 0 && any("()!~^\"", c0) {
            return 1;
        }
    } else if cp.len() == 2 {
        let c1 = cp[1];
        if what & RESTOP != 0 {
            if c0 == '|' as Char && c1 == '&' as Char {
                return 1;
            }
            if c0 == '<' as Char && c1 == '<' as Char {
                return 1;
            }
            if c0 == '>' as Char && c1 == '>' as Char {
                return 1;
            }
        }
        if what & EQOP != 0 {
            if c0 == '=' as Char {
                if c1 == '=' as Char {
                    return EQEQ;
                }
                if c1 == '~' as Char {
                    return EQMATCH;
                }
            } else if c0 == '!' as Char {
                if c1 == '=' as Char {
                    return NOTEQ;
                }
                if c1 == '~' as Char {
                    return NOTEQMATCH;
                }
            }
        }
    }
    if what & RELOP != 0 {
        if c0 == '<' as Char {
            return LSS;
        }
        if c0 == '>' as Char {
            return GTR;
        }
    }
    0
}

fn weq(v: W, p: usize, s: &str) -> bool {
    v.get(p).map(|w| eq(w, s)).unwrap_or(false)
}

fn putn(n: i64) -> Str {
    s2c(&n.to_string())
}

impl Shell {
    pub fn expr(&mut self, v: W, p: &mut usize) -> i64 {
        self.exp0(v, p, 0)
    }

    pub fn exp0(&mut self, v: W, p: &mut usize, ignore: i32) -> i64 {
        let mut p1 = self.exp1(v, p, ignore);
        while weq(v, *p, "||") {
            *p += 1;
            let ig = if (ignore & TEXP_IGNORE) != 0 || p1 != 0 { 1 } else { 0 };
            let p2 = if self.compat_expr { self.exp0(v, p, ig) } else { self.exp1(v, p, ig) };
            if self.compat_expr || (ignore & TEXP_IGNORE) == 0 {
                p1 = (p1 != 0 || p2 != 0) as i64;
            }
            if self.compat_expr {
                break;
            }
        }
        p1
    }

    fn exp1(&mut self, v: W, p: &mut usize, ignore: i32) -> i64 {
        let mut p1 = self.exp2x(v, p, ignore);
        while weq(v, *p, "&&") {
            *p += 1;
            let ig = if (ignore & TEXP_IGNORE) != 0 || p1 == 0 { 1 } else { 0 };
            let p2 = if self.compat_expr { self.exp1(v, p, ig) } else { self.exp2x(v, p, ig) };
            if self.compat_expr || (ignore & TEXP_IGNORE) == 0 {
                p1 = (p1 != 0 && p2 != 0) as i64;
            }
            if self.compat_expr {
                break;
            }
        }
        p1
    }

    fn exp2x(&mut self, v: W, p: &mut usize, ignore: i32) -> i64 {
        let mut p1 = self.exp2a(v, p, ignore);
        while weq(v, *p, "|") {
            *p += 1;
            let p2 = if self.compat_expr { self.exp2x(v, p, ignore) } else { self.exp2a(v, p, ignore) };
            if self.compat_expr || (ignore & TEXP_IGNORE) == 0 {
                p1 |= p2;
            }
            if self.compat_expr {
                break;
            }
        }
        p1
    }

    fn exp2a(&mut self, v: W, p: &mut usize, ignore: i32) -> i64 {
        let mut p1 = self.exp2b(v, p, ignore);
        while weq(v, *p, "^") {
            *p += 1;
            let p2 = if self.compat_expr { self.exp2a(v, p, ignore) } else { self.exp2b(v, p, ignore) };
            if self.compat_expr || (ignore & TEXP_IGNORE) == 0 {
                p1 ^= p2;
            }
            if self.compat_expr {
                break;
            }
        }
        p1
    }

    fn exp2b(&mut self, v: W, p: &mut usize, ignore: i32) -> i64 {
        let mut p1 = self.exp2c(v, p, ignore);
        while weq(v, *p, "&") {
            *p += 1;
            let p2 = if self.compat_expr { self.exp2b(v, p, ignore) } else { self.exp2c(v, p, ignore) };
            if self.compat_expr || (ignore & TEXP_IGNORE) == 0 {
                p1 &= p2;
            }
            if self.compat_expr {
                break;
            }
        }
        p1
    }

    fn exp2c(&mut self, v: W, p: &mut usize, mut ignore: i32) -> i64 {
        let p1 = self.exp3(v, p, ignore);
        let i = isa(cur(v, *p), EQOP);
        if i != 0 {
            *p += 1;
            if i == EQMATCH || i == NOTEQMATCH {
                ignore |= TEXP_NOGLOB;
            }
            let p2 = self.exp3(v, p, ignore);
            let mut r = i;
            if ignore & TEXP_IGNORE == 0 {
                r = match i {
                    EQEQ => (p1 == p2) as i64,
                    NOTEQ => (p1 != p2) as i64,
                    EQMATCH => gmatch_csh(self, &p1, &p2) as i64,
                    NOTEQMATCH => (!gmatch_csh(self, &p1, &p2)) as i64,
                    _ => i,
                };
            }
            return r;
        }
        self.egetn(&p1)
    }

    fn exp3(&mut self, v: W, p: &mut usize, ignore: i32) -> Str {
        let mut p1 = self.exp3a(v, p, ignore);
        loop {
            let mut i = isa(cur(v, *p), RELOP);
            if i == 0 {
                break;
            }
            *p += 1;
            if weq(v, *p, "=") {
                i |= 1;
                *p += 1;
            }
            let p2 = if self.compat_expr { self.exp3(v, p, ignore) } else { self.exp3a(v, p, ignore) };
            if ignore & TEXP_IGNORE == 0 {
                i = match i {
                    GTR => (self.egetn(&p1) > self.egetn(&p2)) as i64,
                    x if x == GTR | 1 => (self.egetn(&p1) >= self.egetn(&p2)) as i64,
                    LSS => (self.egetn(&p1) < self.egetn(&p2)) as i64,
                    x if x == LSS | 1 => (self.egetn(&p1) <= self.egetn(&p2)) as i64,
                    _ => i,
                };
            }
            p1 = putn(i);
            if self.compat_expr {
                break;
            }
        }
        p1
    }

    fn exp3a(&mut self, v: W, p: &mut usize, ignore: i32) -> Str {
        let mut p1 = self.exp4(v, p, ignore);
        if let Some(op) = cur(v, *p) {
            if op.len() >= 2 && any("<>", op[0]) && op[0] == op[1] {
                let op0 = op[0];
                *p += 1;
                let p2 = if self.compat_expr { self.exp3a(v, p, ignore) } else { self.exp4(v, p, ignore) };
                let a = self.egetn(&p1);
                let b = self.egetn(&p2);
                let i = if op0 == '<' as Char { a.wrapping_shl(b as u32) } else { a.wrapping_shr(b as u32) };
                p1 = putn(i);
            }
        }
        p1
    }

    fn exp4(&mut self, v: W, p: &mut usize, ignore: i32) -> Str {
        let mut p1 = self.exp5(v, p, ignore);
        let mut i: i64 = 0;
        while isa(cur(v, *p), ADDOP) != 0 {
            let op = v[*p][0];
            *p += 1;
            let p2 = if self.compat_expr { self.exp4(v, p, ignore) } else { self.exp5(v, p, ignore) };
            if ignore & TEXP_IGNORE == 0 {
                if op == '+' as Char {
                    i = self.egetn(&p1).wrapping_add(self.egetn(&p2));
                } else if op == '-' as Char {
                    i = self.egetn(&p1).wrapping_sub(self.egetn(&p2));
                }
            }
            p1 = putn(i);
            if self.compat_expr {
                break;
            }
        }
        p1
    }

    fn exp5(&mut self, v: W, p: &mut usize, ignore: i32) -> Str {
        let mut p1 = self.exp6(v, p, ignore);
        let mut i: i64 = 0;
        while isa(cur(v, *p), MULOP) != 0 {
            let opw = v[*p].clone();
            let op = opw[0];
            *p += 1;
            if ignore & TEXP_NOGLOB != 0 {
                return opw;
            }
            let p2 = if self.compat_expr { self.exp5(v, p, ignore) } else { self.exp6(v, p, ignore) };
            if ignore & TEXP_IGNORE == 0 {
                match op as u8 {
                    b'*' => i = self.egetn(&p1).wrapping_mul(self.egetn(&p2)),
                    b'/' => {
                        i = self.egetn(&p2);
                        if i == 0 {
                            self.stderror(ERR_DIV0, &[]);
                        }
                        i = self.egetn(&p1).wrapping_div(i);
                    }
                    b'%' => {
                        i = self.egetn(&p2);
                        if i == 0 {
                            self.stderror(ERR_MOD0, &[]);
                        }
                        i = self.egetn(&p1).wrapping_rem(i);
                    }
                    _ => {}
                }
            }
            p1 = putn(i);
            if self.compat_expr {
                break;
            }
        }
        p1
    }

    fn exp6(&mut self, v: W, p: &mut usize, ignore: i32) -> Str {
        if *p >= v.len() {
            self.stderror(ERR_NAME | ERR_EXPRESSION, &[]);
        }
        if weq(v, *p, "!") {
            *p += 1;
            let cp = self.exp6(v, p, ignore);
            let i = self.egetn(&cp);
            return putn((i == 0) as i64);
        }
        if weq(v, *p, "~") {
            *p += 1;
            let cp = self.exp6(v, p, ignore);
            let i = self.egetn(&cp);
            return putn(!i);
        }
        if weq(v, *p, "(") {
            *p += 1;
            let ccode = self.exp0(v, p, ignore);
            if *p >= v.len() || v[*p].first() != Some(&(')' as Char)) {
                self.stderror(ERR_NAME | ERR_EXPRESSION, &[]);
            }
            *p += 1;
            return putn(ccode);
        }
        if weq(v, *p, "{") {
            *p += 1;
            let start = *p;
            loop {
                if *p >= v.len() {
                    self.stderror(ERR_NAME | ERR_MISSING, &[Arg::C('}' as i64)]);
                }
                let w = &v[*p];
                *p += 1;
                if eq(w, "}") {
                    break;
                }
            }
            if ignore & TEXP_IGNORE != 0 {
                return Vec::new();
            }
            let faket = Command { dtyp: NODE_COMMAND, dflg: F_BACKQ, dcom: vec![s2c("{ ... }")], ..Default::default() };
            self.psavejob();
            if self.pfork(&faket, -1) == 0 {
                let words: Vec<Str> = v[start..*p - 1].to_vec();
                self.evalav(words);
                self.exitstat();
            }
            self.pwait();
            self.prestjob();
            return putn((self.getstatus() == 0) as i64);
        }
        if isa(cur(v, *p), ANYOP) != 0 {
            return Vec::new();
        }
        let cp = v[*p].clone();
        *p += 1;
        if cp.first() == Some(&('-' as Char)) && cp.len() > 1 && (any(FILETESTS, cp[1]) || any(FILEVALS, cp[1])) {
            return self.filetest(&cp, v, p, ignore);
        }
        if ignore & TEXP_NOGLOB != 0 {
            cp
        } else {
            self.globone(&cp, G_APPEND)
        }
    }

    pub fn filetest(&mut self, cp: &[Char], v: W, p: &mut usize, ignore: i32) -> Str {
        let at = |k: usize| cp.get(k).copied().unwrap_or(0);
        let mut ft = 1usize;
        while any(FILETESTS, at(ft)) {
            ft += 1;
        }
        if at(ft) == 0 && at(ft - 1) == 'L' as Char {
            ft -= 1;
        }
        let mut valtest: Char = 0;
        let mut errval = s2c("0");
        let mut pmask: u32 = 0xffff;
        let mut altout = false;
        if any(FILEVALS, at(ft)) {
            valtest = at(ft);
            ft += 1;
            errval = if valtest == 'F' as Char { s2c(":") } else { s2c("-1") };
            if valtest == 'P' as Char && at(ft) >= '0' as Char && at(ft) <= '7' as Char {
                pmask = at(ft) - '0' as Char;
                ft += 1;
                while at(ft) >= '0' as Char && at(ft) <= '7' as Char {
                    pmask = 8 * pmask + (at(ft) - '0' as Char);
                    ft += 1;
                }
            }
            if at(ft) == ':' as Char && at(ft + 1) == 0 && any("AMCUGP", valtest) {
                altout = true;
                ft += 1;
            }
        }
        if at(ft) != 0 || ft == 1 {
            self.stderror(ERR_NAME | ERR_FILEINQ, &[]);
        }
        if isa(cur(v, *p), ANYOP) != 0 {
            let missing = match cur(v, *p) {
                None => true,
                Some(w) => stat_path(&c2bytes(w)).is_none(),
            };
            if missing {
                self.stderror(ERR_NAME | ERR_FILENAME, &[]);
            }
        }
        let dp = v[*p].clone();
        *p += 1;
        if ignore & TEXP_IGNORE != 0 {
            return Vec::new();
        }
        let ep = if ignore & TEXP_NOGLOB == 0 { self.globone(&dp, G_APPEND) } else { dp };
        let epb = c2bytes(&ep);
        let mut st: Option<libc::stat> = None;
        let mut lst: Option<libc::stat> = None;
        let mut i: i64 = 0;
        let mut ftp = 1usize;
        loop {
            let f = at(ftp);
            match char::from_u32(f).unwrap_or('\0') {
                'r' => i = (sh_access(&epb, libc::R_OK, self) == 0) as i64,
                'w' => i = (sh_access(&epb, libc::W_OK, self) == 0) as i64,
                'x' => i = (sh_access(&epb, libc::X_OK, self) == 0) as i64,
                'X' => i = self.find_cmd(&ep, false) as i64,
                't' => {
                    let n: i32 = String::from_utf8_lossy(&epb).trim().parse().unwrap_or(0);
                    i = (unsafe { libc::isatty(n) } == 1) as i64;
                }
                fc => {
                    let s: libc::stat;
                    if fc.to_ascii_lowercase() == 'l' {
                        if lst.is_none() {
                            match lstat_path(&epb) {
                                None => return errval,
                                Some(x) => lst = Some(x),
                            }
                        }
                        if fc == 'L' {
                            st = lst;
                        }
                    } else if st.is_none() {
                        match stat_path(&epb) {
                            None => return errval,
                            Some(x) => st = Some(x),
                        }
                    }
                    s = if fc == 'l' { lst.unwrap() } else { st.unwrap_or_else(|| lst.unwrap()) };
                    let m = s.st_mode as u32;
                    let fmt = m & libc::S_IFMT as u32;
                    match fc {
                        'f' => i = (fmt == libc::S_IFREG as u32) as i64,
                        'd' => i = (fmt == libc::S_IFDIR as u32) as i64,
                        'p' => i = (fmt == libc::S_IFIFO as u32) as i64,
                        'm' | 'K' => i = 0,
                        'l' => i = (fmt == libc::S_IFLNK as u32) as i64,
                        'S' => i = (fmt == libc::S_IFSOCK as u32) as i64,
                        'b' => i = (fmt == libc::S_IFBLK as u32) as i64,
                        'c' => i = (fmt == libc::S_IFCHR as u32) as i64,
                        'u' => i = (m & libc::S_ISUID as u32 != 0) as i64,
                        'g' => i = (m & libc::S_ISGID as u32 != 0) as i64,
                        'k' => i = (m & libc::S_ISVTX as u32 != 0) as i64,
                        'z' => i = (s.st_size == 0) as i64,
                        's' => i = (st.map(|x| x.st_size).unwrap_or(s.st_size) != 0) as i64,
                        'e' => i = 1,
                        'o' => i = (s.st_uid == self.uid) as i64,
                        'D' => i = s.st_dev as i64,
                        'I' => i = s.st_ino as i64,
                        'F' => {
                            return s2c(&format!("{}:{}", s.st_dev as i32, s.st_ino as i32));
                        }
                        'L' => {
                            if at(ftp + 1) != 0 {
                                i = 1;
                            } else {
                                return match std::fs::read_link(c2s(&ep)) {
                                    Ok(pth) => {
                                        use std::os::unix::ffi::OsStrExt;
                                        bytes2c(pth.as_os_str().as_bytes())
                                    }
                                    Err(_) => errval,
                                };
                            }
                        }
                        'N' => i = s.st_nlink as i64,
                        'P' => {
                            let mask = (libc::S_IRWXU | libc::S_IRWXG | libc::S_IRWXO | libc::S_ISUID | libc::S_ISGID) as u32;
                            let mut st = format!("{:o}", pmask & (mask & m));
                            if altout && !st.starts_with('0') {
                                st.insert(0, '0');
                            }
                            return s2c(&st);
                        }
                        'U' => {
                            if altout {
                                if let Some(n) = user_name(s.st_uid) {
                                    return bytes2c(&n);
                                }
                            }
                            i = s.st_uid as i64;
                        }
                        'G' => {
                            if altout {
                                if let Some(n) = group_name(s.st_gid) {
                                    return bytes2c(&n);
                                }
                            }
                            i = s.st_gid as i64;
                        }
                        'Z' => i = s.st_size as i64,
                        'A' | 'M' | 'C' => {
                            let t = if fc == 'A' {
                                s.st_atime
                            } else if fc == 'M' {
                                s.st_mtime
                            } else {
                                s.st_ctime
                            };
                            if altout {
                                return s2c(&ctime_str(t as i64));
                            }
                            i = t as i64;
                        }
                        _ => {}
                    }
                }
            }
            ftp += 1;
            if at(ftp) == 0 || i == 0 {
                break;
            }
        }
        putn(i)
    }

    pub fn evalav(&mut self, v: Vec<Str>) {
        self.setstatus(0);
        let mut w = v;
        self.alias(&mut w);
        let n = w.len();
        let mut t = self.syntax(&w, 0, n, 0);
        if let Some(tt) = t.as_mut() {
            if tt.dflg & F_REDIR != 0 {
                tt.dflg |= F_FORK;
            }
        }
        if self.seterr.is_some() {
            self.stderror(ERR_OLD, &[]);
        }
        self.execute(t.as_deref_mut(), -1, None, None, true);
    }

    fn egetn(&mut self, cp: &[Char]) -> i64 {
        if !cp.is_empty() && cp[0] != '-' as Char && !is_digit(cp[0]) {
            self.stderror(ERR_NAME | ERR_EXPRESSION, &[]);
        }
        self.getn(cp)
    }
}

pub fn stat_path(p: &[u8]) -> Option<libc::stat> {
    let c = std::ffi::CString::new(p.to_vec()).ok()?;
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        if libc::stat(c.as_ptr(), &mut st) == 0 {
            Some(st)
        } else {
            None
        }
    }
}
pub fn lstat_path(p: &[u8]) -> Option<libc::stat> {
    let c = std::ffi::CString::new(p.to_vec()).ok()?;
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        if libc::lstat(c.as_ptr(), &mut st) == 0 {
            Some(st)
        } else {
            None
        }
    }
}

pub fn user_name(uid: libc::uid_t) -> Option<Vec<u8>> {
    unsafe {
        let pw = libc::getpwuid(uid);
        if pw.is_null() {
            None
        } else {
            Some(std::ffi::CStr::from_ptr((*pw).pw_name).to_bytes().to_vec())
        }
    }
}
pub fn group_name(gid: libc::gid_t) -> Option<Vec<u8>> {
    unsafe {
        let gr = libc::getgrgid(gid);
        if gr.is_null() {
            None
        } else {
            Some(std::ffi::CStr::from_ptr((*gr).gr_name).to_bytes().to_vec())
        }
    }
}

pub fn ctime_str(t: i64) -> String {
    unsafe {
        let tt: libc::time_t = t as libc::time_t;
        // ctime() is not bound by libc on every platform; ctime_r is the same
        // formatting (needs a 26-byte buffer).
        let mut buf = [0 as libc::c_char; 64];
        let p = libc::ctime_r(&tt, buf.as_mut_ptr());
        if p.is_null() {
            return String::new();
        }
        let s = std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
        s.trim_end_matches('\n').to_string()
    }
}

fn sh_access(name: &[u8], mode: i32, sh: &Shell) -> i32 {
    if name.is_empty() {
        return 1;
    }
    let c = match std::ffi::CString::new(name.to_vec()) {
        Ok(c) => c,
        Err(_) => return 1,
    };
    if mode != libc::W_OK && mode != libc::X_OK {
        return unsafe { libc::access(c.as_ptr(), mode) };
    }
    let st = match stat_path(name) {
        None => return 1,
        Some(s) => s,
    };
    let mut m: u32;
    if unsafe { libc::access(c.as_ptr(), mode) } == 0 {
        if (st.st_mode & libc::S_IFMT) == libc::S_IFDIR && mode == libc::X_OK {
            return 0;
        }
        m = if mode == libc::W_OK {
            (libc::S_IWUSR | libc::S_IWGRP | libc::S_IWOTH) as u32
        } else {
            (libc::S_IXUSR | libc::S_IXGRP | libc::S_IXOTH) as u32
        };
    } else if sh.euid == st.st_uid {
        m = (mode as u32) << 6;
    } else if sh.egid == st.st_gid {
        m = (mode as u32) << 3;
    } else {
        m = mode as u32;
        unsafe {
            let n = libc::getgroups(0, std::ptr::null_mut());
            if n > 0 {
                let mut g = vec![0 as libc::gid_t; n as usize];
                let n = libc::getgroups(n, g.as_mut_ptr());
                for k in 0..n.max(0) as usize {
                    if g[k] == st.st_gid {
                        m <<= 3;
                        break;
                    }
                }
            }
        }
    }
    if (st.st_mode as u32) & m != 0 {
        0
    } else {
        1
    }
}
