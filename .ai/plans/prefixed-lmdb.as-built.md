# Prefixed LMDB verification

The imported subtree matches upstream tree `34237e5858580ddd899b0f8f8ab857b3419fa744` at Mozilla LMDB revision `b7df2cac50fb41e8bd16aab4cc5fd167be9e032a`. The fork baseline is `6ae7a552aa2c932c3ddf652a68cdde2fed547cbc`. Compare with `git rev-parse HEAD:lmdb-sys/lmdb/libraries/liblmdb`.

## Native ownership

The default objects define 56 public functions and 13 C helpers. Compiling upstream with `-DMDB_DEBUG=3` identified three additional external functions, `mdb_cursor_chk`, `mdb_dkey` and `mdb_page_list`. The checked map covers all 72. On each Unix target the audit compared the globals and imports in Cargo's two actual objects with separate compilations of the pristine inputs under identical compiler flags. The ordinary mdb object references all 13 helpers.

On macOS arm64, two fresh target directories exercised the default build. One had a discoverable liblmdb.pc pointing to an unprefixed archive built from upstream. The other set PKG_CONFIG to a nonexistent executable. Both executables reported legacy 0.9.24 and heed 0.9.70, passed write/close/reopen, copied and reopened the legacy database, and checked the legacy reader table. The baseline with the identical probe reported 0.9.24 through **both** bindings and failed the heed version assertion.

Apple ld assigned the fork's functions to object 136 (mdb.o in liblmdb_sys) and heed's to object 144 (mdb.o in liblmdb_master_sys) in both maps. In the system-LMDB-present executable, otool showed these direct branches.

| Rust caller | Native callee | Call address |
| --- | --- | --- |
| Probe main | pants_lmdb_mdb_version | 0x10000723c |
| heed::lmdb_version | mdb_version | 0x1000301a4 |
| EnvironmentBuilder::open_with_permissions | pants_lmdb_mdb_env_open | 0x100019b90 |
| Heed raw_open_with_encryption | mdb_env_open | 0x100006a78 |
| Legacy RwTransaction::new | pants_lmdb_mdb_txn_begin | 0x10001764c |
| Heed RwTxn::new | mdb_txn_begin | 0x10000b210 |
| Probe legacy reader check | pants_lmdb_mdb_reader_check | 0x100007ae8 |

## Reproduction and coverage

Run from disposable checkouts. The sys make test builds inside the upstream directory and the historical fixture test writes database files.

```sh
cargo test --workspace --no-fail-fast
cargo test --workspace --release --no-fail-fast
python3 verification/audit.py
cargo run --locked --manifest-path verification/coexist/Cargo.toml
cargo package -p lmdb-rkv-sys --list
cargo package -p lmdb-rkv-sys
(cd lmdb-sys && cargo build --features bindgen)
git diff --exit-code -- lmdb-sys/src/bindings.rs
```

For an Apple link map, use `cargo rustc --manifest-path verification/coexist/Cargo.toml -- -C link-arg=-Wl,-map,/tmp/lmdb.map` and inspect the executable with `otool -tvV`. On Linux use `-C link-arg=-Wl,-Map=/tmp/lmdb.map` and `objdump -d`. To run the negative control, copy verification/coexist into the same relative location in a checkout of the baseline with its pinned submodule populated, set LIBLMDB_NO_PKG_CONFIG=1, and run the probe.

| Local target | Toolchain | Results |
| --- | --- | --- |
| aarch64-apple-darwin | Pants Rust 1.100.1, Apple clang 21.0.0 | Debug and release workspace tests, upstream make test, object audit, maps, runtime coexistence, negative control, packaged crate |
| x86_64-apple-darwin | Rust 1.100.1, cross-built from arm64 | Object audit, workspace test compile/link and coexistence executable link. Execution requires an Intel runner or Rosetta. |
| aarch64-unknown-linux-gnu | Docker rust:bookworm, Rust 1.100.0 | Debug and release workspace tests, object audit, runtime coexistence and final ELF symbols |
| x86_64-unknown-linux-gnu | Docker rust:bookworm, Rust 1.100.0 | Debug and release workspace tests, object audit, runtime coexistence and final ELF symbols |
| x86_64-pc-windows-msvc | GitHub Actions windows-latest | Compile/link smoke configured. No local Windows SDK or MSVC runner. |

Docker Hub did not provide the requested 1.100.1-bookworm tag. Both Linux jobs copied a read-only source mount into a separate container before running tests. Local logs and macOS maps were collected under `/tmp/prefix-lmdb.Ew1doE`.

The clean nonrecursive vendor checkout packaged both C inputs, headers, LICENSE and COPYRIGHT. The final packaged crate contained the two new C wrappers and map and passed the direct sys fixture link/run from the unpacked crate. Editing native/prefix.h in a disposable checkout dirtied the sys build and rebuilt it. Regenerating with bindgen 0.53.2 on arm64 macOS reproduced the checked bindings byte for byte. Cargo built mdb_idl_logn_8, with-asan, with-fuzzer and with-fuzzer-no-link individually and both supported ASan/fuzzer pairs.

| Artifact | SHA-256 |
| --- | --- |
| macOS arm64 consumer, system lookup available | e612215dd3e985b440cf7b8ded425b422731a436d16225aea2da32f7c46a0681 |
| macOS arm64 consumer, pkg-config unavailable | 3308aa54d50e71856852e916414a922676c0988f52105a31bf232d2bb5277a31 |
| Linux arm64 consumer | 00fe0742c13ffe434f33180316986b375db76d07477f1fb8c4f1937acbf2482d |
| Linux x86-64 consumer | 22defb7e90af7318a23770c660236ecdea68735c41eeca30f93f1d433dc717c9 |
| macOS arm64 archive built by the unpacked sys package | 0a1a1357b2c4a1e24fb1493a76325aa39a247b88cbc25f51e9ba3710aea17d0a |

The original wrapper test assumed a 4096-byte page and failed on this 16384-byte-page Mac on both the baseline and the vendoring commit. The updated test checks a power-of-two page size and verifies it stays constant after writes. The sys fixture test retained raw pointers into dropped temporary C strings. Its inputs now live through each native read. Apple ld still reports the upstream text_env section's missing pure-instructions flag. Rust 1.37 was not exercised. The Pants dependency update, distribution builds and cache rollback checks belong to the subsequent consumer change.

The first hosted Windows smoke exposed two missing import-library references,
InitializeSecurityDescriptor and SetSecurityDescriptorDacl. The sys build now
links advapi32 on Windows targets. The local Linux ELF maps and disassembly
also showed distinct live native symbols for both wrappers.
[First hosted matrix](https://github.com/tdyas/lmdb-rs/actions/runs/46231793102)

The first hosted matrix passed the full Unix job on macos-15, macos-15-intel,
ubuntu-24.04 and ubuntu-24.04-arm, including Intel macOS runtime coexistence.
The Windows import-library fix follows the four planned commits so the published
branch advances by fast-forward. The fork records subsequent Windows results in
the [branch workflow history](https://github.com/tdyas/lmdb-rs/actions/workflows/native.yml?query=branch%3Atdyas%2Fprefixed-lmdb-library).
