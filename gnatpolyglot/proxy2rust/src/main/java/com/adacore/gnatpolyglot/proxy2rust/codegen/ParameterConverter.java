//
//  Copyright (C) 2025-2026, AdaCore
//  SPDX-License-Identifier: GPL-3.0-or-later
//

package com.adacore.gnatpolyglot.proxy2rust.codegen;

import com.adacore.gnatpolyglot.proxy.FunctionDecl;
import com.adacore.gnatpolyglot.proxy.FunctionTypeExpr;
import com.adacore.gnatpolyglot.proxy.Owner;
import com.adacore.gnatpolyglot.proxy.Parameter;
import com.adacore.gnatpolyglot.proxy.ProxyContext;
import com.adacore.gnatpolyglot.proxy.Role.RoleKind;
import com.adacore.gnatpolyglot.proxy.TypeExpr;
import com.adacore.gnatpolyglot.proxy2rust.RustAPI;

/** Generates FFI call argument expressions for converting safe Rust values to raw C types. */
public class ParameterConverter {

    private final RustAPI api;

    public ParameterConverter(RustAPI api) {
        this.api = api;
    }

    /** Return the FFI call argument expression for the given parameter. */
    public String callArg(FunctionDecl function, Parameter p) {
        if (p.type instanceof FunctionTypeExpr) {
            return CallbackGenerator.dataName(p);
        }
        if (api.accessPointer(p.type) != null) {
            if (p.type.isReference()) {
                return (p.type.isConst() ? "&" : "&mut ") + accessBuffer(p);
            }
            return rawAccessArg(function, p);
        }
        return toAbi(api.rustParameterName(p.name), p.type, api.handlesAdaErrors(function));
    }

    public String toAbi(String name, TypeExpr type, boolean adaAbi) {
        return new CallArgWorker(name, adaAbi).apply(type);
    }

    public String accessBuffer(Parameter p) {
        return "__gnatpolyglot_access_" + p.name.toLower();
    }

    public String rawAccessArg(FunctionDecl function, Parameter p) {
        var pointer = api.accessPointer(p.type);
        var name = api.rustParameterName(p.name);
        var optional =
                p.type.isReference()
                        ? name + ".as_ref()"
                        : pointer.isNonNull ? "::std::option::Option::Some(" + name + ")" : name;
        var minimum =
                switch (p.transfer.required_owner) {
                    case ANY -> Owner.UNKNOWN;
                    case USER -> Owner.USER;
                    case LIBRARY -> Owner.LIBRARY;
                };
        // Proxy IR written by Ada2Proxy can mark a pointer field initializer or
        // setter ANY/USER even though it stores the access value in Ada.
        if (function.role != null
                && (function.role.kind == RoleKind.ALLOC
                        || function.role.kind == RoleKind.SETTER)) {
            minimum = Owner.LIBRARY;
        }
        return RustGenerator.runtimePath("ada::access::AdaAccess::raw_for_call")
                + "("
                + optional
                + ", "
                + api.accessOwner(minimum)
                + ", "
                + !pointer.isConst
                + ")";
    }

    private class CallArgWorker implements RustTypeWorker<String> {

        private final String name;
        private final boolean adaAbi;

        CallArgWorker(String name, boolean adaAbi) {
            this.name = name;
            this.adaAbi = adaAbi;
        }

        @Override
        public ProxyContext getContext() {
            return api.getContext();
        }

        @Override
        public String numberType(TypeExpr type) {
            return name;
        }

        @Override
        public String boolType(TypeExpr type) {
            return adaAbi ? "::std::ffi::c_int::from(" + name + ")" : name;
        }

        @Override
        public String enumType(TypeExpr type) {
            return RustGenerator.cast(name, "i32");
        }

        @Override
        public String classType(TypeExpr type) {
            return RustGenerator.asPtr(name);
        }

        @Override
        public String voidType(TypeExpr type) {
            throw new UnsupportedOperationException("Cannot pass void as call argument");
        }

        // Strings and arrays only ever reach a parameter as a reference, so they are handled by
        // the reference worker in refType below, not directly here.

        @Override
        public String refType(TypeExpr refType) {
            return new RustTypeWorker.SubreferenceTypeWorker<String>() {

                @Override
                public ProxyContext getContext() {
                    return api.getContext();
                }

                @Override
                public String numberType(TypeExpr type) {
                    return RustGenerator.cast(name, refType.isConst() ? "*const _" : "*mut _");
                }

                @Override
                public String enumType(TypeExpr type) {
                    var enumName = api.safeTypename(type);
                    return RustGenerator.cast(
                            RustGenerator.cast(name, "*mut " + enumName),
                            RustGenerator.cVoidPtr(false));
                }

                @Override
                public String classType(TypeExpr type) {
                    return RustGenerator.cast(
                            RustGenerator.asPtr(name), RustGenerator.cVoidPtr(refType.isConst()));
                }

                /**
                 * A {@code &PolyglotStr} / {@code &PolyglotArray<E>} parameter yields its raw,
                 * non-owning {@code array_data} (stringType delegates to arrayType via the worker
                 * default).
                 */
                @Override
                public String arrayType(TypeExpr type) {
                    return name + ".raw()";
                }
            }.apply(refType.referencedType());
        }
    }
}
