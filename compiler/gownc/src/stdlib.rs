//! Standard imports are pinned to this build. Only the paths listed here
//! are reserved. Files in src/internal and test packages stay private.
//! Compiler-assisted packages also use the tables in sema/packages.rs.

/// The compiler parses package fragments as one source. Keep their original
/// names and byte boundaries for diagnostics without storing the text twice.
#[derive(PartialEq, Eq)]
pub struct StandardSource {
    pub(crate) joined: &'static str,
    pub(crate) parts: &'static [(&'static str, usize)],
}

impl std::fmt::Debug for StandardSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.parts.iter().map(|p| p.0))
            .finish()
    }
}

impl StandardSource {
    /// Resolve a package span to a source path, original text and file-local span.
    pub fn location(&self, mut pos: crate::Span) -> (&'static str, &'static str, crate::Span) {
        let mut start = 0;
        for (i, &(path, size)) in self.parts.iter().enumerate() {
            let text = &self.joined[start..start + size];
            // The macro separates files with a newline, even after an
            // unterminated last line. Byte lengths also preserve Unicode.
            let lines = text.bytes().filter(|&c| c == b'\n').count() + 1;
            if pos.line <= lines || i + 1 == self.parts.len() {
                pos.line = pos.line.min(lines);
                return (path, text, pos);
            }
            pos.line -= lines;
            start += size + 1;
        }
        unreachable!("a bundled package always contains a source file")
    }
}

type Entry = (&'static str, Option<&'static StandardSource>);

// include_str! resolves relative to the invocation. The compiler-assisted
// tables live in sema/, one level below this catalog. Keep both paths
// relative so direct rustc builds and Cargo include the same sources.
macro_rules! standard_source {
    ($($file:literal),+ $(,)?) => {
        $crate::stdlib::standard_source!(@join "../../../../src/", ""; $($file),+)
    };
    (@part $base:literal, $file:literal) => {
        (concat!("src/", $file), include_str!(concat!($base, $file)).len())
    };
    (@join $base:literal, $tail:literal; $first:literal $(, $rest:literal)*) => {{
        const SOURCE: $crate::StandardSource = $crate::StandardSource {
            joined: concat!(
                include_str!(concat!($base, $first)),
                $("\n", include_str!(concat!($base, $rest)),)*
                $tail
            ),
            parts: &[
                $crate::stdlib::standard_source!(@part $base, $first),
                $($crate::stdlib::standard_source!(@part $base, $rest)),*
            ],
        };
        &SOURCE
    }};
}
pub(crate) use standard_source;

macro_rules! source {
    ($($file:literal),+ $(,)?) => {
        Some(standard_source!(@join "../../../src/", "\n"; $($file),+))
    };
}

// An entry with Gown source goes through the ordinary dependency walker.
// Other entries need compiler-defined types, operations or host bindings.
const PACKAGES: &[Entry] = &[
    (
        "archive/tar",
        source!(
            "archive/tar/common.gown",
            "archive/tar/format.gown",
            "archive/tar/writer.gown",
            "archive/tar/reader.gown",
        ),
    ),
    (
        "archive/zip",
        source!(
            "archive/zip/zip.gown",
            "archive/zip/open.gown",
            "archive/zip/struct.gown",
            "archive/zip/reader.gown",
            "archive/zip/zip64.gown",
            "archive/zip/member.gown",
            "archive/zip/fields.gown",
            "archive/zip/directory.gown",
            "archive/zip/writer.gown",
        ),
    ),
    ("bufio", None),
    ("bytes", None),
    ("cmp", None),
    ("compress/bzip2", None),
    ("compress/flate", None),
    ("compress/gzip", None),
    ("compress/lzw", None),
    ("compress/zlib", None),
    ("container/heap", source!("container/heap/heap.gown")),
    ("container/list", source!("container/list/list.gown")),
    ("container/ring", source!("container/ring/ring.gown")),
    ("context", None),
    ("database/sql", None),
    ("embed", source!("embed/embed.gown", "embed/open.gown")),
    ("encoding", source!("encoding/encoding.gown")),
    ("encoding/ascii85", None),
    ("encoding/asn1", None),
    ("encoding/base32", None),
    ("encoding/base64", None),
    ("encoding/binary", None),
    ("encoding/csv", None),
    ("encoding/gob", None),
    ("encoding/hex", None),
    ("encoding/json", None),
    (
        "encoding/json/jsontext",
        source!(
            "encoding/json/jsontext/quote.gown",
            "encoding/json/jsontext/value.gown",
            "encoding/json/jsontext/canonical.gown",
            "internal/unhex.gown"
        ),
    ),
    ("encoding/json/v2", source!("encoding/json/v2/arshal.gown")),
    ("encoding/pem", None),
    (
        "encoding/xml",
        source!("encoding/xml/xml.gown", "encoding/xml/tokens.gown"),
    ),
    ("errors", None),
    ("flag", source!("flag/flag.gown", "flag/float.gown")),
    ("fmt", None),
    ("hash", source!("hash/hash.gown")),
    (
        "hash/adler32",
        source!("hash/adler32/adler32.gown", "hash/adler32/update.gown"),
    ),
    (
        "hash/crc32",
        source!("hash/crc32/crc32.gown", "hash/crc32/update.gown"),
    ),
    ("hash/crc64", source!("hash/crc64/crc64.gown")),
    ("hash/fnv", source!("hash/fnv/fnv.gown")),
    (
        "hash/maphash",
        source!("hash/maphash/maphash.gown", "hash/maphash/hash64.gown"),
    ),
    ("html", None),
    ("html/template", source!("html/template/escape.gown")),
    (
        "image",
        source!(
            "image/geom.gown",
            "image/image.gown",
            "image/rgba.gown",
            "image/gray.gown",
            "image/names.gown",
            "image/paletted.gown",
            "image/ycbcr.gown",
            "image/config.gown",
        ),
    ),
    (
        "image/color",
        source!(
            "image/color/color.gown",
            "image/color/model.gown",
            "image/color/ycbcr.gown",
            "image/color/palette.gown",
        ),
    ),
    (
        "image/color/palette",
        source!("image/color/palette/palette.gown"),
    ),
    (
        "image/draw",
        source!("image/draw/draw.gown", "image/draw/floyd.gown"),
    ),
    (
        "image/gif",
        source!(
            "image/gif/reader.gown",
            "image/gif/frame.gown",
            "image/gif/animation.gown",
            "image/gif/writer.gown",
            "image/gif/encode.gown"
        ),
    ),
    (
        "image/jpeg",
        source!(
            "image/jpeg/reader.gown",
            "image/jpeg/dct.gown",
            "image/jpeg/huffman.gown",
            "image/jpeg/scan.gown",
            "image/jpeg/decode.gown",
            "image/jpeg/tables.gown",
            "image/jpeg/writer.gown"
        ),
    ),
    (
        "image/png",
        source!(
            "image/png/reader.gown",
            "image/png/paeth.gown",
            "image/png/decode.gown",
            "image/png/writer.gown",
            "image/png/palette.gown"
        ),
    ),
    ("io", None),
    (
        "io/fs",
        source!(
            "io/fs/fs.gown",
            "io/fs/readdir.gown",
            "io/fs/file.gown",
            "io/fs/stat.gown",
            "io/fs/glob.gown",
            "io/fs/walk.gown",
            "internal/fs-path.gown"
        ),
    ),
    ("io/ioutil", source!("io/ioutil/ioutil.gown")),
    ("iter", None),
    ("log", None),
    ("maps", None),
    ("math", None),
    ("math/bits", None),
    ("mime", None),
    (
        "mime/multipart",
        source!(
            "mime/multipart/multipart.gown",
            "internal/mime-token.gown",
            "mime/multipart/disposition.gown"
        ),
    ),
    ("net", None),
    ("net/http", None),
    ("net/http/httptest", None),
    ("net/url", None),
    ("os", None),
    ("path", None),
    ("path/filepath", None),
    ("reflect", None),
    (
        "regexp",
        source!(
            "regexp/regexp.gown",
            "regexp/parse.gown",
            "regexp/compile.gown",
            "regexp/exec.gown",
            "regexp/find.gown",
            "regexp/submatch.gown",
            "regexp/names.gown",
            "regexp/replace.gown"
        ),
    ),
    ("regexp/syntax", source!("regexp/syntax/prog.gown")),
    ("slices", None),
    ("sort", source!("sort/sort.gown", "sort/interface.gown")),
    ("strconv", None),
    // The record types use the package graph. The reader and the existing
    // free functions still have compiler-assisted signatures.
    (
        "strings",
        source!(
            "strings/builder.gown",
            "strings/replacer.gown",
            "internal/utf8.gown"
        ),
    ),
    ("sync", None),
    ("sync/atomic", None),
    (
        "testing",
        source!(
            "testing/testing.gown",
            "testing/flags.gown",
            "testing/helper.gown",
            "testing/cleanup.gown"
        ),
    ),
    ("text/scanner", source!("text/scanner/scanner.gown")),
    ("text/tabwriter", None),
    (
        "text/template",
        source!(
            "text/template/funcs.gown",
            "text/template/parse.gown",
            "text/template/exec.gown"
        ),
    ),
    (
        "text/template/parse",
        source!(
            "text/template/parse/node.gown",
            "text/template/parse/lex.gown"
        ),
    ),
    ("time", source!("time/parseerror.gown")),
    ("time/tzdata", None),
    ("unicode", None),
    ("unicode/utf16", source!("unicode/utf16/utf16.gown")),
    ("unicode/utf8", None),
];

/// Return ordinary standard import paths in lexical order.
pub fn standard_packages() -> impl Iterator<Item = &'static str> {
    PACKAGES.iter().map(|entry| entry.0)
}

// The versioned standard import still declares package json. Keep
// provider paths bound to their final component.
pub(crate) fn package_name(path: &str) -> &str {
    match path {
        "encoding/json/v2" => "json",
        _ => path.rsplit('/').next().unwrap(),
    }
}

pub(crate) fn lookup(path: &str) -> Option<Entry> {
    let i = PACKAGES.binary_search_by_key(&path, |entry| entry.0).ok()?;
    Some(PACKAGES[i])
}

// The host decimal parser and formatter are available only in std.
pub(crate) fn source_for(path: &str, profile: crate::Profile) -> Option<Entry> {
    if path == "archive/zip" && profile == crate::Profile::Alloc {
        return Some((
            "archive/zip",
            source!(
                "archive/zip/zip.gown",
                "archive/zip/struct.gown",
                "archive/zip/reader.gown",
                "archive/zip/zip64.gown",
                "archive/zip/member.gown",
                "archive/zip/fields.gown",
                "archive/zip/directory.gown",
                "archive/zip/writer.gown",
            ),
        ));
    }
    // Canonical numbers use the std decimal parser and formatter.
    if path == "encoding/json/jsontext" && profile == crate::Profile::Alloc {
        return Some((
            "encoding/json/jsontext",
            source!(
                "encoding/json/jsontext/quote.gown",
                "encoding/json/jsontext/value.gown",
                "internal/unhex.gown"
            ),
        ));
    }
    if path == "flag" && profile == crate::Profile::Alloc {
        return Some(("flag", source!("flag/flag.gown", "flag/alloc.gown")));
    }
    lookup(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locate_fragments_by_utf8_bytes_and_inserted_newlines() {
        const SOURCE: StandardSource = StandardSource {
            joined: "one π\n한글\nsecond\n\nthird\n",
            parts: &[("first", "one π\n한글".len()), ("middle", 7), ("last", 5)],
        };
        for (global, file, local, text) in [
            (2, "first", 2, "one π\n한글"),
            (3, "middle", 1, "second\n"),
            (4, "middle", 2, "second\n"),
            (5, "last", 1, "third"),
            (6, "last", 1, "third"),
        ] {
            let (path, body, at) = SOURCE.location(crate::Span {
                line: global,
                column: 8,
            });
            assert_eq!((path, body, at.line, at.column), (file, text, local, 8));
        }
    }

    #[test]
    fn catalog_locations_include_the_selected_profile() {
        for (profile, file) in [
            (crate::Profile::Alloc, "src/flag/alloc.gown"),
            (crate::Profile::Std, "src/flag/float.gown"),
        ] {
            let source = source_for("flag", profile).unwrap().1.unwrap();
            let (path, _, at) = source.location(crate::Span {
                line: crate::source_lines(include_str!("../../../src/flag/flag.gown")) + 1,
                column: 1,
            });
            assert_eq!((path, at.line), (file, 1));
        }
    }

    #[test]
    fn catalog_is_sorted_unique_and_reserved() {
        assert_eq!(include_str!("../../../src/gown.mod").trim(), "module std");
        assert!(PACKAGES.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for path in standard_packages() {
            assert!(!crate::is_local_package_path(path));
            assert!(!path.split('/').any(|part| part == "internal"));
        }
        assert!(lookup("testing").is_some());
    }
}
