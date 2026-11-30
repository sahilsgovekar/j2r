#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

mkdir -p build
work=$(mktemp -d "$PWD/build/static-calls-test.XXXXXX")
trap 'rm -rf "$work"' EXIT
project=$work/java-project
mkdir -p "$project/src/main/java"
cp examples/calculator/pom.xml "$project/pom.xml"
source=$project/src/main/java/Pricing.java
cat > "$source" <<'JAVA'
public class Pricing {
    public static int adjust(int x) { return x + 1; }
    public static int adjust(int x, int y) { return x - y; }
    public static int total(int x, int y) { return adjust(adjust(x), adjust(y)); }
}
JAVA
cat > "$work/PricingReference.java" <<'JAVA'
public class PricingReference {
    public static void main(String[] args) {
        System.out.println(Pricing.total(Integer.parseInt(args[0]), Integer.parseInt(args[1])));
    }
}
JAVA

jar=frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
javac --release 21 -d "$work/classes" "$source" "$work/PricingReference.java"
cargo run --locked -p j2r -- build "$project" "$work/native" "$jar"
native=$work/native/release/j2r-native
for x in 0 7 2147483647 -2147483648; do
    for y in 0 42 2147483647 -2147483648; do
        expected=$(java -cp "$work/classes" PricingReference "$x" "$y")
        actual=$("$native" total "$x" "$y")
        [[ "$actual" == "$expected" ]]
    done
done
[[ $("$native" adjust 4) == 5 ]]
[[ $("$native" adjust 4 2) == 2 ]]
sed 's/return x + 1;/return adjust(x);/' "$source" > "$source.tmp"
mv "$source.tmp" "$source"
if cargo run --locked -p j2r -- build "$project" "$work/rejected" "$jar" 2>"$work/errors"; then
    echo "Expected recursion to block the build" >&2
    exit 1
fi
grep 'J2R-E201.*call must resolve to a preceding static method' "$work/errors"
test ! -e "$work/rejected/release"
printf 'PASS 16 differential static-call cases, two CLI overloads, and strict rejection of recursion\n'
