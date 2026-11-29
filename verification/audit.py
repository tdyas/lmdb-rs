#!/usr/bin/env python3
"""Audit Cargo's actual C objects against identically compiled upstream sources.

Run on macOS or Linux. Set AUDIT_CC and NM to the target compiler and nm
when cross-compiling. Additional arguments go to cargo build (e.g. --target).
"""
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile

SYS = Path(__file__).resolve().parents[1] / "lmdb-sys"
UNITS = ("mdb", "midl")


def compile_pair(args):
    cc = shlex.split(os.environ.get("AUDIT_CC", "cc"))
    subprocess.run(cc + args, check=True)
    for unit in UNITS:
        source = f"native/{unit}.c"
        if source in args and "-c" in args:
            directory = Path(os.environ["LMDB_AUDIT_DIR"])
            obj = Path(args[args.index("-o") + 1])
            (directory / f"{unit}.prefixed.o").write_bytes(obj.read_bytes())
            args[args.index("-o") + 1] = str(directory / f"{unit}.o")
            args[args.index(source)] = f"lmdb/libraries/liblmdb/{unit}.c"
            subprocess.run(cc + args, check=True)


def symbols(obj):
    output = subprocess.check_output([os.environ.get("NM", "nm"), "-P", "-g", obj], text=True)
    return {name: kind for name, kind, *_ in (line.split() for line in output.splitlines())}


def audit(directory):
    mapping = {}
    for line in (SYS / "native/prefix.h").read_text().splitlines():
        if line.startswith("#define "):
            _, name, mapped = line.split()
            if name in mapping or mapped != "pants_lmdb_" + name:
                raise ValueError(line)
            mapping[name] = mapped

    # Mach-O decorates C identifiers with an underscore. Detect the target
    # from its object, since the host may have a different object format.
    decoration = "_" if "_mdb_version" in symbols(directory / "mdb.o") else ""
    mapping = {decoration + k: decoration + v for k, v in mapping.items()}
    for unit in UNITS:
        baseline = symbols(directory / f"{unit}.o")
        expected = {}
        imports = helpers = renamed = 0
        for name, kind in baseline.items():
            if name in mapping:
                expected[mapping[name]] = kind
                renamed += 1
            elif name.startswith(decoration + "__x86.get_pc_thunk."):
                expected[name] = kind
                helpers += 1
            elif kind == "U" and not name.startswith((decoration + "mdb_", decoration + "pants_lmdb_")):
                expected[name] = kind
                imports += 1
            else:
                raise ValueError(f"{unit}: unclassified baseline symbol {kind} {name}")
        actual = symbols(directory / f"{unit}.prefixed.o")
        if actual != expected:
            raise ValueError(f"{unit}: missing {expected.items() - actual.items()}, "
                             f"unexpected {actual.items() - expected.items()}")
        print(f"{unit}: {renamed} translated definitions/references, {imports} system imports, "
              f"{helpers} compiler helpers")


if __name__ == "__main__":
    if "LMDB_AUDIT_DIR" in os.environ:
        compile_pair(sys.argv[1:])
    else:
        with tempfile.TemporaryDirectory() as tmp:
            env = dict(os.environ, CC=str(Path(__file__).resolve()), LMDB_AUDIT_DIR=tmp,
                       CARGO_TARGET_DIR=tmp)
            subprocess.run(["cargo", "build", *sys.argv[1:]], cwd=SYS, env=env, check=True)
            audit(Path(tmp))
