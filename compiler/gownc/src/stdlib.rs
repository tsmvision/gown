//! Standard imports are pinned to this build. Only the paths listed here
//! are reserved. Files in src/internal and test packages stay private.
//! Compiler-assisted packages also use the tables in sema/packages.rs.

macro_rules! source {
    ($($file:literal),+ $(,)?) => {
        Some(concat!($(include_str!(concat!("../../../src/", $file)), "\n",)+))
    };
}

// An entry with Gown source goes through the ordinary dependency walker.
// Other entries need compiler-defined types, operations or host bindings.
const PACKAGES: &[(&str, Option<&str>)] = &[
    ("bufio", None),
    ("bytes", None),
    ("cmp", None),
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
    ("encoding/hex", None),
    ("encoding/json", None),
    ("encoding/pem", None),
    ("errors", None),
    ("flag", source!("flag/flag.gown", "flag/float.gown")),
    ("fmt", None),
    ("hash", source!("hash/hash.gown")),
    ("hash/adler32", source!("hash/adler32/adler32.gown")),
    ("hash/crc32", source!("hash/crc32/crc32.gown")),
    ("hash/crc64", source!("hash/crc64/crc64.gown")),
    ("hash/fnv", source!("hash/fnv/fnv.gown")),
    (
        "hash/maphash",
        source!("hash/maphash/maphash.gown", "hash/maphash/hash64.gown"),
    ),
    ("html", None),
    ("io", None),
    (
        "io/fs",
        source!(
            "io/fs/fs.gown",
            "io/fs/readdir.gown",
            "io/fs/file.gown",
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
    (
        "text/template",
        source!(
            "text/template/funcs.gown",
            "text/template/parse.gown",
            "text/template/exec.gown"
        ),
    ),
    ("time", None),
    ("unicode", None),
    ("unicode/utf16", source!("unicode/utf16/utf16.gown")),
    ("unicode/utf8", None),
];

/// Return ordinary standard import paths in lexical order.
pub fn standard_packages() -> impl Iterator<Item = &'static str> {
    PACKAGES.iter().map(|entry| entry.0)
}

pub(crate) fn lookup(path: &str) -> Option<(&'static str, Option<&'static str>)> {
    let i = PACKAGES.binary_search_by_key(&path, |entry| entry.0).ok()?;
    Some(PACKAGES[i])
}

// The host decimal parser and formatter are available only in std.
pub(crate) fn source_for(
    path: &str,
    profile: crate::Profile,
) -> Option<(&'static str, Option<&'static str>)> {
    if path == "flag" && profile == crate::Profile::Alloc {
        return Some(("flag", source!("flag/flag.gown", "flag/alloc.gown")));
    }
    lookup(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_sorted_unique_and_reserved() {
        assert_eq!(include_str!("../../../src/gown.mod").trim(), "module std");
        assert!(PACKAGES.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for path in standard_packages() {
            assert!(!crate::is_local_package_path(path));
            assert!(!path.split('/').any(|part| part == "internal"));
        }
        assert!(lookup("testing").is_none());
    }
}
