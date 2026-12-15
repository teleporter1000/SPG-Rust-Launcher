#!/usr/bin/env bash
# Compila los tres jars en dist/. Necesita un JDK 17 o superior.
# Si no hay "javac" ni "jar" en el PATH, usa los módulos jdk.compiler y jdk.jartool de "java".
set -euo pipefail
cd "$(dirname "$0")"

VERSION=$(sed -n 's/.*SYNC_VERSION = "\(.*\)";/\1/p' src/com/forgesync/Config.java)

if command -v javac >/dev/null 2>&1; then JAVAC=(javac); else JAVAC=(java -m jdk.compiler/com.sun.tools.javac.Main); fi
if command -v jar >/dev/null 2>&1; then JAR=(jar); else JAR=(java -m jdk.jartool/sun.tools.jar.Main); fi

rm -rf build dist
mkdir -p build/classes dist

# Minecraft 1.20.1 usa Java 17: el código se compila para Java 17.
# Algunos JDK de Linux no traen ct.sym (necesario para --release); entonces se usa -source/-target.
mapfile -d '' SOURCES < <(find src -name '*.java' -print0)
if ! "${JAVAC[@]}" --release 17 -encoding UTF-8 -Xlint:all -d build/classes "${SOURCES[@]}" 2>build/err.txt; then
    if grep -q "release version 17 not supported" build/err.txt; then
        "${JAVAC[@]}" -source 17 -target 17 -Xlint:all,-options -encoding UTF-8 -d build/classes "${SOURCES[@]}"
    else
        cat build/err.txt >&2
        exit 1
    fi
else
    cat build/err.txt
fi

for L in Minecraft PolyMC Prism; do
    cat > build/MANIFEST-$L.MF <<EOF
Main-Class: com.forgesync.${L}Agent
Premain-Class: com.forgesync.${L}Agent
Implementation-Title: SPG Modpack Sync ($L)
Implementation-Version: $VERSION
EOF
    "${JAR[@]}" --create --file "dist/SPGModpackSync-$L-$VERSION.jar" \
        --manifest "build/MANIFEST-$L.MF" -C build/classes .
done

rm -rf build
ls -l dist
