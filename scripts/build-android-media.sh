#!/usr/bin/env bash
# Build on Linux (including WSL) with the Android NDK. Nothing runs on the target.
set -euo pipefail
export LC_ALL=C
root=$(cd "$(dirname "$0")/.." && pwd)
src="$root/crates/bdl-mobile-media/native"
out=$(mkdir -p "$1" && cd "$1" && pwd)
cd "$out"
export TMPDIR="$out/tmp"
mkdir -p "$TMPDIR" jniLibs/arm64-v8a assets/licenses
jobs=${BDL_MEDIA_JOBS:-2}
ndk=${NDK_HOME:?Set NDK_HOME to the Linux Android NDK}
bin="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CC="$bin/aarch64-linux-android24-clang"
export AR="$bin/llvm-ar" RANLIB="$bin/llvm-ranlib" NM="$bin/llvm-nm" STRIP="$bin/llvm-strip"
export CFLAGS="-Oz -fPIC -ffunction-sections -fdata-sections"
export LDFLAGS="-Wl,-z,max-page-size=16384"
test -x "$CC" || { echo "Missing $CC" >&2; exit 1; }
fetch() {
    local file=${1##*/}
    if [[ ! -e "$file" ]]; then
        curl --fail --location --retry 3 -o "$file.part" "$1"
        echo "$2  $file.part" | sha256sum --check
        mv "$file.part" "$file"
    fi
    echo "$2  $file" | sha256sum --check
}

fetch https://deb.debian.org/debian/pool/main/l/lame/lame_3.100.orig.tar.gz \
    ddfe36cab873794038ae2c1210557ad34857a4b6bdc515785d1da9e175b1da1e
fetch https://ffmpeg.org/releases/ffmpeg-8.1.2.tar.xz \
    464beb5e7bf0c311e68b45ae2f04e9cc2af88851abb4082231742a74d97b524c

# A different NDK or configuration must not reuse old generated config headers.
key=$(cat "$root/scripts/build-android-media.sh" "$ndk/source.properties" | sha256sum | cut -c1-16)
build="$out/build-$key"
prefix="$build/prefix"
mkdir -p "$build"
if [[ ! -f "$build/lame.ready" ]]; then
    tar -xzf lame_3.100.orig.tar.gz -C "$build"
    (
        cd "$build/lame-3.100"
        ./configure --host=aarch64-linux-android --prefix="$prefix" --disable-shared \
            --enable-static --disable-decoder --disable-frontend --disable-gtktest --disable-nasm
        make -j"$jobs" -C libmp3lame
        make -C libmp3lame install
        make -C include install
        cp COPYING "$out/assets/licenses/LAME-COPYING.txt"
    )
    touch "$build/lame.ready"
fi
if [[ ! -f "$build/ffmpeg.ready" ]]; then
    tar -xJf ffmpeg-8.1.2.tar.xz -C "$build"
    (
        cd "$build/ffmpeg-8.1.2"
        ./configure --prefix="$prefix" --target-os=android --arch=aarch64 --enable-cross-compile \
            --cc="$CC" --ar="$AR" --nm="$NM" --ranlib="$RANLIB" --strip="$STRIP" \
            --extra-cflags="-I$prefix/include" --extra-ldflags="-L$prefix/lib" \
            --disable-autodetect --disable-everything --disable-network --disable-programs \
            --disable-doc --disable-debug --disable-avdevice --disable-avfilter --disable-swscale \
            --enable-pic --enable-small --enable-static --disable-shared --enable-libmp3lame \
            --enable-protocol=file,fd --enable-demuxer=mov,flac,aac,eac3,ac3,mp3,image_jpeg_pipe,image_png_pipe \
            --enable-muxer=mp4,matroska,mp3 --enable-encoder=libmp3lame \
            --enable-zlib --enable-decoder=aac,flac,ac3,eac3,mp3,opus,mjpeg,png \
            --enable-parser=aac,ac3,flac,mpegaudio,h264,hevc,av1,opus,mjpeg,png \
            --enable-bsf=aac_adtstoasc,extract_extradata
        make -j"$jobs"
        make install-libs install-headers
        cp COPYING.LGPLv2.1 "$out/assets/licenses/FFmpeg-COPYING.txt"
    )
    touch "$build/ffmpeg.ready"
fi

"$CC" $CFLAGS -std=c11 -Wall -Wextra -Werror -I"$prefix/include" \
    -shared -Wl,-soname,libbdl_media.so -Wl,--gc-sections -Wl,--no-undefined \
    -Wl,--exclude-libs,ALL $LDFLAGS "$src"/*.c -L"$prefix/lib" \
    -lavformat -lavcodec -lswresample -lavutil -lmp3lame -lm -lz -o "$out/libbdl_media.so"
"$STRIP" --strip-unneeded -o jniLibs/arm64-v8a/libbdl_media.so libbdl_media.so
{
    (cd "$root" && sha256sum scripts/build-android-media.sh crates/bdl-mobile-media/native/*.[ch])
    sha256sum jniLibs/arm64-v8a/libbdl_media.so assets/licenses/{FFmpeg,LAME}-COPYING.txt
} > media.sha256
