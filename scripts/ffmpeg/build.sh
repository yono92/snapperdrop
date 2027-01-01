#!/usr/bin/env bash
# Offline build. Run on x86-64 Linux with the original source archives in ./sources.
set -euo pipefail
export LC_ALL=C SOURCE_DATE_EPOCH=1798761600
umask 022
root=$PWD
jobs=${JOBS:-6}
out=$root/work
prefix=$out/prefix
triplet=x86_64-w64-mingw32
export PKG_CONFIG_LIBDIR="$prefix/lib/pkgconfig" PKG_CONFIG_PATH=""
export CFLAGS="-O2 -ffile-prefix-map=$out=/src"
export CXXFLAGS="$CFLAGS"
export LDFLAGS="-static -Wl,--no-insert-timestamp"
mkdir -p "$out" "$prefix" "$root/logs"
unpack() {
    local key=$1 pin=$2 file=${3##*/}
    echo "$pin  sources/$file" | sha256sum -c -
    mkdir "$out/$key"
    tar xf "sources/$file" --strip-components=1 -C "$out/$key"
}
unpack ffmpeg 1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433 f/ffmpeg/ffmpeg_9.1.orig.tar.xz
unpack x264 de68ca43d0c6e09baeb86a38ed5cde86b0a84a21d6babcc569804201dc9df133 x/x264/x264_0.165.3223+git20250910.0480cb0.orig.tar.xz
unpack vpx 1020f184046187baa2985dbde38e0691f49c44088bca7a1842b0236c6081dc0a libv/libvpx/libvpx_1.17.0.orig.tar.gz
unpack opus 001ac615b9f8f8994b229ad2b1a5969ed12ab48b0d154d0af1016a5899cd6ba1 o/opus/opus_1.6.1.orig.tar.xz
unpack zlib 7b6903eb019983987b7112eccf90f1703f1c6c0e0cede36564bf611d19ca579d z/zlib/zlib_1.3.dfsg+really1.3.2.orig.tar.gz
(
    cd "$out/zlib"
    CHOST=$triplet ./configure --static --prefix="$prefix"
    make -j"$jobs" libz.a
    make install
) >logs/zlib 2>&1
echo "zlib built"
(
    cd "$out/x264"
    ./configure --prefix="$prefix" --host=$triplet --cross-prefix=$triplet- \
      --enable-static --disable-cli --disable-opencl --disable-lavf --disable-ffms --disable-gpac
    make -j"$jobs"
    make install
) >logs/x264 2>&1
echo "x264 built"
(
    cd "$out/opus"
    ./configure --prefix="$prefix" --host=$triplet --enable-static --disable-shared \
      --disable-extra-programs --disable-doc
    make -j"$jobs"
    make install
) >logs/opus 2>&1
echo "Opus built"
(
    cd "$out/vpx"
    CROSS=$triplet- ./configure --prefix="$prefix" --target=x86_64-win64-gcc --as=nasm \
      --disable-examples --disable-tools --disable-docs --disable-unit-tests --disable-vp8 \
      --disable-webm-io --enable-vp9-highbitdepth --enable-static --disable-shared
    # Keep the scratch directory out of the embedded libvpx configuration.
    sed -i 's|--prefix=[^ ]* |--prefix=/snapper-codecs |' vpx_config.c
    grep -Fq -- '--prefix=/snapper-codecs ' vpx_config.c
    make -j"$jobs"
    make install
) >logs/vpx 2>&1
echo "VP9 built"
(
    cd "$out/ffmpeg"
    ./configure --arch=x86_64 --target-os=mingw32 --cross-prefix=$triplet- --enable-cross-compile \
      --enable-static --disable-shared --disable-network --disable-autodetect --disable-doc \
      --disable-debug --disable-ffplay --disable-ffprobe --disable-everything --enable-ffmpeg \
      --enable-gpl --enable-version3 --enable-libx264 --enable-libopus --enable-libvpx --enable-zlib \
      --enable-protocol=file,pipe,fd --enable-indev=lavfi \
      --enable-muxer=mp4,webm,gif,image2,image2pipe,rawvideo,pcm_s16le,framehash,null \
      --enable-demuxer=rawvideo,mov,matroska,gif,image2,image2pipe,pcm_s16le \
      --enable-encoder=libx264,libvpx_vp9,libopus,aac,gif,png,pcm_s16le,rawvideo,wrapped_avframe \
      --enable-decoder=h264,vp9,opus,aac,gif,png,pcm_s16le,pcm_u8,rawvideo,wrapped_avframe \
      --enable-parser=h264,vp9,opus,aac,png,gif --enable-bsf=aac_adtstoasc,h264_mp4toannexb \
      --enable-filter=color,anullsrc,amix,aresample,format,fps,scale,crop,pad,trim,atrim,setsar,asetpts,setpts,split,palettegen,paletteuse \
      --extra-libs=-lssp --pkg-config=pkg-config --pkg-config-flags=--static --extra-ldflags="-static -Wl,--no-insert-timestamp"
    make -j"$jobs" ffmpeg.exe
    cp ffmpeg.exe "$root/ffmpeg.exe"
) >logs/ffmpeg 2>&1
"$triplet-objdump" -p ffmpeg.exe | grep 'DLL Name'
sha256sum ffmpeg.exe
