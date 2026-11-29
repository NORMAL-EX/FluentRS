#!/usr/bin/env bash
# 在 Linux 上交叉编译 Win7 目标（x64 + x86），静态 CRT，-Zbuild-std。需要 nightly + rust-src，以及 xwin splat 出的 MSVC CRT/SDK（$XWIN）。
# Windows 原生构建：装 VS Build Tools（MSVC v143 + Windows SDK）后 cargo +nightly build --release -Zbuild-std=std,panic_abort --target x86_64-win7-windows-msvc
set -euo pipefail
# panic=immediate-abort：不链接 std 的 panic 打印路径（它经 stderr 句柄写入，会把 ntdll!NtWriteFile 等带进静态导入表）。
XWIN=${XWIN:-/opt/xwin}
export PATH="$(rustc +nightly --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin:$PATH"
build() { # $1=triple $2=xwin arch $3...=bins
  local TT=$1 A=$2; shift 2
  local UP; UP=$(echo "$TT" | tr 'a-z-' 'A-Z_')
  export "CARGO_TARGET_${UP}_LINKER=rust-lld"
  export "CARGO_TARGET_${UP}_RUSTFLAGS=-Zunstable-options -Cpanic=immediate-abort -C target-feature=+crt-static -C linker-flavor=lld-link -Lnative=$XWIN/crt/lib/$A -Lnative=$XWIN/sdk/lib/um/$A -Lnative=$XWIN/sdk/lib/ucrt/$A"
  local args=(); for b in "$@"; do args+=(--bin "$b"); done
  cargo +nightly build --release -Zbuild-std=std,panic_abort --target "$TT" "${args[@]}"
}
build x86_64-win7-windows-msvc x86_64 fluent-demo fluent-headless
build i686-win7-windows-msvc x86 fluent-demo
