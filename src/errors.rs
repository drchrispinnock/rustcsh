// Generated from sh.err.c. Error ids and message formats.
#![allow(dead_code)]

pub const ERR_SYNTAX: u32 = 0;
pub const ERR_NOTALLOWED: u32 = 1;
pub const ERR_WTOOLONG: u32 = 2;
pub const ERR_LTOOLONG: u32 = 3;
pub const ERR_DOLZERO: u32 = 4;
pub const ERR_INCBR: u32 = 5;
pub const ERR_EXPORD: u32 = 6;
pub const ERR_BADMOD: u32 = 7;
pub const ERR_SUBSCRIPT: u32 = 8;
pub const ERR_BADNUM: u32 = 9;
pub const ERR_NOMORE: u32 = 10;
pub const ERR_FILENAME: u32 = 11;
pub const ERR_GLOB: u32 = 12;
pub const ERR_COMMAND: u32 = 13;
pub const ERR_TOOFEW: u32 = 14;
pub const ERR_TOOMANY: u32 = 15;
pub const ERR_DANGER: u32 = 16;
pub const ERR_EMPTYIF: u32 = 17;
pub const ERR_IMPRTHEN: u32 = 18;
pub const ERR_NOPAREN: u32 = 19;
pub const ERR_NOTFOUND: u32 = 20;
pub const ERR_MASK: u32 = 21;
pub const ERR_LIMIT: u32 = 22;
pub const ERR_TOOLARGE: u32 = 23;
pub const ERR_SCALEF: u32 = 24;
pub const ERR_UNDVAR: u32 = 25;
pub const ERR_DEEP: u32 = 26;
pub const ERR_BADSIG: u32 = 27;
pub const ERR_UNKSIG: u32 = 28;
pub const ERR_VARBEGIN: u32 = 29;
pub const ERR_VARTOOLONG: u32 = 30;
pub const ERR_VARALNUM: u32 = 31;
pub const ERR_JOBCONTROL: u32 = 32;
pub const ERR_EXPRESSION: u32 = 33;
pub const ERR_NOHOMEDIR: u32 = 34;
pub const ERR_CANTCHANGE: u32 = 35;
pub const ERR_NULLCOM: u32 = 36;
pub const ERR_ASSIGN: u32 = 37;
pub const ERR_UNKNOWNOP: u32 = 38;
pub const ERR_AMBIG: u32 = 39;
pub const ERR_EXISTS: u32 = 40;
pub const ERR_ARGC: u32 = 41;
pub const ERR_INTR: u32 = 42;
pub const ERR_RANGE: u32 = 43;
pub const ERR_OVERFLOW: u32 = 44;
pub const ERR_NOSUCHJOB: u32 = 45;
pub const ERR_TERMINAL: u32 = 46;
pub const ERR_NOTWHILE: u32 = 47;
pub const ERR_NOPROC: u32 = 48;
pub const ERR_NOMATCH: u32 = 49;
pub const ERR_MISSING: u32 = 50;
pub const ERR_UNMATCHED: u32 = 51;
pub const ERR_NOMEM: u32 = 52;
pub const ERR_PIPE: u32 = 53;
pub const ERR_SYSTEM: u32 = 54;
pub const ERR_STRING: u32 = 55;
pub const ERR_JOBS: u32 = 56;
pub const ERR_JOBARGS: u32 = 57;
pub const ERR_JOBCUR: u32 = 58;
pub const ERR_JOBPREV: u32 = 59;
pub const ERR_JOBPAT: u32 = 60;
pub const ERR_NESTING: u32 = 61;
pub const ERR_JOBCTRLSUB: u32 = 62;
pub const ERR_SYNC: u32 = 63;
pub const ERR_STOPPED: u32 = 64;
pub const ERR_NODIR: u32 = 65;
pub const ERR_EMPTY: u32 = 66;
pub const ERR_BADDIR: u32 = 67;
pub const ERR_DIRUS: u32 = 68;
pub const ERR_HFLAG: u32 = 69;
pub const ERR_NOTLOGIN: u32 = 70;
pub const ERR_DIV0: u32 = 71;
pub const ERR_MOD0: u32 = 72;
pub const ERR_BADSCALE: u32 = 73;
pub const ERR_SUSPLOG: u32 = 74;
pub const ERR_UNKUSER: u32 = 75;
pub const ERR_NOHOME: u32 = 76;
pub const ERR_HISTUS: u32 = 77;
pub const ERR_SPDOLLT: u32 = 78;
pub const ERR_NEWLINE: u32 = 79;
pub const ERR_SPSTAR: u32 = 80;
pub const ERR_DIGIT: u32 = 81;
pub const ERR_VARILL: u32 = 82;
pub const ERR_NLINDEX: u32 = 83;
pub const ERR_EXPOVFL: u32 = 84;
pub const ERR_VARSYN: u32 = 85;
pub const ERR_BADBANG: u32 = 86;
pub const ERR_NOSUBST: u32 = 87;
pub const ERR_BADSUBST: u32 = 88;
pub const ERR_LHS: u32 = 89;
pub const ERR_RHSLONG: u32 = 90;
pub const ERR_BADBANGMOD: u32 = 91;
pub const ERR_MODFAIL: u32 = 92;
pub const ERR_SUBOVFL: u32 = 93;
pub const ERR_BADBANGARG: u32 = 94;
pub const ERR_NOSEARCH: u32 = 95;
pub const ERR_NOEVENT: u32 = 96;
pub const ERR_TOOMANYRP: u32 = 97;
pub const ERR_TOOMANYLP: u32 = 98;
pub const ERR_BADPLP: u32 = 99;
pub const ERR_MISRED: u32 = 100;
pub const ERR_OUTRED: u32 = 101;
pub const ERR_REDPAR: u32 = 102;
pub const ERR_INRED: u32 = 103;
pub const ERR_BADPLPS: u32 = 104;
pub const ERR_ALIASLOOP: u32 = 105;
pub const ERR_NOWATCH: u32 = 106;
pub const ERR_NOSCHED: u32 = 107;
pub const ERR_SCHEDUSAGE: u32 = 108;
pub const ERR_SCHEDEV: u32 = 109;
pub const ERR_SCHEDCOM: u32 = 110;
pub const ERR_SCHEDTIME: u32 = 111;
pub const ERR_SCHEDREL: u32 = 112;
pub const ERR_TCNOSTR: u32 = 113;
pub const ERR_SETTCUS: u32 = 114;
pub const ERR_TCCAP: u32 = 115;
pub const ERR_TCPARM: u32 = 116;
pub const ERR_TCARGS: u32 = 117;
pub const ERR_TCNARGS: u32 = 118;
pub const ERR_TCUSAGE: u32 = 119;
pub const ERR_ARCH: u32 = 120;
pub const ERR_HISTLOOP: u32 = 121;
pub const ERR_FILEINQ: u32 = 122;
pub const ERR_SELOVFL: u32 = 123;
pub const ERR_TCSHUSAGE: u32 = 124;
pub const ERR_COMPCOM: u32 = 125;
pub const ERR_COMPINV: u32 = 126;
pub const ERR_COMPMIS: u32 = 127;
pub const ERR_COMPINC: u32 = 128;
pub const ERR_MFLAG: u32 = 129;
pub const ERR_ULIMUS: u32 = 130;
pub const ERR_READONLY: u32 = 131;
pub const ERR_BADJOB: u32 = 132;
pub const ERR_INVALID: u32 = 133;
pub const ERR_BADCOLORVAR: u32 = 134;
pub const ERR_EOF: u32 = 135;
pub const ERR_UNAVAILABLE: u32 = 136;
pub const ERR_NAME: u32 = 0x1000_0000;
pub const ERR_SILENT: u32 = 0x2000_0000;
pub const ERR_OLD: u32 = 0x4000_0000;
pub const ERR_INTERRUPT: u32 = 0x8000_0000;
pub const ERR_FLAGS: u32 = 0xF000_0000;

pub static ELST: [&str; 137] = [
    /* ERR_SYNTAX */ "Syntax Error",
    /* ERR_NOTALLOWED */ "%s is not allowed",
    /* ERR_WTOOLONG */ "Word too long",
    /* ERR_LTOOLONG */ "$< line too long",
    /* ERR_DOLZERO */ "No file for $0",
    /* ERR_INCBR */ "Incomplete [] modifier",
    /* ERR_EXPORD */ "$ expansion must end before ]",
    /* ERR_BADMOD */ "Bad : modifier in $ '%c'",
    /* ERR_SUBSCRIPT */ "Subscript error",
    /* ERR_BADNUM */ "Badly formed number",
    /* ERR_NOMORE */ "No more words",
    /* ERR_FILENAME */ "Missing file name",
    /* ERR_GLOB */ "Internal glob error",
    /* ERR_COMMAND */ "Command not found",
    /* ERR_TOOFEW */ "Too few arguments",
    /* ERR_TOOMANY */ "Too many arguments",
    /* ERR_DANGER */ "Too dangerous to alias that",
    /* ERR_EMPTYIF */ "Empty if",
    /* ERR_IMPRTHEN */ "Improper then",
    /* ERR_NOPAREN */ "Words not parenthesized",
    /* ERR_NOTFOUND */ "%s not found",
    /* ERR_MASK */ "Improper mask",
    /* ERR_LIMIT */ "No such limit",
    /* ERR_TOOLARGE */ "Argument too large",
    /* ERR_SCALEF */ "Improper or unknown scale factor",
    /* ERR_UNDVAR */ "Undefined variable",
    /* ERR_DEEP */ "Directory stack not that deep",
    /* ERR_BADSIG */ "Bad signal number",
    /* ERR_UNKSIG */ "Unknown signal; kill -l lists signals",
    /* ERR_VARBEGIN */ "Variable name must begin with a letter",
    /* ERR_VARTOOLONG */ "Variable name too long",
    /* ERR_VARALNUM */ "Variable name must contain alphanumeric characters",
    /* ERR_JOBCONTROL */ "No job control in this shell",
    /* ERR_EXPRESSION */ "Expression Syntax",
    /* ERR_NOHOMEDIR */ "No home directory",
    /* ERR_CANTCHANGE */ "Can't change to home directory",
    /* ERR_NULLCOM */ "Invalid null command",
    /* ERR_ASSIGN */ "Assignment missing expression",
    /* ERR_UNKNOWNOP */ "Unknown operator",
    /* ERR_AMBIG */ "Ambiguous",
    /* ERR_EXISTS */ "%s: File exists",
    /* ERR_ARGC */ "Argument for -c ends in backslash",
    /* ERR_INTR */ "Interrupted",
    /* ERR_RANGE */ "Subscript out of range",
    /* ERR_OVERFLOW */ "Line overflow",
    /* ERR_NOSUCHJOB */ "No such job",
    /* ERR_TERMINAL */ "Can't from terminal",
    /* ERR_NOTWHILE */ "Not in while/foreach",
    /* ERR_NOPROC */ "No more processes",
    /* ERR_NOMATCH */ "No match",
    /* ERR_MISSING */ "Missing '%c'",
    /* ERR_UNMATCHED */ "Unmatched '%c'",
    /* ERR_NOMEM */ "Out of memory",
    /* ERR_PIPE */ "Can't make pipe",
    /* ERR_SYSTEM */ "%s: %s",
    /* ERR_STRING */ "%s",
    /* ERR_JOBS */ "Usage: jobs [ -lZ ]",
    /* ERR_JOBARGS */ "Arguments should be jobs or process id's",
    /* ERR_JOBCUR */ "No current job",
    /* ERR_JOBPREV */ "No previous job",
    /* ERR_JOBPAT */ "No job matches pattern",
    /* ERR_NESTING */ "Fork nesting > %d; maybe `...` loop",
    /* ERR_JOBCTRLSUB */ "No job control in subshells",
    /* ERR_SYNC */ "Sync fault: Process %d not found",
    /* ERR_STOPPED */ "%sThere are suspended jobs",
    /* ERR_NODIR */ "No other directory",
    /* ERR_EMPTY */ "Directory stack empty",
    /* ERR_BADDIR */ "Bad directory",
    /* ERR_DIRUS */ "Usage: %s [-%s]%s",
    /* ERR_HFLAG */ "No operand for -h flag",
    /* ERR_NOTLOGIN */ "Not a login shell",
    /* ERR_DIV0 */ "Division by 0",
    /* ERR_MOD0 */ "Mod by 0",
    /* ERR_BADSCALE */ "Bad scaling; did you mean \"%s\"?",
    /* ERR_SUSPLOG */ "Can't suspend a login shell (yet)",
    /* ERR_UNKUSER */ "Unknown user: %s",
    /* ERR_NOHOME */ "No $home variable set",
    /* ERR_HISTUS */ "Usage: history [-%s] [# number of events]",
    /* ERR_SPDOLLT */ "$ or ! not allowed with $%%, $# or $?",
    /* ERR_NEWLINE */ "Newline in variable name",
    /* ERR_SPSTAR */ "* not allowed with $# or $?",
    /* ERR_DIGIT */ "$?<digit> or $#<digit> not allowed",
    /* ERR_VARILL */ "Illegal variable name",
    /* ERR_NLINDEX */ "Newline in variable index",
    /* ERR_EXPOVFL */ "Expansion buffer overflow",
    /* ERR_VARSYN */ "Variable syntax",
    /* ERR_BADBANG */ "Bad ! form",
    /* ERR_NOSUBST */ "No previous substitute",
    /* ERR_BADSUBST */ "Bad substitute",
    /* ERR_LHS */ "No previous left hand side",
    /* ERR_RHSLONG */ "Right hand side too long",
    /* ERR_BADBANGMOD */ "Bad ! modifier: '%c'",
    /* ERR_MODFAIL */ "Modifier failed",
    /* ERR_SUBOVFL */ "Substitution buffer overflow",
    /* ERR_BADBANGARG */ "Bad ! arg selector",
    /* ERR_NOSEARCH */ "No prev search",
    /* ERR_NOEVENT */ "%s: Event not found",
    /* ERR_TOOMANYRP */ "Too many )'s",
    /* ERR_TOOMANYLP */ "Too many ('s",
    /* ERR_BADPLP */ "Badly placed (",
    /* ERR_MISRED */ "Missing name for redirect",
    /* ERR_OUTRED */ "Ambiguous output redirect",
    /* ERR_REDPAR */ "Can't << within ()'s",
    /* ERR_INRED */ "Ambiguous input redirect",
    /* ERR_BADPLPS */ "Badly placed ()'s",
    /* ERR_ALIASLOOP */ "Alias loop",
    /* ERR_NOWATCH */ "No $watch variable set",
    /* ERR_NOSCHED */ "No scheduled events",
    /* ERR_SCHEDUSAGE */ "Usage: sched -<item#>.\nUsage: sched [+]hh:mm <command>",
    /* ERR_SCHEDEV */ "Not that many scheduled events",
    /* ERR_SCHEDCOM */ "No command to run",
    /* ERR_SCHEDTIME */ "Invalid time for event",
    /* ERR_SCHEDREL */ "Relative time inconsistent with am/pm",
    /* ERR_TCNOSTR */ "Out of termcap string space",
    /* ERR_SETTCUS */ "Usage: settc %s [yes|no]",
    /* ERR_TCCAP */ "Unknown capability `%s'",
    /* ERR_TCPARM */ "Unknown termcap parameter '%%%c'",
    /* ERR_TCARGS */ "Too many arguments for `%s' (%d)",
    /* ERR_TCNARGS */ "`%s' requires %d arguments",
    /* ERR_TCUSAGE */ "Usage: echotc [-v|-s] [<capability> [<args>]]",
    /* ERR_ARCH */ "%s: %s. Binary file not executable",
    /* ERR_HISTLOOP */ "!# History loop",
    /* ERR_FILEINQ */ "Malformed file inquiry",
    /* ERR_SELOVFL */ "Selector overflow",
    /* ERR_TCSHUSAGE */ "Unknown option: `-%s'\nUsage: %s [ -bcdefilmnqstvVxX ] [ argument ... ]",
    /* ERR_COMPCOM */ "\nInvalid completion: \"%s\"",
    /* ERR_COMPINV */ "\nInvalid %s: '%c'",
    /* ERR_COMPMIS */ "\nMissing separator '%c' after %s \"%s\"",
    /* ERR_COMPINC */ "\nIncomplete %s: \"%s\"",
    /* ERR_MFLAG */ "No operand for -m flag",
    /* ERR_ULIMUS */ "Usage: unlimit [-fh] [limits]",
    /* ERR_READONLY */ "$%S is read-only",
    /* ERR_BADJOB */ "No such job (badjob)",
    /* ERR_INVALID */ "Unknown Error",
    /* ERR_BADCOLORVAR */ "Unknown %s color variable '%c%c'",
    /* ERR_EOF */ "Unexpected end of file",
    /* ERR_UNAVAILABLE */ "%s: Feature is not available for this platform",
];
