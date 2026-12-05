"""Check the Rust callback ABI, lifetime, and exception round trips with Ada."""

import json
import os
from pathlib import Path
import shutil
import sys

from utils import POLYGLOT_HOME, run


def named(*parts):
    return {"kind": "typename", "name": {"names": list(parts)}}


def reference(target, const=True):
    return {"kind": "reference", "type_expr": target, "is_const": const}


def parameter(name, type_expr):
    return {"name": name, "type": type_expr, "transfer": {"required_owner": "any"}}


def signature(params, result, owner="unknown"):
    return {"kind": "function", "parameters": params,
            "return_type": result, "return_owner": owner}


def function(name, params, result, role=None, target=None, owner="unknown"):
    names = ["probe", name] if target is None else [*target["name"]["names"], name]
    decl = {"kind": "function", "name": {"names": names}, "doc": "",
            "symbol": f"probe_{name}", "type": signature(params, result, owner)}
    if role is not None:
        decl.update(role={"kind": role, "type": target}, is_visible="public",
                    is_final="final", is_static="non_static")
    return decl


integer, boolean, void, string = [named(t) for t in ("sint32", "bool", "void", "string")]
choice, item, known = [named("probe", t) for t in ("choice", "item", "known_error")]
array = {"kind": "array", "type_expr": integer}
scalar_callback = signature([parameter("value", integer)], integer)
with_scalar = [parameter("callback", scalar_callback)]
twice = function("twice", with_scalar + [parameter("value", integer)], integer)

# Match Ada2Proxy's proxy IR without requiring the Libadalang scanner.
proxy = {
    "name": "callback_probe",
    "input_language": "ada",
    "modules": [{
        "name": {"names": ["probe"]},
        "declarations": [
            {"kind": "exception", "name": known["name"], "doc": "", "enum_value": 7},
            {"kind": "class", "name": item["name"], "doc": "", "size": 32,
             "inheritability": "final", "fields": []},
            {"kind": "enum", "name": choice["name"], "doc": "",
             "items": [{"name": "idle", "value": -2, "doc": ""},
                       {"name": "ready", "value": 7, "doc": ""}]},
            function("known_alloc", [], known, "alloc", known, "user"),
            function("known_alloc_message", [parameter("msg", reference(string))],
                     known, "alloc", known, "user"),
            twice,
            function("combine", [parameter("left", scalar_callback),
                                 parameter("right", scalar_callback),
                                 parameter("value", integer)], integer),
            function("from_output", [parameter("callback", signature(
                [parameter("output", reference(integer, const=False))], void))], integer),
            function("check", [parameter("callback", signature(
                [parameter("flag", boolean), parameter("choice", choice)], boolean)),
                parameter("flag", boolean), parameter("choice", choice)], boolean),
            function("with_item", [parameter("callback", signature(
                [parameter("item", reference(item))], integer)),
                parameter("value", integer)], integer),
            function("get_value", [parameter("self", reference(item))],
                     integer, "method", item),
            function("apply", [parameter("self", reference(item)),
                               parameter("callback", scalar_callback)],
                     integer, "method", item),
            function("free_item", [parameter("item", reference(item, const=False))],
                     void, "free", item),
            function("free_count", [], integer),
            function("with_array", [parameter("callback", signature(
                [parameter("array_value", reference(array))], integer)),
                parameter("data", reference(array))], integer),
            function("with_text", [parameter("callback", signature(
                [parameter("text", reference(string))], integer)),
                parameter("data", reference(string))], integer),
            function("catch_program_error", with_scalar, integer),
            function("catch_known_error", with_scalar, integer),
            function("catch_hidden_error", with_scalar, integer),
            function("fail_known", with_scalar + [parameter("empty", integer)], integer),
            function("fail_hidden", with_scalar, integer),
            function("unsupported_return", [parameter("callback", signature([], string))], void),
        ],
    }],
}
Path("proxy.json").write_text(json.dumps(proxy), encoding="utf-8")
Path("embedded.json").write_text(json.dumps({
    **proxy,
    "modules": [{"name": {"names": ["probe"]}, "declarations": [twice]}],
}), encoding="utf-8")

runtime = Path(POLYGLOT_HOME) / "runtimes"
java_home = os.environ.get("JAVA_HOME") or os.environ["GRAAL_HOME"]
generator = [
    str(Path(java_home) / "bin/java"), "-cp",
    str(Path(POLYGLOT_HOME) / "proxy2rust/target/proxy2rust.jar"),
    "com.adacore.gnatpolyglot.proxy2rust.Proxy2Rust",
]
run(generator + ["embedded.json", "--embedded", "-o", "embedded"],
    pipe=True, expect_returncode=1)
assert not Path("embedded").exists()
run(generator + ["proxy.json", "--with-runtime", str(runtime), "-o", "bindings"], pipe=True)
assert "unsupported_return" not in Path("bindings/src/probe.rs").read_text()
run(generator + ["proxy.json", "--with-runtime", str(runtime), "--ada-exceptions",
                 "-o", "all_errors"], pipe=True)
run(["cargo", "check", "--quiet", "--offline", "--manifest-path", "all_errors/Cargo.toml"],
    pipe=True)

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
   package Binder is
      for Default_Switches ("Ada") use ("-E");
   end Binder;
end Probe_Agg;
''')
run(["gprbuild", "-q", "-p", "-P", "probe_agg.gpr"], pipe=True)

Path("runner/src").mkdir(parents=True)
shutil.copyfile("main.rs", "runner/src/main.rs")
Path("runner/Cargo.toml").write_text('''[package]
name = "callback_probe_runner"
version = "0.1.0"
edition = "2021"
[dependencies]
callback_probe = { path = "../bindings" }
''')
run(["cargo", "run", "--quiet", "--offline", "--manifest-path", "runner/Cargo.toml"],
    env={
        **os.environ,
        "POLYGLOT_PROXY_LIB_DIR": str(Path("lib_agg").resolve()),
        "POLYGLOT_PROXY_LIB_NAME": "probe_agg",
    })
