#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
jar=frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
project=examples/calculator
mkdir -p build
work=$(mktemp -d "$PWD/build/calculator-test.XXXXXX")
trap 'rm -rf "$work"' EXIT

javac --release 21 -d "$work/java" "$project/src/main/java/example/Calculator.java" \
    integration-tests/CalculatorReference.java

compare() {
    local native=$1
    shift
    local expected actual
    expected=$(java -cp "$work/java" CalculatorReference "$@")
    actual=$("$native" "$@")
    if [[ "$actual" != "$expected" ]]; then
        printf 'FAIL %s: Java=%s Rust=%s\n' "$*" "$expected" "$actual" >&2
        return 1
    fi
    printf 'PASS %s => %s\n' "$*" "$actual"
}

cargo run --locked -p j2r -- build "$project" "$work/first" "$jar"
cargo run --locked -p j2r -- validate "$work/first/frontend/application.ir.pb"
native=$work/first/release/j2r-native
compare "$native" add 2 3
compare "$native" subtract 9 4
compare "$native" add 2147483647 1
compare "$native" subtract -2147483648 1
compare "$native" add -2147483648 -1
compare "$native" subtract 2147483647 -1
compare "$native" add -20 20
compare "$native" subtract -9 -4

# Change the Java implementation and verify that the native result follows it.
cp -R "$project" "$work/changed"
source=$work/changed/src/main/java/example/Calculator.java
sed 's/return a + b;/return (-2147483648 + a) - (b + 1);/' "$source" > "$source.tmp"
mv "$source.tmp" "$source"
javac --release 21 -d "$work/java" "$source"
cargo run --locked -p j2r -- build "$work/changed" "$work/second" "$jar"
compare "$work/second/release/j2r-native" add 2 3
compare "$work/second/release/j2r-native" add -2147483648 2147483647

sed 's/return a - b;/return a * b;/' "$source" > "$source.tmp"
mv "$source.tmp" "$source"
if cargo run --locked -p j2r -- build "$work/changed" "$work/rejected" "$jar" 2>"$work/errors"; then
    echo "Expected the unsupported multiplication to block the build" >&2
    exit 1
fi
if ! grep -q 'J2R-E201 src/main/java/example/Calculator.java:9:16' "$work/errors"; then
    cat "$work/errors" >&2
    exit 1
fi
test ! -e "$work/rejected/frontend/application.ir.pb"
test ! -e "$work/rejected/release"
printf 'PASS strict rejection of unsupported Java\n'
