#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

mkdir -p build
work=$(mktemp -d "$PWD/build/project-int-test.XXXXXX")
trap 'rm -rf "$work"' EXIT
cp -R examples/project-int "$work/project"
project=$work/project
jar=frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
repo=$work/repository
dependency=$repo/fixture/marker/1.0/marker-1.0.jar
mkdir -p "$(dirname "$dependency")" "$work/dependency"
cat > "$work/Marker.java" <<'JAVA'
package fixture;
public class Marker {
    public static int zero() { return 0; }
}
JAVA
javac --release 21 -d "$work/dependency" "$work/Marker.java"
jar --create --file "$dependency" -C "$work/dependency" .
sed 's|</project>|  <dependencies><dependency><groupId>fixture</groupId><artifactId>marker</artifactId><version>1.0</version></dependency></dependencies></project>|' \
    "$project/pom.xml" > "$work/pom"
mv "$work/pom" "$project/pom.xml"
sha=$(shasum -a 256 "$dependency" | cut -d ' ' -f 1)
printf 'fixture:marker:1.0 %s\n' "$sha" > "$project/j2r-dependencies.lock"
invoice=$project/src/main/java/billing/Invoice.java
sed 's/import pricing.Price;/import pricing.Price; import fixture.Marker;/' "$invoice" > "$work/Invoice.java"
mv "$work/Invoice.java" "$invoice"
cat > "$work/Reference.java" <<'JAVA'
public class Reference {
    public static void main(String[] args) {
        System.out.println(billing.Invoice.total(Integer.parseInt(args[0]), Integer.parseInt(args[1])));
    }
}
JAVA
javac --release 21 -cp "$dependency" -d "$work/classes" "$invoice" \
    "$project/src/main/java/pricing/Price.java" "$work/Reference.java"

build() {
    JDK_JAVA_OPTIONS="-Dmaven.repo.local=\"$repo\"" cargo run --locked -p j2r -- build "$project" "$1" "$jar"
}

build "$work/native"
native=$work/native/release/j2r-native
cargo run --locked -p j2r -- validate "$work/native/frontend/application.ir.pb"
for x in 0 7 2147483647 -2147483648; do
    for y in 0 42 2147483647 -2147483648; do
        expected=$(java -cp "$work/classes" Reference "$x" "$y")
        test "$("$native" billing.Invoice.total "$x" "$y")" = "$expected"
    done
done
test "$("$native" billing.Invoice.addFee 9 4)" = 13
test "$("$native" pricing.Price.addFee 9 4)" = 5

reject() {
    if build "$work/$1" >"$work/output" 2>"$work/errors"; then
        echo "Expected $1 to fail" >&2
        exit 1
    fi
    grep "$2" "$work/errors"
    test ! -e "$work/$1/release"
}
cp "$invoice" "$work/original"
sed 's/Price.adjust(subtotal)/Marker.zero()/' "$work/original" > "$invoice"
reject external 'J2R-E201.*call must resolve to a supported project static method'
sed 's/return subtotal + fee;/return total(subtotal, fee);/' "$work/original" > "$invoice"
reject cycle 'J2R-E201.*recursive project call graph'
cp "$work/original" "$invoice"
printf 'fixture:marker:1.0 %064d\n' 0 > "$project/j2r-dependencies.lock"
reject checksum 'J2R-E301.*SHA-256 mismatch'
printf 'Manifest-Version: 1.0\nClass-Path: extra.jar\n' > "$work/manifest"
jar --create --file "$dependency" --manifest "$work/manifest" -C "$work/dependency" .
sha=$(shasum -a 256 "$dependency" | cut -d ' ' -f 1)
printf 'fixture:marker:1.0 %s\n' "$sha" > "$project/j2r-dependencies.lock"
reject implicit-classpath 'J2R-E301.*JAR manifest Class-Path is unsupported'
printf 'PASS 16 cross-file comparisons, distinct qualified routes, and strict dependency and cycle rejection\n'
