#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

mkdir -p build
work=$(mktemp -d "$PWD/build/spring-classpath-test.XXXXXX")
trap 'rm -rf "$work"' EXIT
project=$work/project
cp -R examples/spring-classpath "$project"
jar=frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
repository=${J2R_MAVEN_REPOSITORY:-"$HOME/.m2/repository"}

# This Maven invocation runs only against the checked-in test fixture.
mvn -B -f examples/spring-classpath/pom.xml -Dmaven.repo.local="$repository" \
    org.apache.maven.plugins:maven-dependency-plugin:3.8.1:build-classpath \
    -DincludeScope=runtime -Dmdep.outputFile="$work/maven-classpath"
export JDK_JAVA_OPTIONS="${JDK_JAVA_OPTIONS:+$JDK_JAVA_OPTIONS }-Dmaven.repo.local=\"$repository\""

java -jar "$jar" resolve --project "$project" --output "$work/candidate.lock"
cmp "$project/j2r-maven.lock" "$work/candidate.lock"
python3 - "$repository" "$work/maven-classpath" "$work/candidate.lock" <<'PY'
import hashlib
import os
import sys
from pathlib import Path

repo, classpath, lock = map(Path, sys.argv[1:])
reference = []
for item in classpath.read_text().strip().split(os.pathsep):
    path = Path(item)
    group_and_artifact, version, filename = path.relative_to(repo).parts[:-2], path.parent.name, path.name
    group = ".".join(group_and_artifact[:-1])
    artifact = group_and_artifact[-1]
    assert filename == f"{artifact}-{version}.jar"
    reference.append(f"{group}:{artifact}:{version} {hashlib.sha256(path.read_bytes()).hexdigest()}")
actual = [line.split(" ", 1)[1] for line in lock.read_text().splitlines()[1:]
          if not line.startswith("provided ")]
assert actual == reference, "J2R runtime classpath differs from Maven"
PY

cargo run --locked -p j2r -- build "$project" "$work/native" "$jar"
test "$("$work/native/release/j2r-native" pilot.Price.total 19 23)" = 42

reject() {
    if cargo run --locked -p j2r -- build "$project" "$work/$1" "$jar" >"$work/out" 2>"$work/errors"; then
        echo "Expected $1 to fail" >&2
        exit 1
    fi
    grep "$2" "$work/errors"
    test ! -e "$work/$1/release"
}
awk 'NR == 2 { saved = $0; next } { print } NR == 3 { print saved }' \
    "$work/candidate.lock" > "$project/j2r-maven.lock"
reject changed-order 'J2R-E301.*order or checksums differ'

sed 's|<artifactId>spring-boot-starter-web</artifactId>|<artifactId>spring-boot-starter-web</artifactId><scope>runtime</scope>|' \
    examples/spring-classpath/pom.xml > "$project/pom.xml"
java -jar "$jar" resolve --project "$project" --output "$work/runtime-only.lock"
cp "$work/runtime-only.lock" "$project/j2r-maven.lock"
reject runtime-only 'J2R-E101.*org.springframework'
printf 'PASS Spring Boot parent and BOM graph, ordered Maven parity, lock drift and runtime-only binding rejection\n'
