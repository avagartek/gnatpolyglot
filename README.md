# GNATpolyglot

Multi-language binding interface generator.

## Build and usage

GNATpolyglot depends on [Libadalang](https://github.com/AdaCore/libadalang). You must first follow its instructions and install the java bindings.

In order to build GNATpolyglot, you must then run:

```sh
$[gnatpolyglot]> mvn package -f gnatpolyglot/pom.xml
```

You can then run GNATpolyglot using the uber jar:

```
$[gnatpolyglot]> java \
        -cp gnatpolyglot/cli/target/cli.jar \
        --add-exports org.graalvm.truffle/com.oracle.truffle.api.strings=ALL-UNNAMED \
        com.adacore.polylot.cli.GNATpolyglotMain
```

To enable the native-image build, use the `native` profile:
```sh
$[gnatpolyglot]> mvn package -f gnatpolyglot/pom.xml -Pnative
```

You can then run the native application using:

```
$[gnatpolyglot]> ./gnatpolyglot/bin/gnatpolyglot
```

### macOS

The experimental Rust backend initially targets Apple Silicon Macs (arm64).
Intel macOS support is deferred. See [the macOS instructions](doc/macos.rst)
for the required toolchain, standard standalone Ada libraries, runtime linking,
and validation commands.
The Java output backend remains limited to its existing supported platforms.

### ESP32 and STM32

The Rust backend also provides an experimental `--embedded` profile for
runtime-free `no_std` scalar bindings. The examples build and link Ada and
generated Rust code for the original ESP32/WROOM (Xtensa), ESP32-C3 (RISC-V),
STM32F405RG (Cortex-M4F), and STM32H743VI (Cortex-M7). See the
[embedded guide](doc/embedded.rst), [ESP32-C3 setup](doc/esp32c3.rst),
[ESP32 example](examples/esp32/README.md), and [STM32 guide](doc/stm32.rst).

The original ESP32 and ESP32-C3 each passed three clean startups and 300
repeated scalar-probe self-tests. The ESP32-C3 test used native USB.
See the [ESP32 hardware record](examples/esp32/validation/esp32-d0wd-v3.json)
and [ESP32-C3 hardware record](examples/esp32/validation/esp32c3-qfn32.json)
for the exact feature-branch revisions tested before integration into `main`.
The STM32 firmware has been cross-linked for both targets. STM32 board
execution is pending.

## License
This work is licensed under `GPL-3.0-or-later AND Apache-2.0`.

The tools located in
- `gnatpolyglot/ada2proxy`
- `gnatpolyglot/cli`
- `gnatpolyglot/proxy`
- `gnatpolyglot/proxy2cpp`

directories are licensed under `GPL-3.0-or-later`,

The libraries in the `gnatpolyglot/runtimes` directory are licensed under
`Apache-2.0`.

`SPDX-License-Identifier: GPL-3.0-or-later AND Apache-2.0`
