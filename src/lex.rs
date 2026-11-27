//! sh.lex.c: lexical analysis into tokens, history substitution and the
//! buffered input layer.
use crate::chars::*;
use crate::errors::*;
use crate::printf::Arg;
use crate::shell::*;
use std::rc::Rc;

pub const DODOL: i32 = 1;
pub const DOEXCL: i32 = 2;
pub const DOALL: i32 = DODOL | DOEXCL;

const FLAG_G: i32 = 1;
const FLAG_A: i32 = 2;

pub const TCSH_MODIFIERS: &str = "ehlqrstuxQ";

/// A saved input position (struct Ain).
#[derive(Clone, Debug)]
pub enum Ain {
    Invalid,
    File(usize),
    Alias(Option<Rc<Vec<Str>>>, usize, Option<(usize, usize)>),
    Eval(Option<Rc<Vec<Str>>>, usize, Option<(usize, usize)>, bool),
}

impl Ain {
    pub fn seekeq(&self, o: &Ain) -> bool {
        match (self, o) {
            (Ain::File(a), Ain::File(b)) => a == b,
            (Ain::Alias(v1, a1, _), Ain::Alias(v2, a2, _)) => {
                a1 == a2 && rc_opt_eq(v1, v2)
            }
            (Ain::Eval(v1, a1, _, _), Ain::Eval(v2, a2, _, _)) => {
                a1 == a2 && rc_opt_eq(v1, v2)
            }
            _ => false,
        }
    }
}

fn rc_opt_eq(a: &Option<Rc<Vec<Str>>>, b: &Option<Rc<Vec<Str>>>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => Rc::ptr_eq(x, y),
        (None, None) => true,
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aret {
    F,
    A,
    E,
}

/// Where the history-substitution words currently being injected came from.
#[derive(Default)]
pub struct Excl {
    /// current word tail being returned
    pub exclp: Option<(Str, usize)>,
    /// rest of the words
    pub exclnxt: Option<(Rc<Vec<Str>>, isize)>,
    pub exclc: i32,
}

impl Shell {
    // ---------------------------------------------------------------
    // Word reading
    // ---------------------------------------------------------------

    #[inline]
    fn get_c(&mut self, f: i32) -> Char {
        let c = self.peekc;
        if c != 0 {
            self.peekc = 0;
            c
        } else {
            self.get_c1(f)
        }
    }
    #[inline]
    fn unget_c(&mut self, c: Char) {
        self.peekc = c;
    }
    #[inline]
    fn unget_d(&mut self, c: Char) {
        self.peekd = c;
    }

    /// Read one lexical line. If `main`, words are accumulated in
    /// self.paraml (so that `!#` can see them); otherwise into the returned
    /// vector. Returns (words, hadhist).
    pub fn lex(&mut self, main: bool) -> (Vec<Str>, bool) {
        let mut parsehtime = self.enterhist != 0;
        let mut toolong = 0;
        self.histvalid = false;
        self.histline.clear();
        if !self.postcmd_active {
            self.lineloc = self.btell();
        }
        self.hadhist = false;
        let mut c;
        loop {
            c = self.readc(false);
            if c != ' ' as Char && c != '\t' as Char {
                break;
            }
        }
        if c == self.histsub && self.intty {
            self.getexcl(c);
        } else {
            self.unreadc(c);
        }
        let saved_paraml = if main { None } else { Some(()) };
        let _ = saved_paraml;
        let mut local: Vec<Str> = Vec::new();
        if main {
            self.paraml.clear();
        }
        loop {
            let w = self.word(parsehtime);
            parsehtime = false;
            let nl = w.first() == Some(&('\n' as Char));
            if main {
                self.paraml.push(w);
            } else {
                local.push(w);
            }
            if self.enterhist != 0 {
                toolong += 1;
                if toolong > 10 * 1024 {
                    self.stderror(ERR_LTOOLONG, &[]);
                }
            }
            if nl {
                break;
            }
        }
        if self.histline.last() == Some(&('\n' as Char)) {
            self.histline.pop();
        }
        self.histvalid = true;
        let hh = self.hadhist;
        if main {
            (Vec::new(), hh)
        } else {
            (local, hh)
        }
    }

    fn word(&mut self, parsehtime: bool) -> Str {
        let mut wbuf: Str = Vec::new();
        let mut toolong = 0;
        let mut c: Char;
        let mut c1: Char;
        'lp: loop {
            if self.enterhist != 0 {
                toolong += 1;
                if toolong > 256 * 1024 {
                    self.stderror(ERR_WTOOLONG, &[]);
                }
            }
            loop {
                c = self.get_c(DOALL);
                if c != ' ' as Char && c != '\t' as Char {
                    break;
                }
            }
            if cmap(c, _META | _ESC) {
                match c as u8 {
                    b'&' | b'|' | b'<' | b'>' => {
                        wbuf.push(c);
                        c1 = self.get_c(DOALL);
                        if c1 == c {
                            wbuf.push(c1);
                        } else {
                            self.unget_c(c1);
                        }
                        return wbuf;
                    }
                    b'#' => {
                        if self.intty || (self.enterhist != 0 && !parsehtime) {
                            // not a comment
                        } else {
                            let mut hbuf: Vec<Char> = Vec::new();
                            c = 0;
                            loop {
                                c1 = c;
                                c = self.get_c(0);
                                if hbuf.len() < 11 && parsehtime {
                                    hbuf.push(c);
                                }
                                if c == '\n' as Char {
                                    break;
                                }
                            }
                            if parsehtime {
                                hbuf.truncate(11);
                                self.htime = a2time_t(&hbuf);
                            }
                            if c1 == '\\' as Char {
                                continue 'lp;
                            }
                            wbuf.push(c);
                            return wbuf;
                        }
                    }
                    b';' | b'(' | b')' | b'\n' => {
                        wbuf.push(c);
                        return wbuf;
                    }
                    b'\\' => {
                        c = self.get_c(0);
                        if c == '\n' as Char {
                            if self.onelflg == 1 {
                                self.onelflg = 2;
                            }
                            continue 'lp;
                        }
                        if c != self.hist {
                            wbuf.push('\\' as Char);
                        }
                        c |= QUOTE;
                    }
                    _ => {}
                }
            }
            break;
        }
        c1 = 0;
        let mut dolflg = DOALL;
        loop {
            if self.enterhist != 0 {
                toolong += 1;
                if toolong > 256 * 1024 {
                    self.stderror(ERR_WTOOLONG, &[]);
                }
            }
            if c1 != 0 {
                if c == c1 {
                    c1 = 0;
                    dolflg = DOALL;
                } else if c == '\\' as Char {
                    c = self.get_c(0);
                    if c == self.hist {
                        c |= QUOTE;
                    } else if self.bslash_quote
                        && (c == '\'' as Char
                            || c == '"' as Char
                            || c == '\\' as Char
                            || c == '$' as Char)
                    {
                        c |= QUOTE;
                    } else {
                        if c == '\n' as Char {
                            c |= QUOTE;
                        }
                        self.unget_c(c);
                        c = '\\' as Char | QUOTE;
                    }
                } else if c == '\n' as Char {
                    self.seterror(ERR_UNMATCHED, &[Arg::C(c1 as i64)]);
                    self.unget_c(c);
                    break;
                }
            } else if cmap(c, _META | _QF | _QB | _ESC) {
                if c == '\\' as Char {
                    c = self.get_c(0);
                    if c == '\n' as Char {
                        if self.onelflg == 1 {
                            self.onelflg = 2;
                        }
                        break;
                    }
                    if c != self.hist {
                        wbuf.push('\\' as Char);
                    }
                    c |= QUOTE;
                } else if cmap(c, _QF | _QB) {
                    c1 = c;
                    dolflg = if c == '"' as Char { DOALL } else { DOEXCL };
                } else if c != '#' as Char || (!self.intty && self.enterhist == 0) {
                    self.unget_c(c);
                    break;
                }
            }
            wbuf.push(c);
            c = self.get_c(dolflg);
        }
        wbuf
    }

    fn get_c1(&mut self, flag: i32) -> Char {
        let mut c: Char;
        loop {
            c = self.peekc;
            if c != 0 {
                self.peekc = 0;
                return c;
            }
            if self.lap < self.labuf.len() {
                c = self.labuf[self.lap];
                self.lap += 1;
                if cmap(c, _META | _QF | _QB) {
                    c |= QUOTE;
                }
                return c;
            }
            c = self.peekd;
            if c != 0 {
                self.peekd = 0;
                return c;
            }
            if let Some((w, i)) = self.excl.exclp.as_mut() {
                if *i < w.len() {
                    let ch = w[*i];
                    *i += 1;
                    if ch != 0 {
                        return ch;
                    }
                }
                if self.excl.exclnxt.is_some() {
                    self.excl.exclc -= 1;
                    if self.excl.exclc >= 0 {
                        let (v, p) = self.excl.exclnxt.as_mut().unwrap();
                        *p += 1;
                        let w = v.get(*p as usize).cloned();
                        self.setexclp(w);
                        return ' ' as Char;
                    }
                }
                self.excl.exclp = None;
                self.excl.exclnxt = None;
                // this will throw away the dummy history entries
                self.savehist(None, false);
            }
            if self.excl.exclnxt.is_some() {
                let (v, p) = self.excl.exclnxt.as_mut().unwrap();
                *p += 1;
                let w = v.get(*p as usize).cloned();
                self.excl.exclc -= 1;
                if self.excl.exclc < 0 {
                    self.excl.exclnxt = None;
                } else {
                    self.setexclp(w);
                }
                continue;
            }
            c = self.readc(true);
            // Catch EOF in the middle of a line.
            if c == CHAR_ERR {
                c = '\n' as Char;
            }
            if c == '$' as Char && (flag & DODOL) != 0 {
                self.getdol();
                continue;
            }
            if c == self.hist && (flag & DOEXCL) != 0 {
                self.getexcl(0);
                continue;
            }
            break;
        }
        c
    }

    fn getdol(&mut self) {
        let mut name: Str = Vec::new();
        let mut special = false;
        let mut c = self.get_c(DOEXCL);
        let sc = c;
        if any("\t \n", c) {
            self.unget_d(c);
            self.unget_c('$' as Char | QUOTE);
            return;
        }
        name.push('$' as Char);
        'end: {
            if c == '\'' as Char {
                loop {
                    name.push(c);
                    c = self.get_c(DOEXCL);
                    if c == '\'' as Char {
                        break;
                    }
                    if c == '\\' as Char {
                        name.push(c);
                        c = self.get_c(DOEXCL);
                    }
                    if c == '\n' as Char {
                        self.unget_d(c);
                        self.seterror(ERR_MISSING, &[Arg::C('\'' as i64)]);
                        break 'end;
                    }
                }
                name.push(c);
                break 'end;
            }
            if c == '{' as Char {
                name.push(c);
                c = self.get_c(DOEXCL);
            }
            if c == '#' as Char || c == '?' as Char || c == '%' as Char {
                special = true;
                name.push(c);
                c = self.get_c(DOEXCL);
            }
            name.push(c);
            match c {
                x if x == '$' as Char || x == '!' as Char => {
                    if special {
                        self.seterror(ERR_SPDOLLT, &[]);
                    }
                    break 'end;
                }
                x if x == '<' as Char => break 'end,
                x if x == '\n' as Char => {
                    self.unget_d(c);
                    name.pop();
                    if !special {
                        self.seterror(ERR_NEWLINE, &[]);
                    }
                    break 'end;
                }
                x if x == '*' as Char => {
                    if special {
                        self.seterror(ERR_SPSTAR, &[]);
                    }
                    break 'end;
                }
                _ => {
                    if is_digit(c) {
                        loop {
                            c = self.get_c(DOEXCL);
                            if c == 0 || !is_digit(c) {
                                break;
                            }
                            name.push(c);
                        }
                    } else if letter(c) {
                        loop {
                            c = self.get_c(DOEXCL);
                            if c == 0 || (!letter(c) && !is_digit(c)) {
                                break;
                            }
                            name.push(c);
                        }
                    } else {
                        if !special {
                            self.seterror(ERR_VARILL, &[]);
                        } else {
                            self.unget_d(c);
                            name.pop();
                        }
                        break 'end;
                    }
                }
            }
            if c == '[' as Char {
                name.push(c);
                loop {
                    c = self.get_c(DOEXCL | DODOL);
                    if c == '\n' as Char {
                        self.unget_d(c);
                        name.pop();
                        self.seterror(ERR_NLINDEX, &[]);
                        break 'end;
                    }
                    name.push(c);
                    if c == ']' as Char {
                        break;
                    }
                }
                c = self.get_c(DOEXCL);
            }
            if c == ':' as Char {
                loop {
                    name.push(c);
                    c = self.get_c(DOEXCL);
                    let mut gmodflag = false;
                    let mut amodflag = false;
                    if c == 'g' as Char || c == 'a' as Char {
                        if c == 'g' as Char {
                            gmodflag = true;
                        } else {
                            amodflag = true;
                        }
                        name.push(c);
                        c = self.get_c(DOEXCL);
                    }
                    if (c == 'g' as Char && !gmodflag) || (c == 'a' as Char && !amodflag) {
                        if c == 'g' as Char {
                            gmodflag = true;
                        } else {
                            amodflag = true;
                        }
                        name.push(c);
                        c = self.get_c(DOEXCL);
                    }
                    name.push(c);
                    if c == 's' as Char {
                        let mut delimcnt = 2;
                        let mut esc = false;
                        let delim = self.get_c(0);
                        name.push(delim);
                        if delim == 0 || letter(delim) || is_digit(delim) || any(" \t\n", delim) {
                            self.seterror(ERR_BADSUBST, &[]);
                            break;
                        }
                        loop {
                            c = self.get_c(0);
                            if c == CHAR_ERR {
                                break;
                            }
                            if !esc && c == '\\' as Char {
                                esc = true;
                                name.push(c);
                                continue;
                            }
                            name.push(c);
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
                        c = 's' as Char;
                    }
                    if !any(TCSH_MODIFIERS, c) {
                        if (amodflag || gmodflag) && c == '\n' as Char {
                            self.stderror(ERR_VARSYN, &[]);
                        }
                        self.seterror(ERR_BADMOD, &[Arg::C(c as i64)]);
                        break 'end;
                    }
                    c = self.get_c(DOEXCL);
                    if c != ':' as Char {
                        break;
                    }
                }
                self.unget_d(c);
            } else {
                self.unget_d(c);
            }
            if sc == '{' as Char {
                c = self.get_c(DOEXCL);
                if c != '}' as Char {
                    self.unget_d(c);
                    self.seterror(ERR_MISSING, &[Arg::C('}' as i64)]);
                    break 'end;
                }
                name.push(c);
            }
        }
        self.addla(&name);
    }

    /// Push text in front of the remaining lookahead.
    pub fn addla(&mut self, cp: &[Char]) {
        let rest: Str = self.labuf[self.lap.min(self.labuf.len())..].to_vec();
        self.labuf.clear();
        self.labuf.extend_from_slice(cp);
        self.labuf.extend_from_slice(&rest);
        self.lap = 0;
    }

    fn getexcl(&mut self, mut sc: Char) {
        let mut c: Char;
        if sc == 0 {
            c = self.get_c(0);
            if c == '{' as Char {
                sc = c;
            } else {
                self.unget_c(c);
            }
        }
        self.quesarg = -1;
        self.lastev = self.eventno;
        let hp = match self.gethent(sc) {
            None => return,
            Some(h) => h,
        };
        self.hadhist = true;
        let dol = hp.len() as i32 - 1;
        let mut left: i32 = 0;
        let mut right: i32 = dol;
        let histsub_on = sc == self.histsub && self.histsub != 0;
        'subst: {
            if histsub_on {
                self.unget_c('s' as Char);
                self.unreadc(self.histsub);
                c = ':' as Char;
                break 'subst;
            }
            c = self.get_c(0);
            if !any(":^$*-%", c) {
                break 'subst;
            }
            left = -1;
            right = -1;
            if c == ':' as Char {
                c = self.get_c(0);
                self.unreadc(c);
                if letter(c) || c == '&' as Char {
                    c = ':' as Char;
                    left = 0;
                    right = dol;
                    break 'subst;
                }
            } else {
                self.unget_c(c);
            }
            if !self.getsel(&mut left, &mut right, dol) {
                return;
            }
            c = self.get_c(0);
            if c == '*' as Char {
                self.unget_c(c);
                c = '-' as Char;
            }
            if c == '-' as Char {
                if !self.getsel(&mut left, &mut right, dol) {
                    return;
                }
                c = self.get_c(0);
            }
        }
        self.excl.exclc = right - left + 1;
        let mut en: (Rc<Vec<Str>>, isize) = (hp, left as isize - 1);
        if histsub_on || c == ':' as Char {
            loop {
                en = self.getsub(en);
                c = self.get_c(0);
                if c != ':' as Char {
                    break;
                }
            }
        }
        self.unreadc(c);
        if sc == '{' as Char {
            c = self.get_c(0);
            if c != '}' as Char {
                self.seterror(ERR_BADBANG, &[]);
            }
        }
        self.excl.exclnxt = Some(en);
    }

    fn getsub(&mut self, mut en: (Rc<Vec<Str>>, isize)) -> (Rc<Vec<Str>>, isize) {
        loop {
            self.excl.exclnxt = None;
            let mut global = 0;
            let mut c = self.get_c(0);
            let mut sc = c;
            while c == 'g' as Char || c == 'a' as Char {
                global |= if c == 'g' as Char { FLAG_G } else { FLAG_A };
                c = self.get_c(0);
                sc = c;
            }
            match c as u8 {
                b'p' if c < 0x80 => {
                    self.justpr += 1;
                    return en;
                }
                b'x' | b'q' if c < 0x80 => {
                    global |= FLAG_G;
                }
                b'h' | b'r' | b't' | b'e' | b'u' | b'l' if c < 0x80 => {}
                b'&' if c < 0x80 => {
                    if self.slhs.is_empty() {
                        self.seterror(ERR_NOSUBST, &[]);
                        return en;
                    }
                    self.lhsb = self.slhs.clone();
                }
                b's' if c < 0x80 => {
                    let delim = self.get_c(0);
                    if letter(delim) || is_digit(delim) || any(" \t\n", delim) {
                        self.unreadc(delim);
                        self.lhsb.clear();
                        self.seterror(ERR_BADSUBST, &[]);
                        return en;
                    }
                    let old_lhs = std::mem::take(&mut self.lhsb);
                    loop {
                        c = self.get_c(0);
                        if c == '\n' as Char {
                            self.unreadc(c);
                            break;
                        }
                        if c == delim {
                            break;
                        }
                        if c == '\\' as Char {
                            c = self.get_c(0);
                            if c != delim && c != '\\' as Char {
                                self.lhsb.push('\\' as Char);
                            }
                        }
                        self.lhsb.push(c);
                    }
                    if self.lhsb.is_empty() {
                        if old_lhs.is_empty() {
                            self.seterror(ERR_LHS, &[]);
                            return en;
                        }
                        self.lhsb = old_lhs;
                    }
                    self.rhsb.clear();
                    loop {
                        c = self.get_c(0);
                        if c == '\n' as Char {
                            self.unreadc(c);
                            break;
                        }
                        if c == delim {
                            break;
                        }
                        if c == '\\' as Char {
                            c = self.get_c(0);
                            if c != delim {
                                self.rhsb.push('\\' as Char);
                            }
                        }
                        self.rhsb.push(c);
                    }
                }
                _ => {
                    if c == '\n' as Char {
                        self.unreadc(c);
                    }
                    self.seterror(ERR_BADBANGMOD, &[Arg::C(c as i64)]);
                    return en;
                }
            }
            self.slhs = self.lhsb.clone();
            if self.excl.exclc != 0 {
                en = self.dosub(sc, en, global);
            }
            c = self.get_c(0);
            if c != ':' as Char {
                self.unreadc(c);
                return en;
            }
        }
    }

    fn dosub(&mut self, sc: Char, en: (Rc<Vec<Str>>, isize), global: i32) -> (Rc<Vec<Str>>, isize) {
        let mut didsub = false;
        let mut out: Vec<Str> = Vec::new();
        let (v, mut p) = en;
        let mut i = self.excl.exclc;
        while {
            i -= 1;
            i >= 0
        } {
            p += 1;
            if let Some(w) = v.get(p as usize) {
                let tword;
                if (global & FLAG_G) != 0 || !didsub {
                    let mut pos = 0usize;
                    let (mut tw, mut didone) = self.subword(w, sc, &mut pos);
                    if didone {
                        didsub = true;
                    }
                    if (global & FLAG_A) != 0 {
                        while didone {
                            let otword = tw.clone();
                            let (t2, d2) = self.subword(&otword, sc, &mut pos);
                            didone = d2;
                            tw = t2;
                            if tw == otword {
                                break;
                            }
                        }
                    }
                    tword = tw;
                } else {
                    tword = w.clone();
                }
                out.push(tword);
            } else {
                out.push(Vec::new());
            }
        }
        if !didsub {
            self.seterror(ERR_MODFAIL, &[]);
        }
        let mut lst = out.clone();
        lst.push(s2c("\n"));
        self.enthist_purge(lst);
        (Rc::new(out), -1)
    }

    fn subword(&mut self, cp: &[Char], type_: Char, start_pos: &mut usize) -> (Str, bool) {
        match type_ as u8 {
            b'r' | b'e' | b'h' | b't' | b'q' | b'x' | b'u' | b'l' if type_ < 0x80 => {
                match domod(cp, type_) {
                    None => (cp.to_vec(), false),
                    Some(w) => (w, true),
                }
            }
            _ => {
                let lhs = self.lhsb.clone();
                let mut mp = *start_pos;
                while mp < cp.len() && cp[mp] != 0 {
                    if matchs(&cp[mp..], &lhs) {
                        let mut wbuf: Str = cp[..mp].to_vec();
                        let rhs = &self.rhsb;
                        let mut k = 0;
                        while k < rhs.len() {
                            let ch = rhs[k];
                            if ch == '\\' as Char {
                                if rhs.get(k + 1) == Some(&('&' as Char)) {
                                    k += 1;
                                }
                                wbuf.push(rhs[k]);
                            } else if ch == '&' as Char {
                                wbuf.extend_from_slice(&lhs);
                            } else {
                                wbuf.push(ch);
                            }
                            k += 1;
                        }
                        *start_pos = wbuf.len();
                        wbuf.extend_from_slice(&cp[(mp + lhs.len()).min(cp.len())..]);
                        return (wbuf, true);
                    }
                    mp += 1;
                }
                (cp.to_vec(), false)
            }
        }
    }

    fn getsel(&mut self, al: &mut i32, ar: &mut i32, dol: i32) -> bool {
        let mut c = self.get_c(0);
        let first = *al < 0;
        match c {
            x if x == '%' as Char => {
                if self.quesarg == -1 {
                    self.seterror(ERR_BADBANGARG, &[]);
                    return false;
                }
                if *al < 0 {
                    *al = self.quesarg;
                }
                *ar = self.quesarg;
            }
            x if x == '-' as Char => {
                if *al < 0 {
                    *al = 0;
                    *ar = dol - 1;
                    self.unreadc(c);
                }
                return true;
            }
            x if x == '^' as Char => {
                if *al < 0 {
                    *al = 1;
                }
                *ar = 1;
            }
            x if x == '$' as Char => {
                if *al < 0 {
                    *al = dol;
                }
                *ar = dol;
            }
            x if x == '*' as Char => {
                if *al < 0 {
                    *al = 1;
                }
                *ar = dol;
                if *ar < *al {
                    *ar = 0;
                    *al = 1;
                    return true;
                }
            }
            _ => {
                if is_digit(c) {
                    let mut i: i32 = 0;
                    while is_digit(c) {
                        i = i.wrapping_mul(10).wrapping_add((c - '0' as Char) as i32);
                        c = self.get_c(0);
                    }
                    if i < 0 {
                        i = dol + 1;
                    }
                    if *al < 0 {
                        *al = i;
                    }
                    *ar = i;
                } else if *al < 0 {
                    *al = 0;
                    *ar = dol;
                } else {
                    *ar = dol - 1;
                }
                self.unreadc(c);
            }
        }
        if first {
            c = self.get_c(0);
            self.unreadc(c);
            if any("-$*", c) {
                return true;
            }
        }
        if *al > *ar || *ar > dol {
            self.seterror(ERR_BADBANGARG, &[]);
            return false;
        }
        true
    }

    /// Returns the words of the referenced event (without trailing newline).
    fn gethent(&mut self, sc: Char) -> Option<Rc<Vec<Str>>> {
        let mut c = if sc == self.histsub && self.histsub != 0 {
            self.hist
        } else {
            self.get_c(0)
        };
        let event: i32;
        let mut back = false;
        if c == self.hist {
            if let Some(a) = &self.alhist {
                return Some(a.clone());
            }
            event = self.eventno;
        } else {
            match c {
                x if x == ':' as Char
                    || x == '^' as Char
                    || x == '$' as Char
                    || x == '*' as Char
                    || x == '%' as Char =>
                {
                    self.unget_c(c);
                    if self.lastev == self.eventno {
                        if let Some(a) = &self.alhist {
                            return Some(a.clone());
                        }
                    }
                    event = self.lastev;
                }
                x if x == '#' as Char => {
                    self.hleft -= 1;
                    if self.hleft == 0 {
                        self.seterror(ERR_HISTLOOP, &[]);
                        return None;
                    }
                    let mut pl = self.paraml.clone();
                    if pl.last().map(|w| w.first() == Some(&('\n' as Char))).unwrap_or(false) {
                        pl.pop();
                    }
                    return Some(Rc::new(pl));
                }
                x if x == '?' as Char => {
                    let old = std::mem::take(&mut self.lhsb);
                    loop {
                        c = self.get_c(0);
                        if c == '\n' as Char {
                            self.unreadc(c);
                            break;
                        }
                        if c == '?' as Char {
                            break;
                        }
                        self.lhsb.push(c);
                    }
                    if self.lhsb.is_empty() {
                        self.lhsb = old;
                        if self.lhsb.is_empty() {
                            self.seterror(ERR_NOSEARCH, &[]);
                            return None;
                        }
                    }
                    let l = self.lhsb.clone();
                    let hp = self.findev(&l, true);
                    return match hp {
                        Some(i) => {
                            self.lastev = self.histlist[i].hnum;
                            Some(Rc::new(self.histlist[i].words_nonl()))
                        }
                        None => None,
                    };
                }
                _ => {
                    if c == '-' as Char {
                        back = true;
                        c = self.get_c(0);
                    }
                    if any("(=~", c) {
                        self.unreadc(c);
                        self.unget_c(self.hist);
                        return None;
                    }
                    let old = std::mem::take(&mut self.lhsb);
                    let mut ev: i32 = 0;
                    while !cmap(c, _ESC | _META | _QF | _QB) && !any("^*-%${}:#", c) {
                        if ev != -1 && is_digit(c) {
                            ev = ev.wrapping_mul(10).wrapping_add((c - '0' as Char) as i32);
                        } else {
                            ev = -1;
                        }
                        self.lhsb.push(c);
                        c = self.get_c(0);
                    }
                    self.unreadc(c);
                    if self.lhsb.is_empty() {
                        self.lhsb = old;
                        self.unget_c(self.hist);
                        return None;
                    }
                    if ev != -1 {
                        // History had only digits
                        let e = if back {
                            self.eventno + (if self.alhist.is_none() { 1 } else { 0 }) - ev
                        } else {
                            ev
                        };
                        event = e;
                    } else {
                        if back {
                            self.lhsb.insert(0, '-' as Char);
                        }
                        let l = self.lhsb.clone();
                        let hp = self.findev(&l, false);
                        return match hp {
                            Some(i) => {
                                self.lastev = self.histlist[i].hnum;
                                Some(Rc::new(self.histlist[i].words_nonl()))
                            }
                            None => None,
                        };
                    }
                }
            }
        }
        for i in 0..self.histlist.len() {
            if self.histlist[i].hnum == event {
                self.histlist[i].href = self.eventno;
                self.lastev = self.histlist[i].hnum;
                return Some(Rc::new(self.histlist[i].words_nonl()));
            }
        }
        let np = event.to_string();
        self.seterror(ERR_NOEVENT, &[Arg::S(np.as_bytes())]);
        None
    }

    /// Find an event by prefix (or substring, if anyarg). Returns index into
    /// self.histlist.
    pub fn findev(&mut self, cp: &[Char], anyarg: bool) -> Option<usize> {
        for (idx, hp) in self.histlist.iter().enumerate() {
            if hp.hnum < 0 {
                continue;
            }
            let words = &hp.hlex;
            if words.is_empty() || words[0].first() == Some(&('\n' as Char)) {
                continue;
            }
            if !anyarg {
                if words[0].starts_with(cp) {
                    return Some(idx);
                }
                continue;
            }
            for (argno, w) in words.iter().enumerate() {
                if w.first() == Some(&('\n' as Char)) {
                    break;
                }
                for dp in 0..w.len() {
                    if w[dp..].starts_with(cp) {
                        self.quesarg = argno as i32;
                        return Some(idx);
                    }
                }
            }
        }
        let s = c2bytes(cp);
        self.seterror(ERR_NOEVENT, &[Arg::S(&s)]);
        None
    }

    fn setexclp(&mut self, cp: Option<Str>) {
        if let Some(w) = &cp {
            if w.first() == Some(&('\n' as Char)) {
                return;
            }
        }
        self.excl.exclp = cp.map(|w| (w, 0));
    }

    pub fn unreadc(&mut self, c: Char) {
        self.peekread = c;
    }

    /// Read a character from the current input source.
    pub fn readc(&mut self, wanteof: bool) -> Char {
        let mut c: Char;
        c = self.peekread;
        if c != 0 {
            self.peekread = 0;
            return c;
        }
        'top: loop {
            self.aret = Aret::F;
            if let Some((wi, ci)) = self.alvecp {
                self.arun = true;
                self.aret = Aret::A;
                let v = self.alvec.clone().unwrap();
                let w = &v[wi];
                if ci < w.len() && w[ci] != 0 {
                    self.alvecp = Some((wi, ci + 1));
                    return w[ci];
                }
                if self.alvec_pos < v.len() {
                    self.alvecp = Some((self.alvec_pos, 0));
                    self.alvec_pos += 1;
                    return ' ' as Char;
                } else {
                    self.alvecp = None;
                    self.aret = Aret::F;
                    return '\n' as Char;
                }
            }
            if let Some(v) = self.alvec.clone() {
                self.arun = true;
                if self.alvec_pos < v.len() {
                    self.alvecp = Some((self.alvec_pos, 0));
                    self.alvec_pos += 1;
                    continue 'top;
                }
                // Infinite source!
                return '\n' as Char;
            }
            self.arun = false;
            if let Some((wi, ci)) = self.evalp {
                self.aret = Aret::E;
                let v = self.evalvec.clone().unwrap();
                let w = &v[wi];
                if ci < w.len() && w[ci] != 0 {
                    self.evalp = Some((wi, ci + 1));
                    return w[ci];
                }
                if self.evalvec_pos < v.len() {
                    self.evalp = Some((self.evalvec_pos, 0));
                    self.evalvec_pos += 1;
                    return ' ' as Char;
                }
                self.aret = Aret::F;
                self.evalp = None;
            }
            if let Some(v) = self.evalvec.clone() {
                if self.evalvec_done {
                    self.doneinp = true;
                    self.reset();
                }
                if self.evalvec_pos < v.len() {
                    self.evalp = Some((self.evalvec_pos, 0));
                    self.evalvec_pos += 1;
                    continue 'top;
                }
                self.evalvec_done = true;
                return '\n' as Char;
            }
            loop {
                if self.arginp_done || self.onelflg == 1 {
                    if wanteof {
                        return CHAR_ERR;
                    }
                    self.exitstat();
                }
                if let Some((s, i)) = self.arginp.as_mut() {
                    if *i >= s.len() || s[*i] == 0 {
                        self.arginp = None;
                        self.arginp_done = true;
                        return '\n' as Char;
                    }
                    let ch = s[*i];
                    *i += 1;
                    return ch;
                }
                c = self.bgetc();
                if c == CHAR_ERR {
                    if wanteof {
                        return CHAR_ERR;
                    }
                    let mut handled = false;
                    if self.shin_is_canon_tty() {
                        self.sincereal += 1;
                        if self.numeof != 0 && self.sincereal >= self.numeof {
                            // Too many EOFs: bye
                        } else {
                            handled = true;
                            if self.adrof("ignoreeof").is_some() {
                                if self.sincereal == 1 && self.chkstop == 0 {
                                    self.panystop(true);
                                }
                            } else if self.chkstop == 0 {
                                self.panystop(true);
                            }
                            if self.adrof("ignoreeof").is_some() {
                                if self.loginsh {
                                    self.xprintf("\nUse \"logout\" to logout.\n", &[]);
                                } else {
                                    let p = self.progname.clone();
                                    self.xprintf("\nUse \"exit\" to leave %s.\n", &[Arg::S(p.as_bytes())]);
                                }
                                self.reset();
                            }
                        }
                    }
                    let _ = handled;
                    self.doneinp = true;
                    self.reset();
                }
                self.sincereal = 0;
                if c == '\n' as Char && self.onelflg != 0 {
                    self.onelflg -= 1;
                }
                if c != 0 {
                    break;
                }
            }
            self.histline.push(c);
            return c;
        }
    }

    fn shin_is_canon_tty(&self) -> bool {
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            libc::tcgetattr(self.shin, &mut t) == 0 && (t.c_lflag & libc::ICANON) != 0
        }
    }

    /// Read raw bytes from SHIN and decode into Chars appended to fbuf.
    fn wide_read_into_fbuf(&mut self) -> isize {
        let mut buf = [0u8; 4096];
        loop {
            let r = unsafe { libc::read(self.shin, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if r < 0 {
                let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                if e == libc::EINTR {
                    self.handle_pending_signals();
                    continue;
                }
                return r;
            }
            if r == 0 {
                if !self.inpartial.is_empty() {
                    let p = std::mem::take(&mut self.inpartial);
                    for b in p {
                        self.fbuf.push(b as Char | INVALID_BYTE);
                    }
                    return 1;
                }
                return 0;
            }
            let mut bytes = std::mem::take(&mut self.inpartial);
            bytes.extend_from_slice(&buf[..r as usize]);
            let mut i = 0;
            let mut n = 0;
            unsafe { crate::chars::mbtowc(std::ptr::null_mut(), std::ptr::null(), 0) };
            while i < bytes.len() {
                let mut wc: libc::wchar_t = 0;
                let t = unsafe {
                    crate::chars::mbtowc(&mut wc, bytes.as_ptr().add(i) as *const libc::c_char, bytes.len() - i)
                };
                if t < 0 {
                    unsafe { crate::chars::mbtowc(std::ptr::null_mut(), std::ptr::null(), 0) };
                    if bytes.len() - i < 6 && self.could_be_partial(&bytes[i..]) {
                        break;
                    }
                    self.fbuf.push(bytes[i] as Char | INVALID_BYTE);
                    i += 1;
                } else if t == 0 {
                    self.fbuf.push(0);
                    i += 1;
                } else {
                    self.fbuf.push(wc as Char);
                    i += t as usize;
                }
                n += 1;
            }
            self.inpartial = bytes[i..].to_vec();
            if n == 0 {
                continue;
            }
            return n;
        }
    }

    fn could_be_partial(&self, b: &[u8]) -> bool {
        // A UTF-8 lead byte followed by too few continuation bytes.
        let lead = b[0];
        let need = if lead & 0xE0 == 0xC0 {
            2
        } else if lead & 0xF0 == 0xE0 {
            3
        } else if lead & 0xF8 == 0xF0 {
            4
        } else {
            return false;
        };
        b.len() < need && b[1..].iter().all(|&x| x & 0xC0 == 0x80) && crate::shell::mb_cur_max() > 1
    }

    fn bgetc(&mut self) -> Char {
        while self.fseekp >= self.fbuf.len() {
            let c: isize;
            if self.editing && self.intty {
                // line editor input
                let line = self.inputl();
                match line {
                    None => c = 0,
                    Some(l) => {
                        c = l.len() as isize;
                        self.fbuf.extend_from_slice(&l);
                    }
                }
            } else {
                c = self.wide_read_into_fbuf();
            }
            if c <= 0 {
                return CHAR_ERR;
            }
        }
        let ch = self.fbuf[self.fseekp];
        self.fseekp += 1;
        ch
    }

    pub fn bseek(&mut self, l: &Ain) {
        match l {
            Ain::Eval(v, pos, p, done) => {
                self.aret = Aret::E;
                self.evalvec = v.clone();
                self.evalvec_pos = *pos;
                self.evalp = *p;
                self.evalvec_done = *done;
            }
            Ain::Alias(v, pos, p) => {
                self.aret = Aret::A;
                self.alvec = v.clone();
                self.alvec_pos = *pos;
                self.alvecp = *p;
            }
            Ain::File(f) => {
                self.aret = Aret::F;
                self.fseekp = *f;
            }
            Ain::Invalid => {}
        }
    }

    pub fn btell(&self) -> Ain {
        match self.aret {
            Aret::E => Ain::Eval(self.evalvec.clone(), self.evalvec_pos, self.evalp, self.evalvec_done),
            Aret::A => Ain::Alias(self.alvec.clone(), self.alvec_pos, self.alvecp),
            Aret::F => Ain::File(self.fseekp),
        }
    }

    pub fn btoeof(&mut self) {
        unsafe { libc::lseek(self.shin, 0, libc::SEEK_END) };
        self.aret = Aret::F;
        // Discard anything buffered and not yet consumed.
        self.fseekp = self.fbuf.len();
        self.alvec = None;
        self.alvecp = None;
        self.evalvec = None;
        self.evalp = None;
        self.evalvec_done = false;
        self.wfree();
        self.bfree();
    }

    pub fn bfree(&mut self) {
        if !self.whyles.is_empty() {
            return;
        }
        // Keep buffer positions stable; drop consumed prefix only when we
        // can renumber safely (no saved locations remain).
    }

    pub fn settell(&mut self) {
        self.cantell = false;
    }
}

fn a2time_t(w: &[Char]) -> i64 {
    if w.first() != Some(&('+' as Char)) {
        return 0;
    }
    let mut ret: i64 = 0;
    let mut ct = 0;
    for &c in &w[1..] {
        if c == 0 {
            break;
        }
        if !(c >= '0' as Char && c <= '9' as Char) {
            return 0;
        }
        ret = ret * 10 + (c - '0' as Char) as i64;
        ct += 1;
    }
    if ct != 10 {
        return 0;
    }
    ret
}

fn matchs(s: &[Char], pat: &[Char]) -> bool {
    s.starts_with(pat)
}

/// Apply a single word modifier (domod).
pub fn domod(cp: &[Char], type_: Char) -> Option<Str> {
    match type_ as u8 {
        b'Q' if type_ < 0x80 => {
            if cp.is_empty() {
                return Some(vec![QUOTE]);
            }
            Some(cp.iter().map(|&c| c | QUOTE).collect())
        }
        b'q' if type_ < 0x80 => Some(cp.iter().map(|&c| c | QUOTE).collect()),
        b'x' if type_ < 0x80 => Some(
            cp.iter()
                .map(|&c| if c != ' ' as Char && c != '\t' as Char { c | QUOTE } else { c })
                .collect(),
        ),
        b'l' if type_ < 0x80 => Some(nls_change_case(cp, true).unwrap_or_else(|| cp.to_vec())),
        b'u' if type_ < 0x80 => Some(nls_change_case(cp, false).unwrap_or_else(|| cp.to_vec())),
        b'h' | b't' if type_ < 0x80 => match strrchr(cp, '/') {
            None => Some(cp.to_vec()),
            Some(i) => {
                if type_ == 't' as Char {
                    Some(cp[i + 1..].to_vec())
                } else {
                    Some(cp[..i].to_vec())
                }
            }
        },
        b'e' | b'r' if type_ < 0x80 => {
            let mut i = cp.len();
            while i > 0 {
                i -= 1;
                if cp[i] == '/' as Char {
                    break;
                }
                if cp[i] == '.' as Char {
                    return Some(if type_ == 'e' as Char { cp[i + 1..].to_vec() } else { cp[..i].to_vec() });
                }
            }
            Some(if type_ == 'e' as Char { Vec::new() } else { cp.to_vec() })
        }
        _ => None,
    }
}

/// NLSChangeCase: change case of the first character that can be changed.
/// mode true -> lower, false -> upper. Returns None if nothing changed.
pub fn nls_change_case(p: &[Char], lower: bool) -> Option<Str> {
    for (i, &c) in p.iter().enumerate() {
        let c2 = if lower { to_lower(c) } else { to_upper(c) };
        if c2 != c {
            let mut n = p.to_vec();
            n[i] = c2;
            return Some(n);
        }
    }
    None
}
