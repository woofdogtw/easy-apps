#!/usr/bin/env bash
# Builds the Windows version from WSL2. `PROFILE=dist` makes the small one for users.
# Needs gcc-mingw-w64-x86-64, g++-mingw-w64-x86-64 and the Rust target x86_64-pc-windows-gnu.
# Arguments are passed on to cargo, such as `-p easyvocabook` for one program.
set -euo pipefail
cd "$(dirname "$0")"

target=x86_64-pc-windows-gnu
work=target/windows-shaders
mkdir -p "$work/cso"

# GPUI embeds precompiled HLSL shaders into release builds, normally made by fxc.exe of the Windows
# SDK. Here the d3dcompiler_47.dll that comes with Windows makes them, through WSL interop.
manifest=$(cargo metadata --format-version 1 --filter-platform "$target" |
    python3 -c 'import json,sys; print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"]=="gpui_renderer_d3d11"))')
hlsl="$(dirname "$manifest")/src/shaders.hlsl"

if ! cmp -s "$hlsl" "$work/shaders.hlsl"; then
    x86_64-w64-mingw32-gcc -O2 -municode -o "$work/compile-shader.exe" \
        tools/compile-shader.c -ld3dcompiler_47
    cp "$hlsl" "$work/shaders.new.hlsl"
    input=$(wslpath -w "$work/shaders.new.hlsl")
    for module in quad opaque_quad shadow path_tile underline \
        monochrome_sprite subpixel_sprite polychrome_sprite; do
        for stage in vertex:vs fragment:ps; do
            "./$work/compile-shader.exe" "$input" "${module}_${stage%%:*}" "${stage##*:}_4_1" \
                "$(wslpath -w "$work/cso")\\${module}_${stage##*:}.cso"
        done
    done
    # This marks success, so that the next build can skip the shaders.
    mv "$work/shaders.new.hlsl" "$work/shaders.hlsl"
fi

export GPUI_SHADERS_DIR="$PWD/$work/cso"
cargo build --profile "${PROFILE:-release}" --target "$target" "$@"
