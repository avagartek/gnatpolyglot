//
//  Copyright (C) 2026, AdaCore
//  SPDX-License-Identifier: GPL-3.0-or-later
//

package com.adacore.gnatpolyglot.proxy2rust.codegen;

import com.adacore.gnatpolyglot.NativeType.NativeTypeDecl;
import com.adacore.gnatpolyglot.proxy.EnumerationDecl;
import com.adacore.gnatpolyglot.proxy.FunctionDecl;
import com.adacore.gnatpolyglot.proxy.FunctionTypeExpr;
import com.adacore.gnatpolyglot.proxy.Owner;
import com.adacore.gnatpolyglot.proxy.Parameter;
import com.adacore.gnatpolyglot.proxy.TypeExpr;
import com.adacore.gnatpolyglot.proxy2rust.RustAPI;
import java.util.ArrayList;
import java.util.stream.Collectors;

/** Emits Rust call-scoped closure parameters and their Ada2Proxy C trampolines. */
public class CallbackGenerator {
    private final RustAPI api;
    private final TypenameGenerator types;
    private final ParameterConverter parameters;
    private final ReturnConverter returns;

    public CallbackGenerator(
            RustAPI api,
            TypenameGenerator types,
            ParameterConverter parameters,
            ReturnConverter returns) {
        this.api = api;
        this.types = types;
        this.parameters = parameters;
        this.returns = returns;
    }

    private boolean isScalar(TypeExpr type) {
        if (!type.isName()) return false;
        return switch (api.getContext().getTypeDecl(type.getName())) {
            case EnumerationDecl ignored -> true;
            case NativeTypeDecl integer -> switch (integer.nativeType) {
                case CHAR,
                        BOOL,
                        SINT8,
                        SINT16,
                        SINT32,
                        SINT64,
                        UINT8,
                        UINT16,
                        UINT32,
                        UINT64,
                        FLOAT32,
                        FLOAT64 -> true;
                default -> false;
            };
            default -> false;
        };
    }

    private boolean supportedArgument(TypeExpr type) {
        if (isScalar(type)) return true;
        if (!type.isReference()) return false;
        var target = type.referencedType();
        return isScalar(target)
                || (type.isConst()
                        && api.isSupported(target)
                        && (api.getContext().isClassType(target)
                                || api.getContext().isStringOrArray(target)));
    }

    public boolean isSupported(FunctionTypeExpr signature) {
        return (api.returnsVoid(signature) || isScalar(signature.returnType))
                && signature.parameters.stream().allMatch(p -> supportedArgument(p.type));
    }

    private String argumentType(TypeExpr type) {
        if (type.isReference() && !type.isConst()) {
            return "&mut ::std::mem::MaybeUninit<" + api.rustParamType(type.referencedType()) + ">";
        }
        return api.rustParamType(type);
    }

    private String closureBound(FunctionTypeExpr signature, String result) {
        var arguments =
                signature.parameters.stream()
                        .map(p -> argumentType(p.type))
                        .collect(Collectors.joining(", "));
        return "::std::ops::FnMut(" + arguments + ") -> " + result;
    }

    private String returnBound(FunctionTypeExpr signature) {
        return RustGenerator.runtimePath("ada::callbacks::CallbackReturn")
                + "<"
                + api.rustParamType(signature.returnType)
                + ">";
    }

    public String closureType(FunctionDecl function, Parameter callback) {
        return "__GnatCallback" + function.type.parameters.indexOf(callback);
    }

    private String outputType(FunctionDecl function, Parameter callback) {
        return "__GnatOutput" + function.type.parameters.indexOf(callback);
    }

    public String generics(FunctionDecl function) {
        var names =
                function.type.parameters.stream()
                        .filter(p -> p.type instanceof FunctionTypeExpr)
                        .map(p -> closureType(function, p) + ", " + outputType(function, p))
                        .collect(Collectors.joining(", "));
        return names.isEmpty() ? "" : "<" + names + ">";
    }

    public String bounds(FunctionDecl function, int indent) {
        var padding = "    ".repeat(indent);
        var clauses = new StringBuilder();
        for (var p : function.type.parameters) {
            if (!(p.type instanceof FunctionTypeExpr signature)) continue;
            clauses.append(padding)
                    .append("    ")
                    .append(closureType(function, p))
                    .append(": ")
                    .append(closureBound(signature, outputType(function, p)))
                    .append(",\n")
                    .append(padding)
                    .append("    ")
                    .append(outputType(function, p))
                    .append(": ")
                    .append(returnBound(signature))
                    .append(",\n");
        }
        return clauses.isEmpty() ? "" : "\n" + padding + "where\n" + clauses + padding;
    }

    public static String dataName(Parameter callback) {
        return "__gnatpolyglot_callback_data_" + callback.name.toLower();
    }

    private String fromAbi(TypeExpr type, String value) {
        if (type.isName()
                && api.getContext().getTypeDecl(type.getName()) instanceof EnumerationDecl e) {
            var enumeration = api.rustParamType(type);
            var cases = new StringBuilder("match ").append(value).append(" { ");
            for (var item : e.items) {
                var variant = enumeration + "::" + item.name.toPascal();
                cases.append("value if value == ")
                        .append(variant)
                        .append(" as i32 => ")
                        .append(variant)
                        .append(", ");
            }
            return cases.append("_ => panic!(\"invalid Ada callback enum value\"), }").toString();
        }
        return returns.wrapReturn(value, type, Owner.USER, true);
    }

    private String convertArgument(
            Parameter parameter, String raw, String local, StringBuilder body) {
        var type = parameter.type;
        if (!type.isReference()) return fromAbi(type, raw);
        var target = type.referencedType();
        var typename = api.rustReturnType(target, Owner.USER);
        if (!type.isConst()) {
            return raw
                    + ".cast::<::std::mem::MaybeUninit<"
                    + typename
                    + ">>().as_mut().expect(\"null Ada callback output slot\")";
        }
        if (isScalar(target)) {
            return raw + ".cast::<" + typename + ">().as_ref().expect(\"null Ada callback input\")";
        }
        String view;
        if (api.getContext().isStringOrArray(target)) {
            view = "<" + typename + ">::from_raw(" + raw + ")";
            body.append("        assert!(!")
                    .append(raw)
                    .append(".data.is_null(), \"null Ada callback array data\");\n");
        } else {
            view =
                    typename
                            + "(::std::ptr::NonNull::new("
                            + raw
                            + ".cast_mut()).expect(\"null Ada callback record\")"
                            + ")";
        }
        body.append("        let ")
                .append(local)
                .append(" = ")
                .append(RustGenerator.manuallyDropNew(view))
                .append(";\n");
        return "&" + local;
    }

    private String prepareCallback(
            FunctionDecl function, Parameter callback, FunctionTypeExpr signature) {
        var trailer = callback.name.toLower();
        var trampoline = "__gnatpolyglot_invoke_" + trailer;
        var context = "__gnatpolyglot_callback_state_" + trailer;
        var dataType = RustGenerator.runtimePath("ada::callbacks::CallbackData");
        var rawParams = new StringBuilder("data: ").append(dataType);
        var arguments = new ArrayList<String>();
        var setup = new StringBuilder();
        for (int i = 0; i < signature.parameters.size(); i++) {
            var p = signature.parameters.get(i);
            var raw = "arg" + i;
            rawParams.append(", ").append(raw).append(": ").append(types.ffiTypename(p.type, true));
            arguments.add(convertArgument(p, raw, "value" + i, setup));
        }
        var signatureReturn =
                api.returnsVoid(signature)
                        ? ""
                        : " -> " + types.ffiTypename(signature.returnType, true);
        var result =
                api.returnsVoid(signature)
                        ? "value"
                        : parameters.toAbi("value", signature.returnType, true);
        return """
                unsafe extern "C" fn %s<F, R>(%s)%s
                where
                    F: %s,
                    R: %s,
                {
                    unsafe { %s::<F, _>(data, crate::__GNATPOLYGLOT_EXCEPTION_FACTORIES, |closure| {
                %s        %s::into_result(closure(%s)).map(|value| %s)
                    }) }
                }
                let %s = %s::new(%s);
                let %s = %s.data(%s::<%s, %s> as *const () as *const ::std::ffi::c_void);
                """
                .formatted(
                        trampoline,
                        rawParams,
                        signatureReturn,
                        closureBound(signature, "R"),
                        returnBound(signature),
                        RustGenerator.runtimePath("ada::callbacks::invoke"),
                        setup,
                        RustGenerator.runtimePath("ada::callbacks::CallbackReturn"),
                        String.join(", ", arguments),
                        result,
                        context,
                        RustGenerator.runtimePath("ada::callbacks::CallbackState"),
                        api.rustParameterName(callback.name),
                        dataName(callback),
                        context,
                        trampoline,
                        closureType(function, callback),
                        outputType(function, callback));
    }

    public String prepare(FunctionDecl function) {
        var result = new StringBuilder();
        for (var p : function.type.parameters) {
            if (p.type instanceof FunctionTypeExpr cb)
                result.append(prepareCallback(function, p, cb));
        }
        return result.toString();
    }
}
