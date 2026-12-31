//! LLVM line tables for entry package functions. Keep byte columns and
//! translate combined source lines back to file-relative positions.
use super::*;
use crate::Span;

fn escape(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        if (32..127).contains(&b) && b != b'"' && b != b'\\' {
            out.push(char::from(b));
        } else {
            write!(out, "\\{b:02X}").unwrap();
        }
    }
    out
}

pub(super) struct Lines {
    pub(super) metadata: String,
    files: Vec<(usize, usize, usize)>,
    scope: usize,
    first: usize,
    end: usize,
    next: usize,
}
impl Lines {
    pub(super) fn new(sources: &[(&str, &str)]) -> Self {
        let mut result = Self {
            metadata: String::new(),
            files: vec![],
            scope: 0,
            first: 0,
            end: 0,
            next: 10,
        };
        if sources.is_empty() {
            return result;
        }
        let format = if cfg!(windows) {
            "CodeView"
        } else {
            "Dwarf Version"
        };
        let version = if cfg!(windows) { 1 } else { 4 };
        let m = &mut result.metadata;
        m.push_str("!llvm.dbg.cu = !{!0}\n!llvm.module.flags = !{!1, !2}\n");
        m.push_str("!0 = distinct !DICompileUnit(language: DW_LANG_C11, file: !10, producer: \"Gown\", isOptimized: false, runtimeVersion: 0, emissionKind: LineTablesOnly)\n");
        m.push_str("!1 = !{i32 2, !\"Debug Info Version\", i32 3}\n");
        writeln!(m, "!2 = !{{i32 2, !\"{format}\", i32 {version}}}").unwrap();
        m.push_str("!3 = !DISubroutineType(types: !4)\n!4 = !{}\n");
        let mut base = 0;
        for (name, src) in sources {
            let end = base + crate::source_lines(src);
            let id = result.next;
            result.next += 1;
            result.files.push((base, end, id));
            writeln!(
                m,
                "!{id} = !DIFile(filename: \"{}\", directory: \"\")",
                escape(name)
            )
            .unwrap();
            base = end;
        }
        result
    }

    pub(super) fn begin(&mut self, f: &Function) -> String {
        self.scope = 0;
        let Some(at)=f.source else{return String::new()};
        let Some(&(base,end,file))=self.files.iter().find(|(first,last,_)| *first<at.line && at.line<=*last) else{return String::new()};
        self.scope = self.next;
        self.next += 1;
        self.first = base;
        self.end = end;
        let n = at.line - base;
        let scope = self.scope;
        writeln!(self.metadata,"!{scope} = distinct !DISubprogram(name: \"{}\", scope: !{file}, file: !{file}, line: {n}, type: !3, scopeLine: {n}, spFlags: DISPFlagDefinition, unit: !0)",escape(&f.name)).unwrap();
        format!(" !dbg !{scope}")
    }

    pub(super) fn instruction(&mut self, out: &mut String, ir: &str, at: Span) {
        if self.scope == 0 {
            writeln!(out, "  {ir}").unwrap();
            return;
        }
        let id = self.next;
        self.next += 1;
        let line = if at.line > self.first && at.line <= self.end {
            at.line - self.first
        } else {
            0
        };
        let col = at.column.min(65535);
        writeln!(
            self.metadata,
            "!{id} = !DILocation(line: {line}, column: {col}, scope: !{})",
            self.scope
        )
        .unwrap();
        out.push_str("  ");
        for part in ir.split('\n') {
            out.push_str(part);
            let s = part.trim();
            if !s.is_empty() && !s.ends_with(':') && !s.starts_with(';') {
                write!(out, ", !dbg !{id}").unwrap();
            }
            out.push('\n');
        }
    }
}
