//! sh.glob.c and glob.c: filename globbing, brace/tilde expansion and
//! command substitution.
use crate::chars::*;
use crate::errors::*;
use crate::parse::*;
use crate::printf::Arg;
use crate::shell::*;
use std::ffi::CString;

pub const G_NONE: i32 = 0;
pub const G_GLOB: i32 = 1;
pub const G_CSH: i32 = 2;

pub const G_ERROR: i32 = 0;
pub const G_IGNORE: i32 = 1;
pub const G_APPEND: i32 = 2;

// glob(3) flags
const GLOB_APPEND: i32 = 0x0001;
const GLOB_NOCHECK: i32 = 0x0010;
const GLOB_NOSORT: i32 = 0x0020;
const GLOB_QUOTE: i32 = 0x0400;
const GLOB_NOMAGIC: i32 = 0x0200;
const GLOB_ALTNOT: i32 = 0x1000;
const GLOB_DOT: i32 = 0x2000;
const GLOB_STAR: i32 = 0x4000;
const GLOB_MAGCHAR: i32 = 0x0100;
const GLOB_MARK: i32 = 0x0008;
const GLOB_ERR: i32 = 0x0004;
const GLOB_ABEND: i32 = -2;

// Pattern char encoding: low 24 bits char, flags above
const M_META: u32 = 0x4000_0000;
const M_PROTECT: u32 = 0x2000_0000;
const M_MASK: u32 = 0x7FFF_FFFF;
const M_CHAR: u32 = 0x1FFF_FFFF;
const fn meta(c: char) -> u32 {
    c as u32 | M_META
}
const M_ALL: u32 = meta('*');
const M_END: u32 = meta(']');
const M_NOT: u32 = meta('!');
const M_ALTNOT: u32 = meta('^');
const M_ONE: u32 = meta('?');
const M_RNG: u32 = meta('-');
const M_SET: u32 = meta('[');

struct GlobT {
    pathv: Vec<Vec<u8>>,
    flags: i32,
    matchc: usize,
}

extern "C" {
    fn wcscoll(a: *const libc::wchar_t, b: *const libc::wchar_t) -> libc::c_int;
}

pub fn globcharcoll(mut c1: Char, mut c2: Char, cs: bool) -> i32 {
    if c1 == c2 {
        return 0;
    }
    if cs {
        c1 = to_lower(c1);
        c2 = to_lower(c2);
    } else {
        if is_lower(c1) && is_upper(c2) {
            return 1;
        }
        if is_upper(c1) && is_lower(c2) {
            return -1;
        }
    }
    let s1 = [c1 as libc::wchar_t, 0];
    let s2 = [c2 as libc::wchar_t, 0];
    unsafe { wcscoll(s1.as_ptr(), s2.as_ptr()) }
}

fn lstat_ok(p: &[u8]) -> Option<libc::stat> {
    let c = CString::new(p.to_vec()).ok()?;
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        if libc::lstat(c.as_ptr(), &mut st) == 0 {
            Some(st)
        } else {
            None
        }
    }
}
fn stat_ok(p: &[u8]) -> Option<libc::stat> {
    let c = CString::new(p.to_vec()).ok()?;
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        if libc::stat(c.as_ptr(), &mut st) == 0 {
            Some(st)
        } else {
            None
        }
    }
}
fn is_dir(st: &libc::stat) -> bool {
    (st.st_mode & libc::S_IFMT) == libc::S_IFDIR
}
fn is_lnk(st: &libc::stat) -> bool {
    (st.st_mode & libc::S_IFMT) == libc::S_IFLNK
}

/// Read directory entries (names as bytes).
pub fn read_dir_names(dir: &[u8]) -> Option<Vec<Vec<u8>>> {
    let d = if dir.is_empty() { b".".to_vec() } else { dir.to_vec() };
    let c = CString::new(d).ok()?;
    unsafe {
        let dp = libc::opendir(c.as_ptr());
        if dp.is_null() {
            return None;
        }
        let mut out = Vec::new();
        loop {
            let e = libc::readdir(dp);
            if e.is_null() {
                break;
            }
            let name = std::ffi::CStr::from_ptr((*e).d_name.as_ptr()).to_bytes().to_vec();
            out.push(name);
        }
        libc::closedir(dp);
        Some(out)
    }
}

fn decode_name(b: &[u8]) -> Vec<Char> {
    bytes2c(b)
}

/// The glob(3) work-alike. `pattern` is a byte string with backslash
/// quoting (as produced by short2qstr).
fn do_glob(pattern: &[u8], flags: i32, pglob: &mut GlobT) -> i32 {
    let oldpathc = pglob.pathv.len();
    pglob.flags = flags & !GLOB_MAGCHAR;
    pglob.matchc = 0;
    let (not, m_not) = if pglob.flags & GLOB_ALTNOT != 0 { ('^' as u32, M_ALTNOT) } else { ('!' as u32, M_NOT) };

    // decode pattern to wide chars, honoring quotes
    let wide: Vec<Char> = bytes2c(pattern);
    let mut pi = 0usize;
    let no_match = wide.first().copied() == Some(not);
    if no_match {
        pi += 1;
    }
    let mut qpat: Vec<u32> = Vec::new();
    if flags & GLOB_QUOTE != 0 {
        while pi < wide.len() {
            let mut c = wide[pi];
            pi += 1;
            if c == '\\' as Char {
                if pi >= wide.len() {
                    c = '\\' as Char;
                } else {
                    c = wide[pi];
                    pi += 1;
                }
                qpat.push((c & M_CHAR) | M_PROTECT);
            } else {
                qpat.push(c & M_CHAR);
            }
        }
    } else {
        qpat.extend(wide[pi..].iter().map(|&c| c & M_CHAR));
    }
    let mut buf: Vec<u32> = Vec::new();
    let mut q = 0usize;
    while q < qpat.len() {
        let c = qpat[q];
        q += 1;
        match c {
            x if x == '[' as u32 => {
                let c2 = qpat.get(q).copied().unwrap_or(0);
                if c2 == not {
                    q += 1;
                }
                let rest_has_rbracket = q < qpat.len() && qpat[q + 1..].iter().any(|&x| x == ']' as u32);
                if q >= qpat.len() || !rest_has_rbracket {
                    buf.push('[' as u32);
                    if c2 == not {
                        q -= 1;
                    }
                    continue;
                }
                pglob.flags |= GLOB_MAGCHAR;
                buf.push(M_SET);
                if c2 == not {
                    buf.push(m_not);
                }
                let mut c = qpat[q];
                q += 1;
                loop {
                    buf.push(c & !M_PROTECT);
                    if qpat.get(q).copied() == Some('-' as u32) {
                        let c3 = qpat.get(q + 1).copied().unwrap_or(0);
                        if c3 != ']' as u32 {
                            buf.push(M_RNG);
                            buf.push(c3 & !M_PROTECT);
                            q += 2;
                        }
                    }
                    c = qpat.get(q).copied().unwrap_or(']' as u32);
                    q += 1;
                    if c == ']' as u32 {
                        break;
                    }
                }
                buf.push(M_END);
            }
            x if x == '?' as u32 => {
                pglob.flags |= GLOB_MAGCHAR;
                buf.push(M_ONE);
            }
            x if x == '*' as u32 => {
                pglob.flags |= GLOB_MAGCHAR;
                let n = buf.len();
                let last_all = n >= 1 && buf[n - 1] == M_ALL;
                if !last_all
                    || ((flags & GLOB_STAR) != 0
                        && (n < 2 || buf[n - 2] != M_ALL || n < 3 || buf[n - 3] != M_ALL))
                {
                    buf.push(M_ALL);
                }
            }
            _ => buf.push(c & !M_PROTECT),
        }
    }
    let err = if buf.is_empty() { 0 } else { glob2(&mut Vec::new(), &buf, 0, pglob, no_match) };
    if err != 0 {
        return err;
    }
    if pglob.pathv.len() == oldpathc
        && ((flags & GLOB_NOCHECK) != 0 || ((flags & GLOB_NOMAGIC) != 0 && (pglob.flags & GLOB_MAGCHAR) == 0))
    {
        if flags & GLOB_QUOTE == 0 {
            pglob.pathv.push(pattern.to_vec());
        } else {
            let mut copy = Vec::new();
            let mut i = 0;
            while i < pattern.len() {
                if pattern[i] == b'\\' {
                    i += 1;
                    if i >= pattern.len() {
                        i -= 1;
                    }
                }
                copy.push(pattern[i]);
                i += 1;
            }
            pglob.pathv.push(copy);
        }
        return 0;
    } else if flags & GLOB_NOSORT == 0 && pglob.pathv.len() != oldpathc {
        pglob.pathv[oldpathc..].sort_by(|a, b| {
            let ca = CString::new(a.clone()).unwrap_or_default();
            let cb = CString::new(b.clone()).unwrap_or_default();
            let r = unsafe { libc::strcoll(ca.as_ptr(), cb.as_ptr()) };
            r.cmp(&0)
        });
    }
    0
}

fn push_char_bytes(pathbuf: &mut Vec<u8>, c: u32) {
    one_wctomb(pathbuf, c & M_CHAR);
}

fn glob2(pathbuf: &mut Vec<u8>, pat: &[u32], mut pi: usize, pglob: &mut GlobT, no_match: bool) -> i32 {
    let mut anymeta = false;
    loop {
        if pi >= pat.len() {
            let st = match lstat_ok(pathbuf) {
                None => return 0,
                Some(s) => s,
            };
            if (pglob.flags & GLOB_MARK) != 0 && pathbuf.last() != Some(&b'/') {
                let isd = is_dir(&st) || (is_lnk(&st) && stat_ok(pathbuf).map(|s| is_dir(&s)).unwrap_or(false));
                if isd {
                    pathbuf.push(b'/');
                }
            }
            pglob.matchc += 1;
            pglob.pathv.push(pathbuf.clone());
            return 0;
        }
        let mut p = pi;
        let orig_len = pathbuf.len();
        while p < pat.len() && pat[p] != '/' as u32 {
            if pat[p] & M_META != 0 {
                anymeta = true;
            }
            push_char_bytes(pathbuf, pat[p]);
            p += 1;
        }
        if !anymeta {
            pi = p;
            while pi < pat.len() && pat[pi] == '/' as u32 {
                pathbuf.push(b'/');
                pi += 1;
            }
        } else {
            pathbuf.truncate(orig_len);
            return glob3(pathbuf, pat, pi, p, pi, pglob, no_match);
        }
    }
}

fn glob3(
    pathbuf: &mut Vec<u8>,
    pat: &[u32],
    pattern: usize,
    restpattern: usize,
    mut pglobstar: usize,
    pglob: &mut GlobT,
    no_match: bool,
) -> i32 {
    let m_not = if pglob.flags & GLOB_ALTNOT != 0 { M_ALTNOT } else { M_NOT };
    let orig_len = pathbuf.len();
    let mut globstar = false;
    let mut chase_symlinks = false;
    let mut termstar = 0usize;
    let at = |k: usize| pat.get(k).copied().unwrap_or(0);
    while pglobstar < restpattern {
        if at(pglobstar) & M_MASK == M_ALL && at(pglobstar + 1) & M_MASK == M_ALL {
            globstar = true;
            chase_symlinks = at(pglobstar + 2) & M_MASK == M_ALL;
            termstar = pglobstar + 2 + chase_symlinks as usize;
            break;
        }
        pglobstar += 1;
    }
    if globstar {
        let err = if pglobstar == pattern && termstar == restpattern {
            if restpattern >= pat.len() {
                glob2(pathbuf, pat, restpattern - 1, pglob, no_match)
            } else {
                glob2(pathbuf, pat, restpattern + 1, pglob, no_match)
            }
        } else {
            glob3(pathbuf, pat, pattern, restpattern, termstar, pglob, no_match)
        };
        if err != 0 {
            return err;
        }
        pathbuf.truncate(orig_len);
    }
    if !pathbuf.is_empty() {
        match lstat_ok(pathbuf) {
            None => return 0,
            Some(st) => {
                if !is_dir(&st) {
                    // a symlink to a directory is followed by opendir
                    if !(is_lnk(&st) && stat_ok(pathbuf).map(|s| is_dir(&s)).unwrap_or(false)) {
                        return 0;
                    }
                }
            }
        }
    }
    let names = match read_dir_names(pathbuf) {
        None => {
            if pglob.flags & GLOB_ERR != 0 {
                return GLOB_ABEND;
            }
            return 0;
        }
        Some(n) => n,
    };
    let mut err = 0;
    for name in names {
        if name.first() == Some(&b'.') && at(pattern) != '.' as u32 {
            if pglob.flags & GLOB_DOT == 0 || name.len() == 1 || (name.len() == 2 && name[1] == b'.') {
                continue;
            }
        }
        pathbuf.truncate(orig_len);
        pathbuf.extend_from_slice(&name);
        let wname = decode_name(&name);
        if globstar {
            if !chase_symlinks {
                match lstat_ok(pathbuf) {
                    None => continue,
                    Some(st) if is_lnk(&st) => continue,
                    _ => {}
                }
            }
            if gmatch(&wname, &pat[pattern..termstar], m_not) == !no_match {
            } else {
                continue;
            }
            pathbuf.push(b'/');
            err = glob2(pathbuf, pat, pglobstar, pglob, no_match);
            if err != 0 {
                break;
            }
        } else {
            if gmatch(&wname, &pat[pattern..restpattern], m_not) == no_match {
                continue;
            }
            err = glob2(pathbuf, pat, restpattern, pglob, no_match);
            if err != 0 {
                break;
            }
        }
    }
    err
}

/// match() from glob.c, operating on wide characters.
fn gmatch(name: &[Char], pat: &[u32], m_not: u32) -> bool {
    let mut p = 0usize;
    let mut n = 0usize;
    let mut pat_next = 0usize;
    let mut name_next = 0usize;
    let name_start = 0usize;
    let mut name_end: Option<usize> = None;
    let pc = |k: usize| pat.get(k).copied().unwrap_or(0);
    while p < pat.len() || n < name.len() {
        if n >= name.len() {
            name_end = Some(n);
        }
        let c = pc(p);
        let wk = name.get(n).copied().unwrap_or(0);
        let mut failed = false;
        match c & M_MASK {
            M_ALL => {
                while pc(p + 1) & M_MASK == M_ALL {
                    p += 1;
                }
                pat_next = p;
                name_next = n + 1;
                p += 1;
                continue;
            }
            M_ONE => {
                if n >= name.len() {
                    failed = true;
                } else {
                    n += 1;
                    p += 1;
                    continue;
                }
            }
            M_SET => {
                let mut ok = false;
                if n >= name.len() {
                    failed = true;
                } else {
                    p += 1;
                    n += 1;
                    let negate = pc(p) & M_MASK == m_not;
                    if negate {
                        p += 1;
                    }
                    let mut wc = pc(p) & M_CHAR;
                    let mut wc1 = wc;
                    while p < pat.len() && pc(p) & M_MASK != M_END {
                        if pc(p) & M_MASK == M_RNG {
                            p += 1;
                            let wc2 = pc(p) & M_CHAR;
                            if globcharcoll(wc1, wk, false) <= 0 && globcharcoll(wk, wc2, false) <= 0 {
                                ok = true;
                            }
                        } else if wc == wk {
                            ok = true;
                        }
                        p += 1;
                        wc1 = wc;
                        wc = pc(p) & M_CHAR;
                    }
                    p += 1;
                    if ok == negate {
                        failed = true;
                    } else {
                        continue;
                    }
                }
            }
            _ => {
                if n >= name.len() || wk != (c & M_CHAR) {
                    failed = true;
                } else {
                    n += 1;
                    p += 1;
                    continue;
                }
            }
        }
        let _ = failed;
        if name_next != name_start && (name_end.is_none() || name_next <= name_end.unwrap()) {
            p = pat_next;
            n = name_next;
            continue;
        }
        return false;
    }
    true
}

/// short2qstr: convert to bytes, putting a backslash before quoted chars.
pub fn short2qstr(s: &[Char]) -> Vec<u8> {
    let mut out = Vec::new();
    for &c in s {
        if c & QUOTE != 0 && (c & INVALID_BYTE) != INVALID_BYTE {
            out.push(b'\\');
        }
        one_wctomb(&mut out, c);
    }
    out
}

/// trim: strip quote bits (except invalid bytes) from each word.
pub fn trim(v: &mut [Str]) {
    for w in v.iter_mut() {
        for c in w.iter_mut() {
            if (*c & INVALID_BYTE) != INVALID_BYTE {
                *c &= TRIM;
            }
        }
    }
}

pub fn trim1(w: &mut Str) {
    for c in w.iter_mut() {
        if (*c & INVALID_BYTE) != INVALID_BYTE {
            *c &= TRIM;
        }
    }
}

fn strip_w(mut w: Str) -> Str {
    for c in w.iter_mut() {
        *c &= TRIM;
    }
    w
}

impl Shell {
    pub fn tglob(&self, t: &[Str]) -> i32 {
        let mut gflag = 0;
        for w in t {
            let mut i = 0;
            if w.first() == Some(&('~' as Char)) || w.first() == Some(&('=' as Char)) {
                gflag |= G_CSH;
            } else if w.first() == Some(&('{' as Char))
                && (w.len() == 1 || (w.len() == 2 && w[1] == '}' as Char))
            {
                continue;
            }
            while i < w.len() && w[i] != 0 {
                let c = w[i];
                if c == '`' as Char {
                    gflag |= G_CSH;
                } else if c == '{' as Char {
                    gflag |= G_CSH;
                } else if isglob(c) {
                    gflag |= G_GLOB;
                } else if self.symlinks == SYM_EXPAND
                    && i + 1 < w.len()
                    && w[i] == '.' as Char
                    && w[i + 1] == '.' as Char
                    && (i + 2 >= w.len() || w[i + 2] == '/' as Char)
                    && (i == 0 || w[i - 1] == '/' as Char)
                {
                    gflag |= G_CSH;
                }
                i += 1;
            }
        }
        gflag
    }

    fn globtilde(&mut self, s: Str) -> Str {
        if s.get(1) == Some(&('~' as Char)) {
            return s;
        }
        let mut i = 1;
        while i < s.len() && s[i] != '/' as Char && s[i] != ':' as Char {
            i += 1;
        }
        let name: Str = s[1..i].to_vec();
        let home = self.gethdir(&name);
        let home = match home {
            None => {
                if self.adrof("nonomatch").is_some() {
                    return s;
                }
                if !name.is_empty() {
                    let n = c2bytes(&name);
                    self.stderror(ERR_UNKUSER, &[Arg::S(&n)]);
                } else {
                    self.stderror(ERR_NOHOME, &[]);
                }
            }
            Some(h) => h,
        };
        if eq(&home, "/") && s.get(i) == Some(&('/' as Char)) {
            s[i..].to_vec()
        } else {
            spl(&home, &s[i..])
        }
    }

    /// globequal: =N / =- directory stack references. Returns None on error,
    /// Some(same) if not applicable.
    pub fn globequal(&mut self, old: &Str) -> Option<Str> {
        let at = |k: usize| old.get(k).copied().unwrap_or(0);
        let dig: i32;
        let b: usize;
        if at(1) == '-' as Char && (at(2) == 0 || at(2) == '/' as Char) {
            let olddir = self.varval("owd");
            if !olddir.is_empty() && self.dirstack_len() == 1 {
                return Some(spl(&olddir, &old[2.min(old.len())..]));
            }
            dig = -1;
            b = 2;
        } else if is_digit(at(1)) {
            let mut d = (at(1) - '0' as Char) as i32;
            let mut k = 2;
            while is_digit(at(k)) {
                d = d * 10 + (at(k) - '0' as Char) as i32;
                k += 1;
            }
            if at(k) != 0 && at(k) != '/' as Char {
                return Some(old.clone());
            }
            dig = d;
            b = k;
        } else {
            return Some(old.clone());
        }
        let dir = self.getstakd(dig)?;
        Some(spl(&dir, &old[b.min(old.len())..]))
    }

    fn globexpand(&mut self, v: &[Str], noglob: bool) -> Vec<Str> {
        let mut vl: Vec<Str> = Vec::new();
        // Step 1: expand backquotes.
        for s in v {
            if s.contains(&('`' as Char)) {
                let e = self.dobackp(s, false);
                vl.extend(e);
            } else {
                vl.push(s.clone());
            }
        }
        if noglob {
            return vl;
        }
        // Step 2: expand braces
        vl = self.expbrace(vl);
        // Step 3: expand ~ =
        let mut i = 0;
        while i < vl.len() {
            let s = vl[i].clone();
            match s.first().copied() {
                Some(c) if c == '~' as Char => vl[i] = self.globtilde(s),
                Some(c) if c == '=' as Char => match self.globequal(&s) {
                    None => {
                        if self.adrof("nonomatch").is_none() {
                            self.stderror(ERR_DEEP, &[]);
                        }
                    }
                    Some(ns) => vl[i] = ns,
                },
                _ => {}
            }
            i += 1;
        }
        // Step 4: expand .. if symlinks==expand
        if self.symlinks == SYM_EXPAND {
            for w in vl.iter_mut() {
                *w = self.dnormalize(w, true);
            }
        }
        vl
    }

    pub fn expbrace(&mut self, v: Vec<Str>) -> Vec<Str> {
        let mut out: Vec<Str> = Vec::new();
        let mut stack: Vec<Str> = v.into_iter().rev().collect();
        // process in order; expanded words are themselves re-expanded
        while let Some(s) = stack.pop() {
            if s.first() == Some(&('{' as Char)) && (s.len() == 1 || (s.len() == 2 && s[1] == '}' as Char)) {
                out.push(s);
                continue;
            }
            if s.contains(&('{' as Char)) {
                match globbrace(&s) {
                    Err(c) => self.stderror(ERR_MISSING, &[Arg::C(c as i64)]),
                    Ok(bl) => {
                        if bl.len() == 1 {
                            stack.push(bl.into_iter().next().unwrap());
                            continue;
                        }
                        let mut it = bl.into_iter();
                        let first = it.next().unwrap();
                        // first is re-examined; the rest are inserted after
                        // and also examined later.
                        let rest: Vec<Str> = it.collect();
                        for r in rest.into_iter().rev() {
                            stack.push(r);
                        }
                        stack.push(first);
                        continue;
                    }
                }
            }
            out.push(s);
        }
        out
    }

    fn libglob(&mut self, vl: Vec<Str>) -> Option<Vec<Str>> {
        let mut gflgs = GLOB_QUOTE | GLOB_NOMAGIC | GLOB_ALTNOT;
        let nonomatch = self.adrof("nonomatch").is_some();
        if self.adrof("globdot").is_some() {
            gflgs |= GLOB_DOT;
        }
        if self.adrof("globstar").is_some() {
            gflgs |= GLOB_STAR;
        }
        if vl.is_empty() {
            return Some(vl);
        }
        if nonomatch {
            gflgs |= GLOB_NOCHECK;
        }
        let mut g = GlobT { pathv: Vec::new(), flags: 0, matchc: 0 };
        let mut magic = false;
        let mut matched = false;
        for w in &vl {
            let ptr = short2qstr(w);
            match do_glob(&ptr, gflgs, &mut g) {
                GLOB_ABEND => {
                    self.setname(&String::from_utf8_lossy(&ptr));
                    self.stderror(ERR_NAME | ERR_GLOB, &[]);
                }
                _ => {}
            }
            if g.flags & GLOB_MAGCHAR != 0 {
                matched |= g.matchc != 0;
                magic = true;
            }
            gflgs |= GLOB_APPEND;
        }
        if g.pathv.is_empty() || (magic && !matched && !nonomatch) {
            None
        } else {
            Some(g.pathv.iter().map(|p| bytes2c(p)).collect())
        }
    }

    pub fn globone(&mut self, s: &[Char], action: i32) -> Str {
        let noglob = self.adrof("noglob").is_some();
        let v = vec![s.to_vec()];
        let gflg = self.tglob(&v);
        if gflg == G_NONE {
            return strip_w(s.to_vec());
        }
        let vl: Option<Vec<Str>>;
        if gflg & G_CSH != 0 {
            let vo = self.globexpand(&v, noglob);
            if noglob || (gflg & G_GLOB) == 0 {
                vl = Some(vo);
            } else {
                vl = self.libglob(vo);
            }
        } else if noglob || (gflg & G_GLOB) == 0 {
            return strip_w(s.to_vec());
        } else {
            vl = self.libglob(v);
        }
        let vl = match vl {
            None => {
                self.setname(&c2s(s));
                self.stderror(ERR_NAME | ERR_NOMATCH, &[]);
            }
            Some(v) => v,
        };
        if vl.is_empty() {
            return Vec::new();
        }
        if vl.len() > 1 {
            return self.handleone(s, vl, action);
        }
        strip_w(vl.into_iter().next().unwrap())
    }

    fn handleone(&mut self, s: &[Char], vl: Vec<Str>, action: i32) -> Str {
        match action {
            G_ERROR => {
                self.setname(&c2s(s));
                self.stderror(ERR_NAME | ERR_AMBIG, &[]);
            }
            G_APPEND => {
                let mut out: Str = Vec::new();
                for (i, w) in vl.iter().enumerate() {
                    if i > 0 {
                        out.push(' ' as Char);
                    }
                    out.extend(w.iter().map(|&c| c & TRIM));
                }
                out
            }
            _ => strip_w(vl.into_iter().next().unwrap()),
        }
    }

    pub fn globall(&mut self, v: &[Str], gflg: i32) -> Option<Vec<Str>> {
        if v.is_empty() {
            return Some(Vec::new());
        }
        let noglob = self.adrof("noglob").is_some();
        let vo = if gflg & G_CSH != 0 { self.globexpand(v, noglob) } else { v.to_vec() };
        if !noglob && (gflg & G_GLOB) != 0 {
            self.libglob(vo)
        } else {
            let mut vo = vo;
            trim(&mut vo);
            Some(vo)
        }
    }

    pub fn glob_all_or_error(&mut self, v: &[Str]) -> Vec<Str> {
        let gflag = self.tglob(v);
        if gflag != 0 {
            match self.globall(v, gflag) {
                None => self.stderror(ERR_NAME | ERR_NOMATCH, &[]),
                Some(x) => x,
            }
        } else {
            let mut x = v.to_vec();
            trim(&mut x);
            x
        }
    }

    /// Command substitute cp. If literal, words are broken only at newlines.
    pub fn dobackp(&mut self, cp: &[Char], literal: bool) -> Vec<Str> {
        let mut word: Str = Vec::new();
        let mut bb: Vec<Str> = Vec::new();
        let mut i = 0usize;
        loop {
            let mut lp = i;
            while lp < cp.len() && cp[lp] != 0 && cp[lp] != '`' as Char {
                lp += 1;
            }
            word.extend_from_slice(&cp[i..lp]);
            if lp >= cp.len() || cp[lp] == 0 {
                break;
            }
            lp += 1;
            let mut rp = lp;
            let mut bad = false;
            while rp < cp.len() && cp[rp] != 0 && cp[rp] != '`' as Char {
                if cp[rp] == '\\' as Char {
                    rp += 1;
                    if rp >= cp.len() || cp[rp] == 0 {
                        bad = true;
                        break;
                    }
                }
                rp += 1;
            }
            if bad || rp >= cp.len() || cp[rp] == 0 {
                self.stderror(ERR_UNMATCHED, &[Arg::C('`' as i64)]);
            }
            let ep: Str = cp[lp..rp].to_vec();
            self.backeval(&mut bb, &mut word, ep, literal);
            i = rp + 1;
        }
        if !word.is_empty() {
            bb.push(std::mem::take(&mut word));
        }
        bb
    }

    fn backeval(&mut self, bb: &mut Vec<Str>, word: &mut Str, mut cp: Str, literal: bool) {
        let quoted = if !literal {
            let mut k = 0;
            while k < cp.len() && cp[k] & QUOTE != 0 {
                k += 1;
            }
            k >= cp.len()
        } else {
            true
        };
        let faket = Command {
            dtyp: NODE_COMMAND,
            dflg: F_BACKQ,
            dcom: vec![s2c("` ... `")],
            ..Default::default()
        };
        self.psavejob();
        let pvec = self.mypipe();
        let pid = self.pfork(&faket, -1);
        if pid == 0 {
            unsafe { libc::close(pvec[0]) };
            self.dmove(pvec[1], 1);
            let d = self.shdiag;
            self.dmove(d, 2);
            self.initdesc();
            self.closem();
            let csubst = self.adrof("csubstnonl").is_some();
            for c in cp.iter_mut() {
                *c &= TRIM;
                if csubst && (*c == '\n' as Char || *c == '\r' as Char) {
                    *c = ' ' as Char;
                }
            }
            self.arginp = Some((cp, 0));
            self.arginp_done = false;
            self.alvec = None;
            self.evalvec = None;
            self.alvecp = None;
            self.evalp = None;
            self.backq_child_loop();
            // not reached
        }
        unsafe { libc::close(pvec[1]) };
        // Read the output
        let fd = pvec[0];
        let mut reader = FdCharReader::new(fd);
        let mut hadnl = false;
        let mut c: Char = 0;
        'outer: loop {
            let mut cnt = 0;
            loop {
                let ch = match reader.peek_fill() {
                    false => break 'outer,
                    true => {
                        if hadnl {
                            break;
                        }
                        reader.next()
                    }
                };
                c = ch & TRIM;
                if c == 0 {
                    break;
                }
                if c == '\n' as Char {
                    hadnl = true;
                    continue;
                }
                if !quoted && (c == ' ' as Char || c == '\t' as Char) {
                    break;
                }
                cnt += 1;
                if c == '\\' as Char || quoted {
                    c |= QUOTE;
                }
                word.push(c);
            }
            if c != 0 && (cnt > 0 || literal) {
                bb.push(std::mem::take(word));
            }
            hadnl = false;
            if c == 0 {
                break;
            }
        }
        unsafe { libc::close(fd) };
        self.pwait();
        self.prestjob();
    }

    /// The command loop run inside the child of a backquote.
    fn backq_child_loop(&mut self) -> ! {
        loop {
            let r = self.catch_reset(|s| {
                s.justpr = 0;
                if s.haderr {
                    // unwind: in the child, errors are fatal
                    s.doneinp = false;
                    s.xexit(1);
                }
                s.seterr = None;
                s.lex(true);
                if s.seterr.is_some() {
                    s.stderror(ERR_OLD, &[]);
                }
                let mut w = s.paraml.clone();
                s.alias(&mut w);
                s.paraml = w.clone();
                let n = w.len();
                let mut t = s.syntax(&w, 0, n, 0);
                if let Some(tt) = t.as_mut() {
                    tt.dflg = F_BACKQ | F_NOFORK;
                }
                if s.seterr.is_some() {
                    s.stderror(ERR_OLD, &[]);
                }
                unsafe {
                    libc::signal(libc::SIGTSTP, libc::SIG_IGN);
                    libc::signal(libc::SIGTTIN, libc::SIG_IGN);
                    libc::signal(libc::SIGTTOU, libc::SIG_IGN);
                }
                s.execute(t.as_deref_mut(), -1, None, None, true);
            });
            if r.is_err() {
                if self.doneinp {
                    self.exitstat();
                }
                // Error in child: C unwinds out (haderr set) -> exit
                self.haderr = true;
                self.flush();
                self.xexit(1);
            }
        }
    }
}

/// Buffered wide-char reader on an fd (for backquote output).
pub struct FdCharReader {
    fd: i32,
    buf: Vec<Char>,
    pos: usize,
    partial: Vec<u8>,
    eof: bool,
}

impl FdCharReader {
    pub fn new(fd: i32) -> Self {
        FdCharReader { fd, buf: Vec::new(), pos: 0, partial: Vec::new(), eof: false }
    }
    /// Ensure at least one char is available. Returns false at EOF.
    pub fn peek_fill(&mut self) -> bool {
        while self.pos >= self.buf.len() {
            if self.eof {
                return false;
            }
            self.buf.clear();
            self.pos = 0;
            let mut b = [0u8; 4096];
            let r = unsafe { libc::read(self.fd, b.as_mut_ptr() as *mut libc::c_void, b.len()) };
            if r < 0 {
                if std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                self.eof = true;
                return false;
            }
            if r == 0 {
                self.eof = true;
                if !self.partial.is_empty() {
                    for &x in &self.partial {
                        self.buf.push(x as Char | INVALID_BYTE);
                    }
                    self.partial.clear();
                    continue;
                }
                return false;
            }
            let mut bytes = std::mem::take(&mut self.partial);
            bytes.extend_from_slice(&b[..r as usize]);
            let mut i = 0;
            while i < bytes.len() {
                let mut wc: libc::wchar_t = 0;
                let t = unsafe { crate::chars::mbtowc(&mut wc, bytes.as_ptr().add(i) as *const libc::c_char, bytes.len() - i) };
                if t < 0 {
                    unsafe { crate::chars::mbtowc(std::ptr::null_mut(), std::ptr::null(), 0) };
                    if bytes.len() - i < 4 && crate::shell::mb_cur_max() > 1 && bytes[i] >= 0xC0 {
                        break;
                    }
                    self.buf.push(bytes[i] as Char | INVALID_BYTE);
                    i += 1;
                } else if t == 0 {
                    self.buf.push(0);
                    i += 1;
                } else {
                    self.buf.push(wc as Char);
                    i += t as usize;
                }
            }
            self.partial = bytes[i..].to_vec();
        }
        true
    }
    pub fn next(&mut self) -> Char {
        let c = self.buf[self.pos];
        self.pos += 1;
        c
    }
}

/// globbrace: expand the first {} group in s.
fn globbrace(s: &[Char]) -> Result<Vec<Str>, char> {
    let lb = '{' as Char;
    let rb = '}' as Char;
    let lk = '[' as Char;
    let rk = ']' as Char;
    let mut p = 0;
    while p < s.len() && s[p] != lb {
        p += 1;
    }
    let prefix_len = p;
    p += 1;
    let mut i = 0;
    let mut pe = p;
    while pe < s.len() {
        if s[pe] == lk {
            pe += 1;
            while pe < s.len() && s[pe] != rk {
                pe += 1;
            }
            if pe >= s.len() {
                return Err(']');
            }
        } else if s[pe] == lb {
            i += 1;
        } else if s[pe] == rb {
            if i == 0 {
                break;
            }
            i -= 1;
        }
        pe += 1;
    }
    if i != 0 || pe >= s.len() {
        return Err('}');
    }
    let mut bb: Vec<Str> = Vec::new();
    let mut i = 0;
    let mut pl = p;
    let mut pm = p;
    while pm <= pe {
        let c = s[pm];
        if c == lk {
            pm += 1;
            while pm < s.len() && s[pm] != rk {
                pm += 1;
            }
            if pm >= s.len() {
                return Err(']');
            }
        } else if c == lb {
            i += 1;
        } else if c == rb || c == ',' as Char {
            if c == rb && i != 0 {
                i -= 1;
            } else if i != 0 && c == ',' as Char {
            } else {
                let mut g: Str = s[..prefix_len].to_vec();
                g.extend_from_slice(&s[pl..pm]);
                g.extend_from_slice(&s[pe + 1..]);
                bb.push(g);
                pl = pm + 1;
            }
        }
        pm += 1;
    }
    Ok(bb)
}

/// Gmatch / Gnmatch: csh pattern matching with braces and ^negation.
pub fn gnmatch(sh: &mut Shell, string: &[Char], pattern: &[Char], endstr: Option<&mut usize>) -> bool {
    let mut gpol = true;
    let mut pat = pattern;
    if pat.first() == Some(&('^' as Char)) {
        gpol = false;
        pat = &pat[1..];
    }
    let fblk = sh.expbrace(vec![pat.to_vec()]);
    let mut gres = false;
    match endstr {
        None => {
            for p in &fblk {
                let mut e = 0;
                if t_pmatch(sh, string, p, &mut e, true) == 2 {
                    gres = true;
                }
            }
        }
        Some(end) => {
            let mut endv = string.len();
            for p in &fblk {
                let mut e = 0;
                if t_pmatch(sh, string, p, &mut e, true) != 0 {
                    gres = true;
                    if endv > e {
                        endv = e;
                    }
                }
            }
            *end = endv;
        }
    }
    gres == gpol
}

pub fn gmatch_csh(sh: &mut Shell, string: &[Char], pattern: &[Char]) -> bool {
    gnmatch(sh, string, pattern, None)
}

/// t_pmatch: 2 exact match, 1 substring match, 0 no match.
pub fn t_pmatch(sh: &mut Shell, string: &[Char], pattern: &[Char], estr: &mut usize, cs: bool) -> i32 {
    t_pmatch_at(sh, string, 0, pattern, 0, estr, cs)
}

fn t_pmatch_at(sh: &mut Shell, s: &[Char], mut si: usize, pat: &[Char], mut pi: usize, estr: &mut usize, cs: bool) -> i32 {
    let sat = |k: usize| s.get(k).copied().unwrap_or(0) & TRIM;
    let pat_at = |k: usize| pat.get(k).copied().unwrap_or(0) & TRIM;
    loop {
        let string = si;
        let stringc = sat(si);
        si += 1;
        let patternc = pat_at(pi);
        pi += 1;
        match patternc {
            0 => {
                *estr = string;
                return if stringc == 0 { 2 } else { 1 };
            }
            x if x == '?' as Char => {
                if stringc == 0 {
                    return 0;
                }
            }
            x if x == '*' as Char => {
                if pat_at(pi) == 0 {
                    *estr = s.len();
                    return 2;
                }
                let mut pestr: Option<usize> = None;
                let mut st = string;
                loop {
                    match t_pmatch_at(sh, s, st, pat, pi, estr, cs) {
                        0 => {}
                        1 => pestr = Some(*estr),
                        _ => return 2,
                    }
                    let sc = sat(st);
                    st += 1;
                    if sc == 0 {
                        break;
                    }
                }
                if let Some(p) = pestr {
                    *estr = p;
                    return 1;
                }
                return 0;
            }
            x if x == '[' as Char => {
                let mut matched = false;
                let negate = pat_at(pi) == '^' as Char;
                if negate {
                    pi += 1;
                }
                let mut rangec;
                loop {
                    rangec = pat_at(pi);
                    pi += 1;
                    if rangec == 0 {
                        break;
                    }
                    if rangec == ']' as Char {
                        break;
                    }
                    if matched {
                        continue;
                    }
                    if pat_at(pi) == '-' as Char && pat_at(pi + 1) != ']' as Char {
                        pi += 1;
                        let rangec2 = pat_at(pi);
                        pi += 1;
                        matched = globcharcoll(stringc, rangec2, false) <= 0 && globcharcoll(rangec, stringc, false) <= 0;
                    } else {
                        matched = stringc == rangec;
                    }
                }
                if rangec == 0 {
                    sh.stderror(ERR_NAME | ERR_MISSING, &[Arg::C(']' as i64)]);
                }
                if !matched && stringc == 0 {
                    return 0;
                }
                if matched == negate {
                    return 0;
                }
            }
            _ => {
                if if cs { patternc != stringc } else { to_lower(patternc) != to_lower(stringc) } {
                    return 0;
                }
            }
        }
    }
}
