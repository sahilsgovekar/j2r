#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
jar=frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
project=examples/hello-world
mkdir -p build
work=$(mktemp -d "$PWD/build/hello-world-test.XXXXXX")
trap 'rm -rf "$work"' EXIT

compare() {
    local input=$1 output=$2
    javac -encoding UTF-8 --release 21 -d "$work/java" "$input/src/main/java/HelloWorld.java"
    cargo run --locked -p j2r -- build "$input" "$output" "$jar"
    java -Dstdout.encoding=UTF-8 -cp "$work/java" HelloWorld unused > "$work/java.txt"
    "$output/release/j2r-native" unused > "$work/rust.txt"
    diff -u "$work/java.txt" "$work/rust.txt"
    printf 'PASS console output for %s\n' "$input"
}

compare "$project" "$work/original"
cargo run --locked -p j2r -- validate "$work/original/frontend/application.ir.pb"
cp -R "$project" "$work/modified"
source=$work/modified/src/main/java/HelloWorld.java
cat > "$source" <<'JAVA'
public class HelloWorld {
    public static void main(String[] unused) {
        System.out.println("Unicode: café 🌍");
        java.lang.System.out.println("{literal}\t\"quoted\"\nnext");
        System.out.println("");
    }
}
JAVA
compare "$work/modified" "$work/ordered"

sed 's/System.out.println("");/System.out.println(42);/' "$source" > "$source.tmp"
mv "$source.tmp" "$source"
if cargo run --locked -p j2r -- build "$work/modified" "$work/rejected" "$jar" 2>"$work/errors"; then
    echo "Expected the unsupported println overload to block the build" >&2
    exit 1
fi
grep 'J2R-E201 src/main/java/HelloWorld.java:5:9' "$work/errors"
test ! -e "$work/rejected/frontend/application.ir.pb"
test ! -e "$work/rejected/release"
