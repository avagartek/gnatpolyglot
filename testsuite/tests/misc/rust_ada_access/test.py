"""Run both thin and fat access bindings against Ada's proxy ABI."""

import json
import os
from pathlib import Path
import shutil
import sys

from utils import POLYGLOT_HOME, run


def named(*parts):
    return {"kind": "typename", "name": {"names": list(parts)}}


def access(target, const=False, non_null=False):
    return {"kind": "pointer", "type_expr": target, "is_const": const,
            "is_non_null": non_null}


def reference(target, const=False):
    return {"kind": "reference", "type_expr": target, "is_const": const}


def parameter(name, type_expr, owner="any"):
    return {"name": name, "type": type_expr, "transfer": {"required_owner": owner}}


def function(name, params, result, owner="unknown", role=None):
    decl = {
        "kind": "function", "name": {"names": ["probe", name]}, "doc": "",
        "symbol": f"probe_{name}",
        "type": {"kind": "function", "parameters": params,
                 "return_type": result, "return_owner": owner},
    }
    if role is not None:
        decl.update(role={"kind": role, "type": item},
                    is_visible="public", is_final="final",
                    is_static="static" if role == "alloc" else "non_static")
    return decl


integer, void = named("sint32"), named("void")
item = named("probe", "item")
array = {"kind": "array", "type_expr": integer}
item_access = access(item)
constant = access(item, const=True)
init = [parameter("initial", integer)]
getter = function("get_value", [parameter("self", reference(item, const=True))],
                  reference(integer), owner="static", role="getter")
getter["role"]["field"] = "value"
get_link = function("get_link", [parameter("self", reference(item, const=True))],
                    item_access, owner="library", role="getter")
get_link["role"]["field"] = "link"
set_link = function("set_link", [parameter("self", reference(item)),
                                 parameter("link", item_access)],
                    void, role="setter")
set_link["role"]["field"] = "link"

# Model Ada2Proxy's IR independently of its Libadalang scanner dependency.
Path("proxy.json").write_text(json.dumps({
    "name": "access_probe",
    "input_language": "ada",
    "modules": [{
        "name": {"names": ["probe"]},
        "declarations": [
            {"kind": "class", "name": item["name"], "doc": "", "size": 128,
             "inheritability": "final",
             "fields": [{"name": "value", "doc": "", "type": integer},
                        {"name": "link", "doc": "", "type": item_access}]},
            function("new_item", init, item, "user", "alloc"),
            function("new_linked", [parameter("link", item_access, "user")],
                     item, "user", "alloc"),
            function("free_item", [parameter("item", item_access, "user")],
                     void, role="free"),
            getter, get_link, set_link,
            function("release_link", [parameter("self", reference(item))],
                     void, role="method"),
            function("new_access", init, item_access, "user"),
            function("read", [parameter("item", constant)], integer),
            function("write", [parameter("item", access(item, non_null=True)),
                               parameter("value", integer)], void),
            function("constant_item", [], access(item, const=True, non_null=True), "static"),
            function("retain", [parameter("item", item_access, "library")], void),
            function("retained", [], item_access, "library"),
            function("release", [], void),
            function("release_count", [], integer),
            function("update", [parameter("slot", reference(item_access)),
                                parameter("action", integer)], void),
            function("array_echo", [parameter("value", access(array, const=True))],
                     access(array, const=True), "library"),
            function("clear_array", [parameter("slot", reference(access(array)))], void),
            function("string_echo", [parameter("value", access(named("string"), const=True))],
                     access(named("string"), const=True), "library"),
        ],
    }],
}), encoding="utf-8")

runtime = Path(POLYGLOT_HOME) / "runtimes"
java_home = os.environ.get("JAVA_HOME") or os.environ["GRAAL_HOME"]
generator = [
    str(Path(java_home) / "bin/java"), "-cp",
    str(Path(POLYGLOT_HOME) / "proxy2rust/target/proxy2rust.jar"),
    "com.adacore.gnatpolyglot.proxy2rust.Proxy2Rust", "proxy.json",
    "--with-runtime", str(runtime),
]
run(generator + ["-o", "plain"], pipe=True)
run(["cargo", "check", "--quiet", "--offline", "--manifest-path", "plain/Cargo.toml"],
    pipe=True)
run(generator + ["--ada-exceptions", "-o", "bindings"], pipe=True)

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
name = "access_probe_runner"
version = "0.1.0"
edition = "2021"
[dependencies]
access_probe = { path = "../bindings" }
''')
run(["cargo", "run", "--quiet", "--offline", "--manifest-path", "runner/Cargo.toml"],
    env={
        **os.environ,
        "POLYGLOT_PROXY_LIB_DIR": str(Path("lib_agg").resolve()),
        "POLYGLOT_PROXY_LIB_NAME": "probe_agg",
    })
