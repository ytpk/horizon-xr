#!/usr/bin/env bash
# Builds the Java runtime the Quest runs Horizon's exporters on: a jlinked, minimal OpenJDK 25
# for aarch64 Android, zipped as target/quest/assets/horizon-jre.zip (build_apk.sh puts it in the
# APK). It holds no Mojang file. OpenJDK is GPLv2 with the Classpath Exception; its licence texts
# stay in the image (legal/), with those of the two Termux libraries below.
#
# Where it comes from: Termux's openjdk-25 package (the OpenJDK source built for Android with the
# NDK, bionic libc) supplies the aarch64 jmods and the libraries they need; jlink of a Temurin 25
# for this computer links them into an image (JDK 25's jlink links another platform's 25.0.x
# jmods; this recipe keeps Temurin on Termux's exact update and checks it). Termux's
# libandroid-spawn and zlib supply what bionic lacks (libz.so.1, posix_spawn helpers);
# libc++_shared comes from the NDK.
#
#   packaging/quest/build_jre.sh
#
# A zip built by this same recipe (and NDK) is kept: release.sh calls this script every time.
# Needs curl, ar, tar, xz, zip, patchelf and the NDK (env.sh). The result is
# lib/server/libjvm.so, lib/*.so, lib/modules, conf/ ...: horizon-jvm (the launcher, built
# with the app) opens it. Measured size, 2026-11-08: 48 MB on disk, 28 MB zipped.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
# shellcheck source=env.sh
source "$here/env.sh"
OUT=${OUT:-$root/target/quest}
# Absolute: the unpacking and the zip below run from other folders.
mkdir -p "$OUT" && OUT=$(cd "$OUT" && pwd)
cache=$OUT/cache/jre
jre=$OUT/jre
mkdir -p "$cache" "$OUT/assets"

TERMUX=https://packages.termux.dev/apt/termux-main/pool/main
# Termux's pool keeps only the current build of a package: when its openjdk-25 moves on (it is
# bumped automatically, every few weeks), the old file answers 404. Re-pin it from
# https://packages.termux.dev/apt/termux-main/dists/stable/main/binary-aarch64/Packages
# (Version, Filename, SHA256) and move Temurin to the same update: JDK 25's jlink only checks
# that java.base is 25.0, so the check after jlink below keeps the pair in step. These pins:
# Termux's build of jdk25u's jdk-25.0.5.1-ga (termux-packages 1aff0f705e7a), with Temurin
# jdk-25.0.5.1+2.
TEMURIN_URL=https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25.0.5.1%2B2/OpenJDK25U-jdk_x64_linux_hotspot_25.0.5.1_2.tar.gz
TEMURIN_SHA256=760f91b22c3efc9bd1b64ff950598231be82928cc807e30691a0e7a2995a62c0
# name|path under $TERMUX|sha256
DEBS=(
  "openjdk-25.deb|o/openjdk-25/openjdk-25_25.0.5.1_aarch64.deb|cd22260ea1797be2b776854f59ad70402298172cf948a17452c2ce098362224b"
  "libandroid-spawn.deb|liba/libandroid-spawn/libandroid-spawn_0.3_aarch64.deb|7988fa788ef48ab5da9660443905a2e4099ac36221739d72f5c39acc644b4d1c"
  "zlib.deb|z/zlib/zlib_1.4_aarch64.deb|e3027565ae50bcd8ba5113c988b589754ae192c9cc3e6afbe3e4ed7c06b2598e"
)
# Modules the exporters, the data generator and the server code need (checked with the real
# 26.3 jars: jdeps, then a full preparation on a Quest 3S).
MODULES=java.base,java.logging,java.management,java.naming,java.net.http,java.sql,java.xml,jdk.unsupported,jdk.zipfs,jdk.charsets,jdk.crypto.ec,jdk.net,jdk.management,jdk.jfr

# What the zip is built from: this recipe (its pins and modules) and the NDK (its libc++). The
# stamp also holds the zip's own hash: a zip put there any other way is rebuilt.
recipe=$OUT/horizon-jre.recipe
ndk_revision=$(sed -n 's/^Pkg\.Revision *= *//p' "$ANDROID_NDK_HOME/source.properties" 2>/dev/null || true)
stamp=$({ sha256sum <"$here/build_jre.sh"; echo "${ndk_revision:-$(basename "$ANDROID_NDK_HOME")}"; } | sha256sum | cut -d' ' -f1)
zip_sha() { sha256sum <"$OUT/assets/horizon-jre.zip" | cut -d' ' -f1; }
if [ -f "$OUT/assets/horizon-jre.zip" ] && [ "$(cat "$recipe" 2>/dev/null)" = "$stamp $(zip_sha)" ]; then
    echo "== Java runtime: $OUT/assets/horizon-jre.zip is up to date"
    exit 0
fi
rm -f "$recipe"

for tool in curl ar tar xz zip patchelf; do
    command -v "$tool" >/dev/null || { echo "missing $tool" >&2; exit 1; }
done

fetch() { # url sha256 file
    if [ ! -f "$3" ]; then
        local rc=0
        curl -fsSL -o "$3.part" "$1" || rc=$?
        if [ "$rc" != 0 ]; then
            echo "cannot download $1" >&2
            # With -f, 22 is an HTTP error, such as the 404 of a build Termux no longer serves.
            if [ "$rc" = 22 ]; then
                case $1 in "$TERMUX"/*) echo "Termux no longer serves that build: re-pin DEBS and Temurin (see above them)" >&2 ;; esac
            fi
            exit 1
        fi
        mv "$3.part" "$3"
    fi
    echo "$2  $3" | sha256sum -c --quiet - || { echo "checksum mismatch: $3" >&2; rm -f "$3"; exit 1; }
}

echo "== Temurin 25 (runs jlink here)"
# Cached under its own file name: a cache from earlier pins never stands in for these.
temurin_tar=$cache/${TEMURIN_URL##*/}
temurin_dir=${temurin_tar%.tar.gz}
fetch "$TEMURIN_URL" "$TEMURIN_SHA256" "$temurin_tar"
[ -d "$temurin_dir" ] || { mkdir -p "$temurin_dir.part" && tar -xzf "$temurin_tar" -C "$temurin_dir.part" && mv "$temurin_dir.part" "$temurin_dir"; }
jdk=$(ls -d "$temurin_dir"/jdk-25*)

echo "== Termux packages (aarch64)"
rm -rf "$cache/unpacked"; mkdir -p "$cache/unpacked"
for entry in "${DEBS[@]}"; do
    IFS='|' read -r name path sha <<<"$entry"
    deb=$cache/${path##*/}
    fetch "$TERMUX/$path" "$sha" "$deb"
    d=$cache/unpacked/${name%.deb}; mkdir -p "$d"
    (cd "$d" && ar x "$deb" && tar -xf data.tar.*)
done
termux_usr=data/data/com.termux/files/usr
jdk_target=$(ls -d "$cache"/unpacked/openjdk-25/$termux_usr/lib/jvm/java-25-openjdk)

echo "== jlink"
rm -rf "$jre"
"$jdk/bin/jlink" --module-path "$jdk_target/jmods" --add-modules "$MODULES" \
    --no-header-files --no-man-pages --compress zip-6 --output "$jre"
# JDK 25's jlink accepts any 25.0 jmods: the linker must be Termux's exact update.
java_version() { sed -n 's/^JAVA_VERSION="\(.*\)"$/\1/p' "$1/release"; }
version=$(java_version "$jre")
[ -n "$version" ] && [ "$(java_version "$jdk")" = "$version" ] || {
    echo "Temurin $(java_version "$jdk") is not Termux's openjdk-25 $version: re-pin TEMURIN_URL" >&2
    exit 1
}
# The host's objcopy cannot strip aarch64 files: the NDK's does.
while IFS= read -r -d '' so; do "$NDK_BIN/llvm-strip" --strip-unneeded "$so"; done < <(find "$jre/lib" -name '*.so' -print0)
cp "$cache/unpacked/libandroid-spawn/$termux_usr/lib/libandroid-spawn.so" "$jre/lib/"
cp "$cache/unpacked/zlib/$termux_usr/lib/libz.so.1.4" "$jre/lib/libz.so.1"
cp "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so" "$jre/lib/"
# The licences of what the image adds go with it (libandroid-spawn's BSD licence and libc++'s
# Apache licence ask for their text with the binaries; libc++'s is the NDK's LLVM notice).
mkdir -p "$jre/legal/libandroid-spawn" "$jre/legal/zlib" "$jre/legal/libc++"
cp "$cache/unpacked/libandroid-spawn/$termux_usr/share/doc/libandroid-spawn/LICENSE" "$jre/legal/libandroid-spawn/"
cp "$cache/unpacked/zlib/$termux_usr/share/doc/zlib/copyright" "$jre/legal/zlib/"
cp "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/NOTICE" "$jre/legal/libc++/"
"$NDK_BIN/llvm-strip" --strip-unneeded "$jre/lib/libc++_shared.so"
# Termux's libraries look for each other in its own prefix: point them at their own folder.
while IFS= read -r -d '' so; do patchelf --set-rpath '$ORIGIN:$ORIGIN/..' "$so"; done < <(find "$jre/lib" -name '*.so*' -print0)
# The JDK's own launchers are not used (horizon-jvm is): drop them and what only they need.
# jexec also keeps Termux's absolute library path.
rm -rf "$jre/bin"
rm -f "$jre/lib/jspawnhelper" "$jre/lib/jexec"

echo "== check"
file=$(find "$jre/lib/server" -name libjvm.so)
"$NDK_BIN/llvm-readelf" -h "$file" | grep -q AArch64 || { echo "libjvm is not aarch64" >&2; exit 1; }
while IFS= read -r -d '' so; do
    # An assignment: a readelf that fails stops the script instead of checking nothing.
    dynamic=$("$NDK_BIN/llvm-readelf" -d "$so")
    for n in $(sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' <<<"$dynamic"); do
        case " libc.so libm.so libdl.so liblog.so " in *" $n "*) continue ;; esac
        # libjvm.so is opened first, by its path, so its name is already loaded for the rest.
        [ "$n" = libjvm.so ] && continue
        [ -e "$jre/lib/$n" ] || { echo "$so needs $n, which is not in the image" >&2; exit 1; }
    done
done < <(find "$jre/lib" -name '*.so*' -print0)

echo "== zip"
rm -f "$OUT/assets/horizon-jre.zip"
(cd "$jre" && zip -q -r -9 -y "$OUT/assets/horizon-jre.zip" .)
echo "$stamp $(zip_sha)" >"$recipe"
echo "Java runtime $version: $(zip_sha)"
du -sh "$jre" "$OUT/assets/horizon-jre.zip"

# Downloads of earlier pins are not used again (removed once this build has succeeded).
keep=" unpacked ${temurin_tar##*/} ${temurin_dir##*/} "
for entry in "${DEBS[@]}"; do
    IFS='|' read -r _ path _ <<<"$entry"
    keep+="${path##*/} "
done
for f in "$cache"/*; do
    case $keep in *" ${f##*/} "*) ;; *) rm -rf -- "$f" ;; esac
done
