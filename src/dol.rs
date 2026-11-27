//! sh.dol.c: variable substitution and quoting.
use crate::chars::*;
use crate::errors::*;
use crate::lex::{domod, DODOL, TCSH_MODIFIERS};
use crate::parse::Command;
use crate::printf::Arg;
use crate::shell::*;

const DEOF: Char = CHAR_ERR;
const QUOTES: u16 = _QF | _QB | _ESC;

#[derive(Default)]
pub struct DolState {
    pub dpeekc: Char,
    pub dpeekrd: Char,
    /// current word being read by Dredc
    pub dcp: Option<(Str, usize)>,
    /// remaining input words
    pub dvp: Vec<Str>,
    pub dvpi: usize,
    pub dolp: Option<(Str, usize)>,
    pub dolnxt: Vec<Str>,
    pub dolnxti: usize,
    pub dolcnt: i32,
    pub dolmod: Str,
    pub dolmcnts: Vec<i32>,
    pub dolaflags: Vec<i32>,
    pub gflag: bool,
}

impl Shell {
    /// Fix up the $ expansions and quotations in the argument list.
    pub fn dfix(&mut self, t: &mut Command) {
        if self.noexec {
            return;
        }
        for w in &t.dcom {
            for &c in w {
                if c == 0 {
                    break;
                }
                if cmap(c, _DOL | QUOTES) {
                    let v = t.dcom.clone();
                    t.dcom = self.dfix2(&v);
                    return;
                }
            }
        }
    }

    /// $ substitute one word, for i/o redirection.
    pub fn dfix1(&mut self, cp: &[Char]) -> Str {
        if self.noexec {
            return Vec::new();
        }
        let v = vec![cp.to_vec()];
        let expanded = self.dfix2(&v);
        if expanded.len() != 1 {
            self.setname(&c2s(cp));
            self.stderror(ERR_NAME | ERR_AMBIG, &[]);
        }
        expanded.into_iter().next().unwrap()
    }

    pub fn dfix2(&mut self, v: &[Str]) -> Vec<Str> {
        self.dol.dvp = v.to_vec();
        self.dol.dvpi = 0;
        self.dol.dcp = Some((Vec::new(), 0));
        self.dol.dpeekc = 0;
        self.dol.dpeekrd = 0;
        self.dol.dolp = None;
        self.dol.dolcnt = 0;
        let mut bb: Vec<Str> = Vec::new();
        while self.dword(&mut bb) {}
        bb
    }

    #[inline]
    fn undgetc(&mut self, c: Char) {
        self.dol.dpeekc = c;
    }
    #[inline]
    fn undredc(&mut self, c: Char) {
        self.dol.dpeekrd = c;
    }

    fn dpack(&mut self, wbuf: &mut Str) -> bool {
        loop {
            let mut c = self.dgetc(DODOL);
            if c == '\\' as Char {
                c = self.dgetc(0);
                if c == DEOF {
                    self.undredc(c);
                    return true;
                }
                if c == '\n' as Char {
                    c = ' ' as Char;
                } else {
                    c |= QUOTE;
                }
            }
            if c == DEOF {
                self.undredc(c);
                return true;
            }
            if cmap(c, _SP | _NL | _QF | _QB) {
                self.undgetc(c);
                if cmap(c, QUOTES) {
                    return false;
                }
                return true;
            }
            wbuf.push(c);
        }
    }

    fn dword(&mut self, bb: &mut Vec<Str>) -> bool {
        let mut wbuf: Str = Vec::new();
        let mut sofar = false;
        loop {
            let mut c = self.dgetc(DODOL);
            match c {
                DEOF => {
                    if !sofar {
                        return false;
                    }
                    self.undredc(c);
                    break;
                }
                x if x == '\n' as Char => break,
                x if x == ' ' as Char || x == '\t' as Char => continue,
                x if x == '`' as Char || x == '\'' as Char || x == '"' as Char => {
                    if c == '`' as Char {
                        wbuf.push(c);
                    }
                    let c1 = c;
                    let dolflg = if c1 == '"' as Char { DODOL } else { 0 };
                    loop {
                        c = self.dgetc(dolflg);
                        if c == c1 {
                            break;
                        }
                        if c == '\n' as Char || c == DEOF {
                            self.stderror(ERR_UNMATCHED, &[Arg::C(c1 as i64)]);
                        }
                        if (c & (QUOTE | TRIM)) == ('\n' as Char | QUOTE) {
                            if let Some(&l) = wbuf.last() {
                                if l & TRIM == '\\' as Char {
                                    wbuf.pop();
                                }
                            }
                        }
                        match c1 as u8 {
                            b'"' => wbuf.push(if c == '`' as Char { '`' as Char } else { c | QUOTE }),
                            b'\'' => wbuf.push(c | QUOTE),
                            b'`' => wbuf.push(c),
                            _ => {}
                        }
                    }
                    if c1 == '`' as Char {
                        wbuf.push('`' as Char);
                    }
                    sofar = true;
                    if self.dpack(&mut wbuf) {
                        break;
                    }
                    continue;
                }
                x if x == '\\' as Char => {
                    c = self.dgetc(0);
                    if c == '\n' as Char || c == DEOF {
                        continue;
                    }
                    c |= QUOTE;
                }
                _ => {}
            }
            self.undgetc(c);
            sofar = true;
            if self.dpack(&mut wbuf) {
                break;
            }
        }
        bb.push(wbuf);
        true
    }

    fn dgetc(&mut self, flag: i32) -> Char {
        loop {
            let mut c = self.dol.dpeekc;
            if c != 0 {
                self.dol.dpeekc = 0;
                return c;
            }
            if self.lap < self.labuf.len() {
                c = self.labuf[self.lap] & (QUOTE | TRIM);
                self.lap += 1;
                if cmap(c, QUOTES) {
                    return c | QUOTE;
                }
                return c;
            }
            if let Some((w, i)) = self.dol.dolp.as_mut() {
                if *i < w.len() && w[*i] != 0 {
                    c = w[*i] & (QUOTE | TRIM);
                    *i += 1;
                    if cmap(c, QUOTES) {
                        return c | QUOTE;
                    }
                    return c;
                }
                if self.dol.dolcnt > 0 {
                    let nw = self.dol.dolnxt.get(self.dol.dolnxti).cloned().unwrap_or_default();
                    self.dol.dolnxti += 1;
                    self.set_dolp(nw);
                    self.dol.dolcnt -= 1;
                    return ' ' as Char;
                }
                self.dol.dolp = None;
            }
            if self.dol.dolcnt > 0 {
                let nw = self.dol.dolnxt.get(self.dol.dolnxti).cloned().unwrap_or_default();
                self.dol.dolnxti += 1;
                self.set_dolp(nw);
                self.dol.dolcnt -= 1;
                continue;
            }
            c = self.dredc();
            if c == '$' as Char && flag != 0 {
                self.dgetdol();
                continue;
            }
            return c;
        }
    }

    fn dolerror(&mut self, s: &[Char]) -> ! {
        self.setname(&c2s(s));
        self.stderror(ERR_NAME | ERR_RANGE, &[]);
    }

    fn dgetdol(&mut self) {
        let mut name: Str = Vec::new();
        let mut vp: Option<Vec<Str>> = None;
        let mut vname: Str = Vec::new();
        let mut subscr: i32 = 0;
        let mut lwb: i32 = 1;
        let mut upb: i32;
        let mut dimen = false;
        let mut bitset = false;
        let mut length = false;
        self.dol.dolmod.clear();
        self.dol.dolmcnts.clear();
        self.dol.dolaflags.clear();
        let mut c = self.dgetc(0);
        let sc = c;
        if c == DEOF {
            self.stderror(ERR_SYNTAX, &[]);
        }
        if c & TRIM == '\'' as Char {
            loop {
                c = self.dgetc(0);
                if c & TRIM == '\'' as Char {
                    break;
                }
                if c & TRIM == '\\' as Char {
                    name.push(c);
                    c = self.dgetc(0);
                }
                if c == '\n' as Char || c == DEOF {
                    self.stderror(ERR_MISSING, &[Arg::C('\'' as i64)]);
                }
                name.push(c);
            }
            let mut expanded: Str = Vec::new();
            let mut i = 0;
            while i < name.len() {
                let mut ch = name[i];
                if ch == '\\' as Char {
                    let (r, ni) = parseescape(&name, i, true, self);
                    i = ni;
                    ch = if r == CHAR_ERR { '\\' as Char } else { r };
                }
                expanded.push(ch | QUOTE);
                i += 1;
            }
            self.addla(&expanded);
            return;
        }
        if c == '{' as Char {
            c = self.dgetc(0);
        }
        if c & TRIM == '#' as Char {
            dimen = true;
            c = self.dgetc(0);
        } else if c == '?' as Char {
            bitset = true;
            c = self.dgetc(0);
        } else if c == '%' as Char {
            length = true;
            c = self.dgetc(0);
        }
        // `goto` targets
        enum Next {
            Normal,
            Eatbrac,
            Eatmod,
        }
        let mut next = Next::Normal;
        match c {
            x if x == '!' as Char => {
                if dimen || bitset || length {
                    self.stderror(ERR_SYNTAX, &[]);
                }
                if self.backpid != 0 {
                    let s = s2c(&self.backpid.to_string());
                    self.set_dolp(s);
                }
                next = Next::Eatbrac;
            }
            x if x == '$' as Char => {
                if dimen || bitset || length {
                    self.stderror(ERR_SYNTAX, &[]);
                }
                let d = self.doldol.clone();
                self.set_dolp(d);
                next = Next::Eatbrac;
            }
            x if x == ('<' as Char | QUOTE) => {
                if bitset {
                    let mut chrs: libc::c_int = 0;
                    if unsafe { libc::ioctl(self.oldstd, libc::FIONREAD, &mut chrs) } == -1 {
                        chrs = 0;
                    }
                    let s = s2c(&chrs.to_string());
                    self.set_dolp(s);
                } else {
                    if dimen {
                        self.stderror(ERR_NOTALLOWED, &[Arg::S(b"$#<")]);
                    }
                    if length {
                        self.stderror(ERR_NOTALLOWED, &[Arg::S(b"$%<")]);
                    }
                    let line = self.read_dollar_lt();
                    self.fix_dol_mod();
                    self.set_dolp(line);
                }
                next = Next::Eatbrac;
            }
            x if x == '*' as Char => {
                vname = s2c("argv");
                vp = self.adrof("argv");
                subscr = -1;
            }
            x if x == DEOF || x == '\n' as Char => {
                let np = if dimen { Some("argv") } else if bitset { Some("status") } else { None };
                match np {
                    Some(n) => {
                        bitset = false;
                        vname = s2c(n);
                        vp = self.adrof(n);
                        subscr = -1;
                        self.undredc(c);
                    }
                    None => self.stderror(ERR_SYNTAX, &[]),
                }
            }
            _ => {
                if is_digit(c) {
                    if dimen {
                        self.stderror(ERR_NOTALLOWED, &[Arg::S(b"$#<num>")]);
                    }
                    subscr = 0;
                    loop {
                        subscr = subscr.wrapping_mul(10).wrapping_add((c - '0' as Char) as i32);
                        c = self.dgetc(0);
                        if !(c != DEOF && is_digit(c)) {
                            break;
                        }
                    }
                    self.undredc(c);
                    if subscr < 0 {
                        self.stderror(ERR_RANGE, &[]);
                    }
                    if subscr == 0 {
                        if bitset {
                            self.dol.dolp = Some((s2c(if self.dolzero { "1" } else { "0" }), 0));
                        } else {
                            let ff = match self.ffile.clone() {
                                None => self.stderror(ERR_DOLZERO, &[]),
                                Some(f) => f,
                            };
                            if length {
                                let s = s2c(&ff.len().to_string());
                                self.addla(&s);
                            } else {
                                self.fix_dol_mod();
                                self.set_dolp(ff);
                            }
                        }
                        next = Next::Eatbrac;
                    } else {
                        vname = s2c("argv");
                        vp = self.adrof("argv");
                        if vp.is_none() {
                            vp = Some(Vec::new());
                            next = Next::Eatmod;
                        }
                    }
                } else {
                    if c == DEOF || !alnum(c) {
                        let np = if dimen { Some("argv") } else if bitset { Some("status") } else { None };
                        match np {
                            Some(n) => {
                                bitset = false;
                                vname = s2c(n);
                                vp = self.adrof(n);
                                subscr = -1;
                                self.undredc(c);
                            }
                            None => self.stderror(ERR_VARALNUM, &[]),
                        }
                    } else {
                        loop {
                            name.push(c);
                            c = self.dgetc(0);
                            if c == DEOF || !alnum(c) {
                                break;
                            }
                        }
                        self.undredc(c);
                        vname = name.clone();
                        vp = self.adrof_c(&name);
                    }
                }
            }
        }
        if let Next::Normal = next {
            if bitset {
                let ok = vp.is_some() || std::env::var_os(c2s(&vname)).is_some();
                self.dol.dolp = Some((s2c(if ok { "1" } else { "0" }), 0));
                next = Next::Eatbrac;
            } else if vp.is_none() {
                let ev = std::env::var_os(c2s(&vname));
                match ev {
                    Some(v) => {
                        use std::os::unix::ffi::OsStrExt;
                        let np = bytes2c(v.as_bytes());
                        self.fix_dol_mod();
                        if length {
                            let s = s2c(&np.len().to_string());
                            self.addla(&s);
                        } else {
                            self.set_dolp(np);
                        }
                        next = Next::Eatbrac;
                    }
                    None => self.udvar(&vname),
                }
            }
        }
        if let Next::Normal = next {
            let vec = vp.clone().unwrap();
            c = self.dgetc(0);
            upb = vec.len() as i32;
            if !dimen && subscr == 0 && c == '[' as Char {
                let mut nm: Str = Vec::new();
                loop {
                    c = self.dgetc(DODOL);
                    if c == ']' as Char {
                        break;
                    }
                    if c == '\n' as Char || c == DEOF {
                        self.stderror(ERR_INCBR, &[]);
                    }
                    nm.push(c);
                }
                if self.dol.dolp.is_some() || self.dol.dolcnt != 0 {
                    self.stderror(ERR_EXPORD, &[]);
                }
                if nm.is_empty() {
                    self.stderror(ERR_SYNTAX, &[]);
                }
                let mut np = 0usize;
                let at = |k: usize| nm.get(k).copied().unwrap_or(0);
                let mut star_tail = false;
                if is_digit(at(np)) {
                    let mut i: i32 = 0;
                    while is_digit(at(np)) {
                        i = i.wrapping_mul(10).wrapping_add((at(np) - '0' as Char) as i32);
                        np += 1;
                    }
                    if i < 0 || (i > upb && !any("-*", at(np))) {
                        self.dolerror(&vname);
                    }
                    lwb = i;
                    if at(np) == 0 {
                        upb = lwb;
                        star_tail = true;
                    }
                }
                if star_tail || at(np) == '*' as Char {
                    if !star_tail {
                        np += 1;
                    }
                } else if at(np) != '-' as Char {
                    self.stderror(ERR_MISSING, &[Arg::C('-' as i64)]);
                } else {
                    let mut i = upb;
                    np += 1;
                    if is_digit(at(np)) {
                        i = 0;
                        while is_digit(at(np)) {
                            i = i.wrapping_mul(10).wrapping_add((at(np) - '0' as Char) as i32);
                            np += 1;
                        }
                        if i < 0 || i > upb {
                            self.dolerror(&vname);
                        }
                    }
                    if i < lwb {
                        upb = lwb - 1;
                    } else {
                        upb = i;
                    }
                }
                if lwb == 0 {
                    if upb != 0 {
                        self.dolerror(&vname);
                    }
                    upb = -1;
                }
                if at(np) != 0 {
                    self.stderror(ERR_SYNTAX, &[]);
                }
            } else {
                if subscr > 0 {
                    if subscr > upb {
                        lwb = 1;
                        upb = 0;
                    } else {
                        lwb = subscr;
                        upb = subscr;
                    }
                }
                self.undredc(c);
            }
            if dimen {
                if sc == '{' as Char {
                    c = self.dredc();
                    if c != '}' as Char {
                        self.stderror(ERR_MISSING, &[Arg::C('}' as i64)]);
                    }
                    self.undredc(c);
                }
                let s = s2c(&(upb - lwb + 1).to_string());
                self.addla(&s);
            } else if length {
                let mut l = 0usize;
                let mut i = lwb - 1;
                while i < upb {
                    l += vec.get(i as usize).map(|w| w.len()).unwrap_or(0);
                    i += 1;
                }
                let s = s2c(&l.to_string());
                self.addla(&s);
            } else {
                next = Next::Eatmod;
            }
            if let Next::Eatmod = next {
                // fallthrough to eatmod below
            } else {
                next = Next::Eatbrac;
            }
            if let Next::Eatmod = next {
                self.fix_dol_mod();
                let start = (lwb - 1).max(0) as usize;
                self.dol.dolnxt = vec;
                self.dol.dolnxti = start;
                self.dol.dolcnt = upb - lwb + 1;
            }
        } else if let Next::Eatmod = next {
            self.fix_dol_mod();
            self.dol.dolnxt = Vec::new();
            self.dol.dolnxti = 0;
            self.dol.dolcnt = upb_zero(lwb, 0);
        }
        // eatbrac:
        if sc == '{' as Char {
            c = self.dredc();
            if c != '}' as Char {
                self.stderror(ERR_MISSING, &[Arg::C('}' as i64)]);
            }
        }
    }

    fn read_dollar_lt(&mut self) -> Str {
        let mut wbuf: Vec<u8> = Vec::new();
        self.flush();
        loop {
            let mut b = [0u8; 1];
            let r = self.force_read(self.oldstd, &mut b);
            if r != 1 {
                break;
            }
            if b[0] == b'\n' {
                break;
            }
            wbuf.push(b[0]);
        }
        bytes2c(&wbuf)
    }

    fn fix_dol_mod(&mut self) {
        let mut c = self.dgetc(0);
        if c == ':' as Char {
            loop {
                self.dol.dolmcnts.push(1);
                self.dol.dolaflags.push(0);
                let n = self.dol.dolmcnts.len() - 1;
                c = self.dgetc(0);
                if c == 'g' as Char || c == 'a' as Char {
                    if c == 'g' as Char {
                        self.dol.dolmcnts[n] = i32::MAX;
                    } else {
                        self.dol.dolaflags[n] = 1;
                    }
                    c = self.dgetc(0);
                }
                if (c == 'g' as Char && self.dol.dolmcnts[n] != i32::MAX)
                    || (c == 'a' as Char && self.dol.dolaflags[n] == 0)
                {
                    if c == 'g' as Char {
                        self.dol.dolmcnts[n] = i32::MAX;
                    } else {
                        self.dol.dolaflags[n] = 1;
                    }
                    c = self.dgetc(0);
                }
                if c == 's' as Char {
                    let mut delimcnt = 2;
                    let mut esc = false;
                    let delim = self.dgetc(0);
                    self.dol.dolmod.push(c);
                    self.dol.dolmod.push(delim);
                    if delim == DEOF || delim == 0 || letter(delim) || is_digit(delim) || any(" \t\n", delim) {
                        self.seterror(ERR_BADSUBST, &[]);
                        break;
                    }
                    loop {
                        c = self.dgetc(0);
                        if c == DEOF {
                            break;
                        }
                        if !esc && c == '\\' as Char {
                            esc = true;
                            continue;
                        }
                        self.dol.dolmod.push(c);
                        if !esc && c == delim {
                            delimcnt -= 1;
                        }
                        if delimcnt == 0 {
                            break;
                        }
                        esc = false;
                    }
                    if delimcnt != 0 {
                        self.seterror(ERR_BADSUBST, &[]);
                        break;
                    }
                } else {
                    if !any(TCSH_MODIFIERS, c) {
                        self.stderror(ERR_BADMOD, &[Arg::C(c as i64)]);
                    }
                    self.dol.dolmod.push(c);
                    if c == 'q' as Char {
                        self.dol.dolmcnts[n] = i32::MAX;
                    }
                }
                c = self.dgetc(0);
                if c != ':' as Char {
                    break;
                }
            }
            self.undredc(c);
        } else {
            self.undredc(c);
        }
    }

    fn set_dolp(&mut self, cp: Str) {
        if self.dol.dolmod.is_empty() || self.dol.dolmcnts.iter().all(|&x| x == 0) {
            self.dol.dolp = Some((cp, 0));
            return;
        }
        let mut cp = cp;
        let dolmod = self.dol.dolmod.clone();
        let mut i = 0usize;
        let mut nth = 0usize;
        while i < dolmod.len() {
            let mut didmod = false;
            if dolmod[i] == 's' as Char {
                i += 1;
                let delim = dolmod.get(i).copied().unwrap_or(0);
                if delim == 0 || letter(delim) || is_digit(delim) || any(" \t\n", delim) {
                    self.seterror(ERR_BADSUBST, &[]);
                    break;
                }
                i += 1;
                let ls = i;
                while i < dolmod.len() && dolmod[i] != delim {
                    i += 1;
                }
                let lhsub: Str = stripped(&dolmod[ls..i.min(dolmod.len())]);
                i += 1;
                let rs = i;
                while i < dolmod.len() && dolmod[i] != delim {
                    i += 1;
                }
                let rhsub: Str = stripped(&dolmod[rs.min(dolmod.len())..i.min(dolmod.len())]);
                if self.dol.dolmcnts.get(nth).copied().unwrap_or(0) != 0 {
                    strip(&mut cp);
                    let mut last_match = 0usize;
                    loop {
                        let found = find_sub(&cp, last_match, &lhsub);
                        match found {
                            Some(diff) => {
                                let mut np: Str = cp[..diff].to_vec();
                                np.extend_from_slice(&rhsub);
                                np.extend_from_slice(&cp[diff + lhsub.len()..]);
                                last_match = diff + rhsub.len();
                                let len = np.len();
                                cp = np;
                                didmod = true;
                                if diff >= len {
                                    break;
                                }
                            }
                            None => break,
                        }
                        if self.dol.dolaflags.get(nth).copied().unwrap_or(0) == 0 {
                            break;
                        }
                    }
                }
            } else if self.dol.dolmcnts.get(nth).copied().unwrap_or(0) != 0 {
                loop {
                    match domod(&cp, dolmod[i]) {
                        Some(dp) => {
                            didmod = true;
                            if cp == dp {
                                cp = dp;
                                break;
                            }
                            cp = dp;
                        }
                        None => break,
                    }
                    if self.dol.dolaflags.get(nth).copied().unwrap_or(0) == 0 {
                        break;
                    }
                }
            }
            if didmod && self.dol.dolmcnts.get(nth).copied().unwrap_or(0) != i32::MAX {
                if let Some(x) = self.dol.dolmcnts.get_mut(nth) {
                    *x -= 1;
                }
            }
            nth += 1;
            i += 1;
        }
        self.addla(&cp);
        self.dol.dolp = Some((Vec::new(), 0));
        if self.seterr.is_some() {
            self.stderror(ERR_OLD, &[]);
        }
    }

    fn dredc(&mut self) -> Char {
        let c = self.dol.dpeekrd;
        if c != 0 {
            self.dol.dpeekrd = 0;
            return c;
        }
        if let Some((w, i)) = self.dol.dcp.as_mut() {
            if *i < w.len() && w[*i] != 0 {
                let ch = w[*i];
                *i += 1;
                return ch & (QUOTE | TRIM);
            }
        }
        if self.dol.dvpi >= self.dol.dvp.len() {
            self.dol.dcp = None;
            return DEOF;
        }
        let w = self.dol.dvp[self.dol.dvpi].clone();
        self.dol.dvpi += 1;
        self.dol.dcp = Some((w, 0));
        ' ' as Char
    }

    /// Form a shell temporary file (in unit 0) from the words of the shell
    /// input up to EOF or a line the same as "term".
    pub fn heredoc(&mut self, term: &[Char]) {
        let tmpdir = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".to_string());
        let mut tmpl = format!("{}/sh.XXXXXX", tmpdir).into_bytes();
        tmpl.push(0);
        unsafe { libc::close(0) };
        let fd = unsafe { libc::mkstemp(tmpl.as_mut_ptr() as *mut libc::c_char) };
        tmpl.pop();
        let tmps = String::from_utf8_lossy(&tmpl).into_owned();
        if fd == -1 {
            let e = std::io::Error::last_os_error();
            self.stderror(ERR_SYSTEM, &[Arg::S(tmps.as_bytes()), Arg::S(strerror_of(&e).as_bytes())]);
        }
        if fd != 0 {
            unsafe {
                libc::dup2(fd, 0);
                libc::close(fd);
            }
        }
        unsafe {
            let c = std::ffi::CString::new(tmps.clone()).unwrap();
            libc::unlink(c.as_ptr());
        }
        let mut tv = vec![stripped(term)];
        let quoted = tv[0].iter().any(|&c| cmap(c, QUOTES));
        let term: Str = std::mem::take(&mut tv[0]);
        let term = stripped(&term);
        let mut obuf: Vec<u8> = Vec::new();
        self.inheredoc = true;
        let r = self.catch_reset(|s| {
            loop {
                let mut lbuf: Str = Vec::new();
                let mut c;
                loop {
                    c = s.readc(true);
                    if c == CHAR_ERR || c == '\n' as Char {
                        break;
                    }
                    let t = c & TRIM;
                    if t != 0 {
                        lbuf.push(t);
                    }
                }
                if c == CHAR_ERR && !lbuf.is_empty() {
                    c = '\n' as Char;
                }
                if c == CHAR_ERR || lbuf == term {
                    break;
                }
                if quoted || s.noexec {
                    lbuf.push('\n' as Char);
                    obuf.extend_from_slice(&c2bytes(&lbuf));
                    continue;
                }
                s.dol.dcp = Some((lbuf, 0));
                s.dol.dvp = Vec::new();
                s.dol.dvpi = 0;
                s.dol.dpeekc = 0;
                s.dol.dpeekrd = 0;
                let mut mbuf: Str = Vec::new();
                loop {
                    let mut c = s.dgetc(DODOL);
                    if c == DEOF {
                        break;
                    }
                    c &= TRIM;
                    if c == 0 {
                        continue;
                    }
                    if c == '\\' as Char {
                        c = s.dgetc(0);
                        if !any("$\\`", c) {
                            s.undgetc(c | QUOTE);
                            c = '\\' as Char;
                        } else {
                            c |= QUOTE;
                        }
                    }
                    mbuf.push(c);
                }
                let words: Vec<Str> = if mbuf.contains(&('`' as Char)) {
                    s.dobackp(&mbuf, true)
                } else {
                    vec![mbuf]
                };
                for w in &words {
                    let tw: Str = w.iter().map(|&c| c & TRIM).collect();
                    let mut b = Vec::new();
                    for &ch in &tw {
                        one_wctomb(&mut b, ch);
                    }
                    obuf.extend_from_slice(&b);
                    obuf.push(b'\n');
                }
            }
        });
        self.inheredoc = false;
        if let Err(e) = r {
            std::panic::resume_unwind(e);
        }
        unsafe {
            libc::write(0, obuf.as_ptr() as *const libc::c_void, obuf.len());
            libc::lseek(0, 0, libc::SEEK_SET);
        }
    }
}

fn upb_zero(_lwb: i32, _x: i32) -> i32 {
    // $n with no argv: lwb = 1, upb = 0 -> count 0
    0
}

fn find_sub(s: &[Char], from: usize, pat: &[Char]) -> Option<usize> {
    if from > s.len() {
        return None;
    }
    if pat.is_empty() {
        return Some(from);
    }
    (from..=s.len().saturating_sub(pat.len())).find(|&i| s[i..].starts_with(pat))
}

/// parseescape: parse a backslash escape starting at s[i]. Returns the
/// character (or CHAR_ERR / CHAR_EOF) and the index of the last consumed char.
pub fn parseescape(s: &[Char], i: usize, e: bool, sh: &mut Shell) -> (Char, usize) {
    let at = |k: usize| s.get(k).copied().unwrap_or(0) & CHAR;
    let mut p = i;
    if at(p + 1) == 0 {
        if e {
            sh.xprintf("Something must follow: %c\n", &[Arg::C(at(p) as i64)]);
        }
        return (CHAR_ERR, p);
    }
    let c: Char;
    if at(p) == '\\' as Char {
        p += 1;
        match char::from_u32(at(p)).unwrap_or('\0') {
            'a' => c = 0o7,
            'b' => c = 0o10,
            'c' => {
                p += 1;
                if at(p) == '\\' as Char {
                    p += 1;
                    if at(p) != '\\' as Char {
                        if e {
                            sh.xprintf("Invalid escape sequence: %s%c\n", &[Arg::S(b"\\c\\"), Arg::C(at(p) as i64)]);
                        }
                        return (CHAR_ERR, p);
                    }
                    c = at(p) & 0o237;
                } else if okcontrol(at(p)) {
                    c = handlecontrol(at(p));
                } else {
                    if e {
                        sh.xprintf("Invalid escape sequence: %s%c\n", &[Arg::S(b"\\c\\"), Arg::C(at(p) as i64)]);
                        return (CHAR_ERR, p);
                    }
                    return (crate::shell::CHAR_EOF, p - 1);
                }
            }
            'e' => c = 0o33,
            'f' => c = 0o14,
            'n' => c = 0o12,
            'r' => c = 0o15,
            't' => c = 0o11,
            'v' => c = 0o13,
            '\\' => c = '\\' as Char,
            'x' => {
                p += 1;
                if at(p) == '{' as Char && is_xdigit(at(p + 1)) {
                    let q = p - 2;
                    p += 1;
                    let (r, np) = parse_hex_range(s, p, 8);
                    p = np;
                    if at(p + 1) != '}' as Char {
                        if e {
                            sh.xprintf("%s", &[Arg::S(b"Missing closing brace")]);
                        }
                        p = q;
                        c = '\\' as Char;
                    } else {
                        p += 1;
                        c = r;
                    }
                } else if is_xdigit(at(p)) {
                    let (r, np) = parse_hex_range(s, p, 2);
                    p = np;
                    c = r;
                } else {
                    c = '\\' as Char;
                    p -= 2;
                }
            }
            'u' | 'U' => {
                let limit = if at(p) == 'u' as Char { 4 } else { 8 };
                p += 1;
                if is_xdigit(at(p)) {
                    let (r, np) = parse_hex_range(s, p, limit);
                    p = np;
                    c = r;
                } else {
                    c = '\\' as Char;
                    p -= 2;
                }
            }
            '0'..='7' => {
                let mut val: u32 = 0;
                let mut cnt = 0;
                while cnt < 3 {
                    let ch = at(p);
                    p += 1;
                    if !(('0' as Char)..=('7' as Char)).contains(&ch) {
                        p -= 1;
                        break;
                    }
                    val = (val << 3) | (ch - '0' as Char);
                    cnt += 1;
                }
                if val & !0xff != 0 {
                    if e {
                        sh.xprintf("%s", &[Arg::S(b"Octal constant does not fit in a char.\n")]);
                    }
                    return (CHAR_ERR, p);
                }
                c = val;
                p -= 1;
            }
            _ => {
                if !e {
                    p -= 1;
                }
                c = s.get(p).copied().unwrap_or(0);
            }
        }
    } else if at(p) == '^' as Char && okcontrol(at(p + 1)) {
        p += 1;
        c = handlecontrol(at(p));
    } else {
        c = at(p);
    }
    (c, p)
}

fn parse_hex_range(s: &[Char], mut p: usize, l: usize) -> (Char, usize) {
    let mut r: Char = 0;
    let mut ui = 0;
    loop {
        let c = s.get(p).copied().unwrap_or(0) & CHAR;
        if c == 0 || ui >= l || !is_xdigit(c) {
            break;
        }
        let x = if is_digit(c) {
            '0' as Char
        } else if is_upper(c) {
            'A' as Char - 10
        } else {
            'a' as Char - 10
        };
        r = (r << 4) | (c - x);
        p += 1;
        ui += 1;
    }
    (r, p - 1)
}

pub fn okcontrol(c: Char) -> bool {
    c != 0 && ((c < 0x80 && (c as u8).is_ascii_alphabetic()) || any("@^_?\\|[{]}", c))
}

pub fn handlecontrol(c: Char) -> Char {
    if c == '?' as Char {
        0o177
    } else {
        c & 0o237
    }
}
