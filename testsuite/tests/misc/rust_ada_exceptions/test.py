"""Exercise generated Rust bindings against the real Ada exception runtime."""

import json
import os
from pathlib import Path
import shutil
import sys

from utils import POLYGLOT_HOME, run


def name(*parts):
    return {"names": list(parts)}


def named(*parts):
    return {"kind": "typename", "name": name(*parts)}


def reference(type_expr, const):
    return {"kind": "reference", "type_expr": type_expr, "is_const": const}


def function(symbol, parameters, result, role=None, field=None):
    declaration = {
        "kind": "function", "name": name("probe", symbol), "doc": "",
        "symbol": f"probe_{symbol}",
        "type": {
            "kind": "function",
            "parameters": [
                {"name": param, "type": type_expr, "transfer": {"required_owner": "any"}}
                for param, type_expr in parameters
            ],
            "return_type": result, "return_owner": "unknown",
        },
    }
    if role is not None:
        declaration.update(
            role={"kind": role, "type": result if role == "alloc" else item},
            is_visible="public",
            is_final="final",
            is_static="static" if role == "alloc" else "non_static",
        )
    if field is not None:
        declaration["role"]["field"] = field
    return declaration


integer = named("sint32")
void = named("void")
item = named("probe", "item")
bad_input = named("probe", "bad_input")
code = [("code", integer)]

# Model the relevant Ada2Proxy IR so the test can run independently of Libadalang.
Path("proxy.json").write_text(json.dumps({
    "name": "exception_probe",
    "input_language": "ada",
    "modules": [{
        "name": name("probe"),
        "declarations": [
            {"kind": "exception", "name": bad_input["name"], "doc": "", "enum_value": 7},
            # Ada2Proxy provides this for backends that construct occurrences.
            function("alloc_bad_input", [], bad_input, "alloc"),
            {"kind": "enum", "name": name("probe", "state"), "doc": "",
             "items": [{"name": "ready", "value": 1, "doc": ""}]},
            {"kind": "class", "name": item["name"], "doc": "", "size": 32,
             "inheritability": "final",
             "fields": [{"name": "value", "doc": "", "type": integer}]},
            function("run", code, void),
            function("value", code, integer),
            function("state", code, named("probe", "state")),
            function("invert", [("flag", named("bool"))], named("bool")),
            function("make_item", [("initial", integer)], item, "alloc"),
            function("copy_item", [("item", reference(item, True))], item, "alloc"),
            function("get_value", [("item", reference(item, False))],
                     reference(integer, False), "getter", "value"),
            function("free_item", [("item", reference(item, False))], void, "free"),
        ],
    }],
}), encoding="utf-8")

runtime = Path(POLYGLOT_HOME) / "runtimes"
java_home = os.environ.get("JAVA_HOME") or os.environ["GRAAL_HOME"]
generator = [
    str(Path(java_home) / "bin/java"), "-cp",
    str(Path(POLYGLOT_HOME) / "proxy2rust/target/proxy2rust.jar"),
    "com.adacore.gnatpolyglot.proxy2rust.Proxy2Rust", "proxy.json", "--ada-exceptions",
]
assert "--ada-exceptions cannot be combined with --embedded" in run(
    generator + ["--embedded", "-o", "incompatible"], pipe=True, expect_returncode=1,
)
assert not Path("incompatible").exists()
run(generator + ["-o", "bindings"],
    env={**os.environ, "GNATPOLYGLOT_RUNTIME": str(runtime)}, pipe=True)

Path("probe.gpr").write_text(f'''
with "{runtime.as_posix()}/ada/gnatpolyglot-ada.gpr";
library project Probe is
   for Languages use ("Ada");
   for Source_Dirs use (".");
   for Object_Dir use "obj";
   for Library_Dir use "lib";
   for Library_Name use "probe";
end Probe;
''')
standalone = "standard" if sys.platform == "darwin" else "encapsulated"
Path("probe_agg.gpr").write_text(f'''
aggregate library project Probe_Agg is
   for Project_Files use ("probe.gpr",
      "{runtime.as_posix()}/ada/gnatpolyglot-ada.gpr",
      "{runtime.as_posix()}/gnatpolyglot/gnatpolyglot.gpr");
   for Library_Name use "probe_agg";
   for Library_Dir use "lib_agg";
   for Object_Dir use "obj_agg";
   for Library_Kind use "static";
   for Library_Standalone use "{standalone}";
   for Library_Auto_Init use "true";
   for Interfaces use ("probe.ads", "gnatpolyglot.ads", "gnatpolyglot-ada.ads",
      "gnatpolyglot-ada-arrays.ads", "gnatpolyglot-ada-arrays-native.ads",
      "gnatpolyglot-ada-strings.ads", "gnatpolyglot-exceptions.ads");
end Probe_Agg;
''')
run(["gprbuild", "-q", "-p", "-P", "probe_agg.gpr"], pipe=True)

Path("runner/src").mkdir(parents=True)
shutil.copyfile("main.rs", "runner/src/main.rs")
Path("runner/Cargo.toml").write_text('''[package]
name = "exception_probe_runner"
version = "0.1.0"
edition = "2021"
[dependencies]
exception_probe = { path = "../bindings" }
''')
run(["cargo", "run", "--quiet", "--offline", "--manifest-path", "runner/Cargo.toml"],
    env={
        **os.environ,
        "POLYGLOT_PROXY_LIB_DIR": str(Path("lib_agg").resolve()),
        "POLYGLOT_PROXY_LIB_NAME": "probe_agg",
    })
