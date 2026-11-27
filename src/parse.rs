//! sh.parse.c: alias expansion and the (rudimentary) parser.
use crate::chars::*;
use crate::errors::*;
use crate::shell::*;
use std::rc::Rc;

pub const NODE_COMMAND: u8 = 1;
pub const NODE_PAREN: u8 = 2;
pub const NODE_PIPE: u8 = 3;
pub const NODE_LIST: u8 = 4;
pub const NODE_OR: u8 = 5;
pub const NODE_AND: u8 = 6;

pub const F_AMPERSAND: u64 = 1 << 0;
pub const F_APPEND: u64 = 1 << 1;
pub const F_PIPEIN: u64 = 1 << 2;
pub const F_PIPEOUT: u64 = 1 << 3;
pub const F_NOFORK: u64 = 1 << 4;
pub const F_NOINTERRUPT: u64 = 1 << 5;
pub const F_STDERR: u64 = 1 << 7;
pub const F_OVERWRITE: u64 = 1 << 8;
pub const F_READ: u64 = 1 << 9;
pub const F_REPEAT: u64 = 1 << 10;
pub const F_NICE: u64 = 1 << 11;
pub const F_NOHUP: u64 = 1 << 12;
pub const F_TIME: u64 = 1 << 13;
pub const F_BACKQ: u64 = 1 << 14;
pub const F_HUP: u64 = 1 << 15;
pub const F_FORK: u64 = 1 << 17;
pub const F_REDIR: u64 = 1 << 18;
pub const F_SAVE: u64 = F_NICE | F_TIME | F_NOHUP | F_HUP;

const P_HERE: i32 = 1;
const P_IN: i32 = 2;
const P_OUT: i32 = 4;
const P_DIAG: i32 = 8;

const ALEFT: i32 = 51;
const HLEFT: i32 = 11;

#[derive(Clone, Debug, Default)]
pub struct Command {
    pub dtyp: u8,
    pub nice: i32,
    pub dflg: u64,
    pub dlef: Option<Str>,
    pub drit: Option<Str>,
    pub dcar: Option<Box<Command>>,
    pub dcdr: Option<Box<Command>>,
    pub dcom: Vec<Str>,
    pub dspr: Option<Box<Command>>,
}

#[inline]
fn w0(w: &[Str], i: usize) -> Char {
    w.get(i).and_then(|x| x.first().copied()).unwrap_or(0)
}
#[inline]
fn w1(w: &[Str], i: usize) -> Char {
    w.get(i).and_then(|x| x.get(1).copied()).unwrap_or(0)
}
#[inline]
fn weq(w: &[Str], i: usize, s: &str) -> bool {
    w.get(i).map(|x| eq(x, s)).unwrap_or(false)
}

/// Keyword lookup (srchx) for the parser.
pub fn srchx(w: &[Char]) -> Option<i32> {
    crate::func::srchx(w)
}

impl Shell {
    /// Perform aliasing on the word list `lexp`.
    pub fn alias(&mut self, lexp: &mut Vec<Str>) {
        let saved = std::mem::replace(&mut self.alist, std::mem::take(lexp));
        let r = self.catch_reset(|s| s.alias1());
        *lexp = std::mem::replace(&mut self.alist, saved);
        if let Err(e) = r {
            std::panic::resume_unwind(e);
        }
    }

    fn alias1(&mut self) {
        let mut aleft = ALEFT;
        self.hleft = HLEFT;
        loop {
            aleft -= 1;
            if aleft == 0 {
                self.stderror(ERR_ALIASLOOP, &[]);
            }
            let n = self.alist.len();
            if !self.asyntax(0, n) {
                break;
            }
        }
    }

    fn asyntax(&mut self, mut p1: usize, p2: usize) -> bool {
        while p1 != p2 {
            if !any(";&\n", w0(&self.alist, p1)) {
                return self.asyn0(p1, p2);
            }
            p1 += 1;
        }
        false
    }

    fn asyn0(&mut self, p1: usize, p2: usize) -> bool {
        let mut l = 0;
        let mut p = p1;
        while p != p2 {
            let c = w0(&self.alist, p);
            match c as u8 {
                b'(' if c < 0x80 => l += 1,
                b')' if c < 0x80 => {
                    l -= 1;
                    if l < 0 {
                        self.stderror(ERR_TOOMANYRP, &[]);
                    }
                }
                b'>' if c < 0x80 => {
                    if p + 1 != p2 && weq(&self.alist, p + 1, "&") {
                        p += 1;
                    }
                }
                b'&' | b'|' | b';' | b'\n' if c < 0x80 => {
                    if l == 0 {
                        if self.asyn3(p1, p) {
                            return true;
                        }
                        // asyn3 may not have modified the list
                        return self.asyntax(p + 1, p2);
                    }
                }
                _ => {}
            }
            p += 1;
        }
        if l == 0 {
            return self.asyn3(p1, p2);
        }
        false
    }

    fn asyn3(&mut self, p1: usize, mut p2: usize) -> bool {
        if p1 == p2 {
            return false;
        }
        if w0(&self.alist, p1) == '(' as Char {
            p2 -= 1;
            while w0(&self.alist, p2) != ')' as Char {
                if p2 == p1 {
                    return false;
                }
                p2 -= 1;
            }
            if p2 == p1 + 1 {
                return false;
            }
            return self.asyn0(p1 + 1, p2);
        }
        let ap = match self.aliases.get(&self.alist[p1]) {
            None => return false,
            Some(v) => v.vec.clone(),
        };
        self.alhist = Some(Rc::new(self.alist[p1..p2].to_vec()));
        self.alvec = Some(Rc::new(ap));
        self.alvec_pos = 0;
        self.alvecp = None;
        let r = self.catch_reset(|s| s.lex(false));
        self.alhist = None;
        self.alvec = None;
        self.alvecp = None;
        let (mut alout, redid) = match r {
            Ok(v) => v,
            Err(e) => std::panic::resume_unwind(e),
        };
        if self.seterr.is_some() {
            self.stderror(ERR_OLD, &[]);
        }
        if !self.alist[p1].is_empty() && !alout.is_empty() && self.alist[p1] == alout[0] {
            let mut w = vec![QUOTE];
            w.extend_from_slice(&alout[0]);
            alout[0] = w;
        }
        let end = if redid { p2 } else { p1 + 1 };
        // drop the final newline word of alout
        if !alout.is_empty() {
            alout.pop();
        }
        self.alist.splice(p1..end, alout);
        true
    }

    /// Parse the word range [p1, p2) of `w` into a command tree.
    pub fn syntax(&mut self, w: &[Str], mut p1: usize, p2: usize, flags: i32) -> Option<Box<Command>> {
        while p1 != p2 {
            if any(";&\n", w0(w, p1)) {
                p1 += 1;
            } else {
                return self.syn0(w, p1, p2, flags);
            }
        }
        None
    }

    fn syn0(&mut self, w: &[Str], p1: usize, p2: usize, flags: i32) -> Option<Box<Command>> {
        let mut l = 0;
        let mut p = p1;
        while p != p2 {
            let c = w0(w, p);
            match c as u8 {
                b'(' if c < 0x80 => l += 1,
                b')' if c < 0x80 => {
                    l -= 1;
                    if l < 0 {
                        self.seterror(ERR_TOOMANYRP, &[]);
                    }
                }
                b'|' | b'>' if c < 0x80 => {
                    if !(c == '|' as Char && w1(w, p) == '|' as Char) {
                        if p + 1 != p2 && weq(w, p + 1, "&") {
                            p += 1;
                        }
                    }
                }
                b'&' if c < 0x80 => {
                    if l == 0 && w1(w, p) != '&' as Char {
                        let mut t1 = self.syn1(w, p1, p, flags).unwrap_or_default();
                        if t1.dtyp == NODE_LIST || t1.dtyp == NODE_AND || t1.dtyp == NODE_OR {
                            let t = Command {
                                dtyp: NODE_PAREN,
                                dflg: F_AMPERSAND | F_NOINTERRUPT,
                                dspr: Some(t1),
                                ..Default::default()
                            };
                            t1 = Box::new(t);
                        } else {
                            t1.dflg |= F_AMPERSAND | F_NOINTERRUPT;
                        }
                        let t = Command {
                            dtyp: NODE_LIST,
                            dflg: 0,
                            dcar: Some(t1),
                            dcdr: self.syntax(w, p, p2, flags),
                            ..Default::default()
                        };
                        return Some(Box::new(t));
                    }
                }
                _ => {}
            }
            p += 1;
        }
        if l == 0 {
            return self.syn1(w, p1, p2, flags);
        }
        self.seterror(ERR_TOOMANYLP, &[]);
        None
    }

    fn syn1(&mut self, w: &[Str], p1: usize, p2: usize, flags: i32) -> Option<Box<Command>> {
        let mut l = 0;
        let mut p = p1;
        while p != p2 {
            let c = w0(w, p);
            match c as u8 {
                b'(' if c < 0x80 => l += 1,
                b')' if c < 0x80 => l -= 1,
                b';' | b'\n' if c < 0x80 => {
                    if l == 0 {
                        let mut t = Command { dtyp: NODE_LIST, ..Default::default() };
                        t.dcar = self.syn1a(w, p1, p, flags);
                        t.dcdr = self.syntax(w, p + 1, p2, flags);
                        if t.dcdr.is_none() {
                            t.dcdr = t.dcar.take();
                        }
                        return Some(Box::new(t));
                    }
                }
                _ => {}
            }
            p += 1;
        }
        self.syn1a(w, p1, p2, flags)
    }

    fn syn1a(&mut self, w: &[Str], p1: usize, p2: usize, flags: i32) -> Option<Box<Command>> {
        let mut l = 0;
        let mut p = p1;
        while p != p2 {
            let c = w0(w, p);
            match c as u8 {
                b'(' if c < 0x80 => l += 1,
                b')' if c < 0x80 => l -= 1,
                b'|' if c < 0x80 => {
                    if w1(w, p) == '|' as Char && l == 0 {
                        let t = Command {
                            dtyp: NODE_OR,
                            dcar: self.syn1b(w, p1, p, flags),
                            dcdr: self.syn1a(w, p + 1, p2, flags),
                            ..Default::default()
                        };
                        return Some(Box::new(t));
                    }
                }
                _ => {}
            }
            p += 1;
        }
        self.syn1b(w, p1, p2, flags)
    }

    fn syn1b(&mut self, w: &[Str], p1: usize, p2: usize, flags: i32) -> Option<Box<Command>> {
        let mut l = 0;
        let mut p = p1;
        while p != p2 {
            let c = w0(w, p);
            match c as u8 {
                b'(' if c < 0x80 => l += 1,
                b')' if c < 0x80 => l -= 1,
                b'&' if c < 0x80 => {
                    if w1(w, p) == '&' as Char && l == 0 {
                        let t = Command {
                            dtyp: NODE_AND,
                            dcar: self.syn2(w, p1, p, flags),
                            dcdr: self.syn1b(w, p + 1, p2, flags),
                            ..Default::default()
                        };
                        return Some(Box::new(t));
                    }
                }
                _ => {}
            }
            p += 1;
        }
        self.syn2(w, p1, p2, flags)
    }

    fn syn2(&mut self, w: &[Str], p1: usize, p2: usize, flags: i32) -> Option<Box<Command>> {
        let mut l = 0;
        let mut p = p1;
        while p != p2 {
            let c = w0(w, p);
            match c as u8 {
                b'(' if c < 0x80 => l += 1,
                b')' if c < 0x80 => l -= 1,
                b'|' if c < 0x80 => {
                    if l == 0 {
                        let mut t = Command { dtyp: NODE_PIPE, ..Default::default() };
                        let mut f = flags | P_OUT;
                        let pn = p + 1;
                        if pn != p2 && w0(w, pn) == '&' as Char {
                            f |= P_DIAG;
                            t.dflg |= F_STDERR;
                        }
                        t.dcar = self.syn3(w, p1, p, f);
                        if pn != p2 && w0(w, pn) == '&' as Char {
                            p = pn;
                        }
                        t.dcdr = self.syn2(w, p + 1, p2, flags | P_IN);
                        return Some(Box::new(t));
                    }
                }
                _ => {}
            }
            p += 1;
        }
        self.syn3(w, p1, p2, flags)
    }

    fn syn3(&mut self, w: &[Str], p1: usize, p2: usize, flags: i32) -> Option<Box<Command>> {
        const RELPAR: &str = "<>()";
        let mut specp = false;
        if p1 != p2 {
            let mut p = p1;
            loop {
                match srchx(&w[p]) {
                    Some(x) if x == crate::func::TC_ELSE => {
                        p += 1;
                        if p != p2 {
                            continue;
                        }
                    }
                    Some(x)
                        if x == crate::func::TC_EXIT
                            || x == crate::func::TC_FOREACH
                            || x == crate::func::TC_IF
                            || x == crate::func::TC_LET
                            || x == crate::func::TC_SET
                            || x == crate::func::TC_SWITCH
                            || x == crate::func::TC_WHILE =>
                    {
                        specp = true;
                    }
                    _ => {}
                }
                break;
            }
        }
        let mut t = Command::default();
        if w0(w, p2) == ')' as Char {
            t.dflg = F_NOFORK;
        }
        let mut lp: Option<usize> = None;
        let mut rp: usize = 0;
        let mut l = 0;
        let mut av: Vec<Str> = Vec::new();
        let mut n = 0;
        let mut p = p1;
        while p != p2 {
            let c = w0(w, p);
            let mut savep = false;
            match c as u8 {
                b'(' if c < 0x80 => {
                    if l == 0 {
                        if lp.is_some() && !specp {
                            self.seterror(ERR_BADPLP, &[]);
                        }
                        lp = Some(p + 1);
                    }
                    l += 1;
                    savep = true;
                }
                b')' if c < 0x80 => {
                    l -= 1;
                    if l == 0 {
                        rp = p;
                    }
                    savep = true;
                }
                b'>' if c < 0x80 => {
                    t.dflg |= F_REDIR;
                    if l != 0 {
                        savep = true;
                    } else {
                        if w1(w, p) == '>' as Char {
                            t.dflg |= F_APPEND;
                        }
                        if p + 1 != p2 && weq(w, p + 1, "&") {
                            t.dflg |= F_STDERR;
                            p += 1;
                            if flags & (P_OUT | P_DIAG) != 0 {
                                self.seterror(ERR_OUTRED, &[]);
                                p += 1;
                                continue;
                            }
                        }
                        if p + 1 != p2 && weq(w, p + 1, "!") {
                            t.dflg |= F_OVERWRITE;
                            p += 1;
                        }
                        if p + 1 == p2 {
                            self.seterror(ERR_MISRED, &[]);
                            p += 1;
                            continue;
                        }
                        p += 1;
                        if any(RELPAR, w0(w, p)) {
                            self.seterror(ERR_MISRED, &[]);
                            p += 1;
                            continue;
                        }
                        if ((flags & P_OUT) != 0 && (flags & P_DIAG) == 0) || t.drit.is_some() {
                            self.seterror(ERR_OUTRED, &[]);
                        } else {
                            t.drit = Some(w[p].clone());
                        }
                        p += 1;
                        continue;
                    }
                }
                b'<' if c < 0x80 => {
                    if l != 0 {
                        savep = true;
                    } else {
                        if w1(w, p) == '<' as Char {
                            t.dflg |= F_READ;
                        }
                        if p + 1 == p2 {
                            self.seterror(ERR_MISRED, &[]);
                            p += 1;
                            continue;
                        }
                        p += 1;
                        if any(RELPAR, w0(w, p)) {
                            self.seterror(ERR_MISRED, &[]);
                            p += 1;
                            continue;
                        }
                        if (flags & P_HERE) != 0 && (t.dflg & F_READ) != 0 {
                            self.seterror(ERR_REDPAR, &[]);
                        } else if (flags & P_IN) != 0 || t.dlef.is_some() {
                            self.seterror(ERR_INRED, &[]);
                        } else {
                            t.dlef = Some(w[p].clone());
                        }
                        p += 1;
                        continue;
                    }
                }
                _ => {}
            }
            if savep && !specp {
                p += 1;
                continue;
            }
            if l != 0 && !specp {
                p += 1;
                continue;
            }
            if self.seterr.is_none() {
                av.push(w[p].clone());
            }
            n += 1;
            p += 1;
        }
        t.dcom = av;
        if lp.is_some() && !specp {
            if n != 0 {
                self.seterror(ERR_BADPLPS, &[]);
            }
            t.dtyp = NODE_PAREN;
            t.dspr = self.syn0(w, lp.unwrap(), rp, P_HERE);
        } else {
            if n == 0 {
                self.seterror(ERR_NULLCOM, &[]);
            }
            t.dtyp = NODE_COMMAND;
        }
        Some(Box::new(t))
    }
}
