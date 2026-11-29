use bindgen::callbacks::IntKind;
use bindgen::callbacks::ParseCallbacks;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::PathBuf;
use std::{env, fs};

#[derive(Debug)]
struct Callbacks;

impl ParseCallbacks for Callbacks {
    fn int_macro(&self, name: &str, _value: i64) -> Option<IntKind> {
        match name {
            "MDB_SUCCESS"
            | "MDB_KEYEXIST"
            | "MDB_NOTFOUND"
            | "MDB_PAGE_NOTFOUND"
            | "MDB_CORRUPTED"
            | "MDB_PANIC"
            | "MDB_VERSION_MISMATCH"
            | "MDB_INVALID"
            | "MDB_MAP_FULL"
            | "MDB_DBS_FULL"
            | "MDB_READERS_FULL"
            | "MDB_TLS_FULL"
            | "MDB_TXN_FULL"
            | "MDB_CURSOR_FULL"
            | "MDB_PAGE_FULL"
            | "MDB_MAP_RESIZED"
            | "MDB_INCOMPATIBLE"
            | "MDB_BAD_RSLOT"
            | "MDB_BAD_TXN"
            | "MDB_BAD_VALSIZE"
            | "MDB_BAD_DBI"
            | "MDB_LAST_ERRCODE" => Some(IntKind::Int),
            _ => Some(IntKind::UInt),
        }
    }
}

pub fn generate() {
    let mut lmdb = PathBuf::from(&env::var("CARGO_MANIFEST_DIR").unwrap());
    lmdb.push("lmdb");
    lmdb.push("libraries");
    lmdb.push("liblmdb");

    let mut out_path = PathBuf::from(&env::var("CARGO_MANIFEST_DIR").unwrap());
    out_path.push("src");

    let bindings = bindgen::Builder::default()
        .header(lmdb.join("lmdb.h").to_string_lossy())
        .whitelist_var("^(MDB|mdb)_.*")
        .whitelist_type("^(MDB|mdb)_.*")
        .whitelist_function("^(MDB|mdb)_.*")
        .size_t_is_usize(true)
        .ctypes_prefix("::libc")
        .blacklist_item("mode_t")
        .blacklist_item("mdb_mode_t")
        .blacklist_item("mdb_filehandle_t")
        .parse_callbacks(Box::new(Callbacks {}))
        .layout_tests(false)
        .prepend_enum_name(false)
        .rustfmt_bindings(true)
        .generate()
        .expect("Unable to generate bindings");

    // Bindgen 0.53 has no callback for a function's linker name.
    let mut public = BTreeMap::new();
    for line in include_str!("native/prefix.h")
        .lines()
        .take_while(|s| *s != "/* C-only helpers */")
    {
        if line.starts_with("#define ") {
            let fields: Vec<_> = line.split_whitespace().collect();
            assert_eq!(fields.len(), 3);
            assert_eq!(fields[2], format!("pants_lmdb_{}", fields[1]));
            assert!(public.insert(fields[1], fields[2]).is_none());
        }
    }

    let mut output = String::new();
    for line in bindings.to_string().lines() {
        let decl = line.trim_start();
        // Let bindgen inspect system typedefs (notably Darwin size_t) when
        // deriving Copy, Clone and Debug, then omit their private aliases.
        if decl.starts_with("pub type __") {
            continue;
        }
        if decl.starts_with("pub fn ") {
            let name = decl[7..].split('(').next().unwrap();
            let symbol = public
                .remove(name)
                .expect("unknown or duplicate LMDB binding");
            writeln!(
                output,
                "{}#[link_name = \"{}\"]",
                &line[..line.len() - decl.len()],
                symbol
            )
            .unwrap();
        }
        assert!(!decl.starts_with("pub static "), "unmapped foreign data");
        writeln!(output, "{}", line).unwrap();
    }
    assert!(
        public.is_empty(),
        "missing bindings for {:?}",
        public.keys()
    );
    fs::write(out_path.join("bindings.rs"), output).expect("Couldn't write bindings!");
}
