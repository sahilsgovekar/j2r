# How to convert Java to Rust with J2R

J2R translates Java source that fits one of its [compatibility profiles](COMPATIBILITY.md). Arbitrary Java programs require additional compiler support or a manual port. Start by checking your source against the profiles before running a build.

## 1. Set up the tools

Use JDK 21, Maven 3.9, and rustup with Cargo and rustfmt on PATH. The repository selects Rust 1.96.0. Run the commands below from the J2R repository root.

```sh
java -version
mvn -version
cargo --version
mvn -B -f frontend/j2r-frontend/pom.xml package
```

## 2. Prepare your Java source

For a single file, copy the example Maven project. Save the Java file under `src/main/java` and match its filename to its public class name. For a package such as `com.example`, place the file under `src/main/java/com/example/`.

```text
my-java-app/
├── pom.xml
└── src/main/java/HelloWorld.java
```

Use the [HelloWorld POM](examples/hello-world/pom.xml) as a starting point. For these single-file examples, use a minimal Maven POM with Java release 21 and one production Java file. Pick one supported source shape.

- **Console** uses `public static void main(String[] args)` with zero or more `System.out.println("literal")` calls.
- **Calculator** uses public instance methods returning `int` from integer literals, parameter references, addition, and subtraction.

## 3. Build and run

Try the bundled HelloWorld project first. Replace `examples/hello-world` with the path to your own project when ready. The output directory must be new for each build, and its parent must already exist.

```sh
mkdir -p build
cargo run --locked -p j2r -- build examples/hello-world build/hello-world-demo \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
./build/hello-world-demo/release/j2r-native
```

Expected output is `Hello World`. The executable runs without a JVM. Read the generated Rust at `build/hello-world-demo/generated-rust/src/main.rs`. Make source changes in Java and rebuild into a fresh output directory.

A Calculator build uses the method name and its decimal integer arguments:

```sh
cargo run --locked -p j2r -- build examples/calculator build/calculator-demo \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
./build/calculator-demo/release/j2r-native add 2147483647 1
```

Expected output is `-2147483648`.

## 4. Handle other Java code

1. Run the original Java tests and capture expected outputs for representative inputs and edge cases.
2. Check the compatibility profile and try the build. `J2R-E101` identifies Java syntax or binding errors, `J2R-E201` identifies unsupported Java constructs, and `J2R-E301` identifies unsupported Maven configuration or layout.
3. If the unsupported part can be isolated, extract a small supported class and test it independently. For features such as loops, objects, or framework calls, extend the frontend, IR, validator and Rust emitter together, or port that code manually.
4. Compare Java and Rust outputs and observable behavior before relying on the port. The included test harnesses show how to check overflow and console output.

See the [architecture and flow diagram](ARCHITECTURE.md) when extending the translator and the [build log](buildLog.md) for implementation decisions.

The static integer profile also supports one class of public static int methods. An unqualified call can reference a preceding method in that class. Use its name and integer arguments with the native command-line adapter, as in the Calculator example.

## Build a multi-file Java project

See [examples/project-int](examples/project-int) for two classes in different packages with a cross-file call.

```sh
mkdir -p build
cargo run --locked -p j2r -- build examples/project-int build/project-int \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
./build/project-int/release/j2r-native billing.Invoice.total 10 3
```

Expected output is `12`. Put your Java package sources under the same `src/main/java` tree. Use fully qualified class and method names when invoking the native binary. Calls can target other source classes or methods declared later, provided the call graph is acyclic.

For external type binding, place each fixed-version JAR in the trusted local Maven repository (`~/.m2/repository` by default), declare it directly in the POM, and add its verified checksum to `j2r-dependencies.lock`. Each line consists of the exact `group:artifact:version`, whitespace, and its lowercase SHA-256. To specify another repository, set `JDK_JAVA_OPTIONS=-Dmaven.repo.local=/absolute/path` for the build. J2R resolves the explicit artifact list offline. External method calls still produce a diagnostic.

## Use Maven parents, BOMs and transitive dependencies

Cache the dependency POMs and JARs using your normal Maven workflow for trusted projects. J2R uses that cache offline. After building the frontend JAR, generate a candidate lock:

```sh
mkdir -p build
java -jar frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar \
  resolve --project examples/spring-classpath --output build/spring-candidate.lock
diff -u examples/spring-classpath/j2r-maven.lock build/spring-candidate.lock
```

For your own project, review the generated scope, Maven coordinate and SHA-256 records, then save the file as `j2r-maven.lock` in the project root. Builds compare the complete resolved order and hashes against the lock before binding Java types. Use one lock format per project. For the checked-in Spring classpath fixture, `bash integration-tests/spring-classpath.sh` populates the cache and checks the dependency graph against Maven. The fixture exercises dependency analysis and compiles a static integer method.

Once the fixture is cached, build the native example with its checked-in lock:

```sh
cargo run --locked -p j2r -- build examples/spring-classpath build/spring-classpath-demo \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
./build/spring-classpath-demo/release/j2r-native pilot.Price.total 19 23
```

Expected output is `42`.

## Run the native Spring HTTP example

Use the pinned Spring HTTP fixture under `examples/spring-http`. Populate the trusted local Maven repository and cache the pinned Rust HTTP dependencies once. Native compilation then uses the Cargo cache offline.

```sh
mvn -B -f examples/spring-http/pom.xml \
  org.apache.maven.plugins:maven-dependency-plugin:3.8.1:build-classpath
mvn -B -f frontend/j2r-frontend/pom.xml package
cargo fetch --locked --manifest-path runtime/spring-http/Cargo.toml
mkdir -p build
cargo run --locked -p j2r -- build examples/spring-http build/spring-http-demo \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
J2R_ADDR=127.0.0.1:8080 ./build/spring-http-demo/release/j2r-native
```

From another terminal, `curl -i -H 'Accept: application/json' http://127.0.0.1:8080/prices/4` returns HTTP 200 with the JSON body `5`. The native server defaults to `127.0.0.1:8080`. Stop it with Ctrl+C. See [the Spring HTTP profile](COMPATIBILITY.md#spring-http-profile-spring-http-v1) for the source and HTTP contract.

Run `python3 integration-tests/spring-http.py` to compare generated HTTP responses with the actual Spring Boot service. The harness uses ephemeral loopback ports and a temporary output directory.

## Run a service-injected controller with a record response

The fixture in `examples/spring-di-record` injects `PricingService` through its `Pricing` interface. The controller returns `new PriceResponse(id, pricing.price(id))`. Use the Spring HTTP setup above to populate the Maven and Cargo caches, then build into a fresh output directory.

```sh
mvn -B -f frontend/j2r-frontend/pom.xml package
mkdir -p build
cargo run --locked -p j2r -- build examples/spring-di-record build/spring-di-record-demo \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
J2R_ADDR=127.0.0.1:8080 ./build/spring-di-record-demo/release/j2r-native
```

In another terminal, run `curl -i -H 'Accept: application/json' http://127.0.0.1:8080/prices/4`. The response is HTTP 200 with the JSON object `{"id":4,"price":5}`. Generated Rust is under `build/spring-di-record-demo/generated-rust/src/main.rs`. Stop the server with Ctrl+C.

Run `python3 integration-tests/spring-di-record.py` to compare the Java and native servers. The harness also changes the service arithmetic and record fields and checks missing and ambiguous constructor bindings. See [the compatibility profile](COMPATIBILITY.md#constructor-injection-and-record-profile-spring-di-record-v1) for the supported source shapes.

## POST JSON and GET routes in the same application

The fixture in `examples/spring-json-routes` has a GET route and a POST route. Its request record is `PriceRequest(int id, int subtotal, int fee)`. The POST handler computes the service input from `request.subtotal() + request.fee()` and returns the shared response record.

After the Maven/Cargo cache setup in the Spring HTTP instructions, build into a new output directory and start the native server.

```sh
mvn -B -f frontend/j2r-frontend/pom.xml package
cargo fetch --locked --manifest-path runtime/spring-http/Cargo.toml
mkdir -p build
cargo run --locked -p j2r -- build examples/spring-json-routes build/spring-json-routes-demo \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
J2R_ADDR=127.0.0.1:8080 ./build/spring-json-routes-demo/release/j2r-native
```

From another terminal, try both routes.

```sh
curl -i -H 'Accept: application/json' http://127.0.0.1:8080/prices/4
curl -i -H 'Accept: application/json' -H 'Content-Type: application/json' \
  -d '{"id":4,"subtotal":10,"fee":2}' http://127.0.0.1:8080/prices/calculate
```

The GET response is `{"id":4,"price":5}`. The POST response is `{"id":4,"price":13}`. Both use HTTP 200. Stop the server with Ctrl+C.

Run `python3 integration-tests/spring-json-routes.py` to compare native and Java responses for JSON coercion, malformed input and multiple routes. The compatibility profile documents the supported request shape and Jackson defaults. A missing integer field defaults to zero, so an empty JSON object is accepted.

## Validate a JSON request record

The fixture in `examples/spring-validation` uses a positive ID, a subtotal between 0 and 1000, and a fee between 0 and 100. Its controller applies @Valid to /prices/calculate. The /prices/raw handler shares the request record and omits @Valid.

Populate the trusted Maven cache for the new starter and rebuild the frontend. Native compilation uses the locked dependency graphs.

```sh
mvn -B -f examples/spring-validation/pom.xml \
  org.apache.maven.plugins:maven-dependency-plugin:3.8.1:build-classpath
mvn -B -f frontend/j2r-frontend/pom.xml package
cargo fetch --locked --manifest-path runtime/spring-http/Cargo.toml
mkdir -p build
cargo run --locked -p j2r -- build examples/spring-validation build/spring-validation-demo \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
J2R_ADDR=127.0.0.1:8080 ./build/spring-validation-demo/release/j2r-native
```

In another terminal, send a valid request and a request that violates @Positive.

```sh
curl -i -H 'Content-Type: application/json' \
  -d '{"id":4,"subtotal":10,"fee":2}' http://127.0.0.1:8080/prices/calculate
curl -i -H 'Content-Type: application/json' \
  -d '{"id":0,"subtotal":10,"fee":2}' http://127.0.0.1:8080/prices/calculate
```

The first returns HTTP 200 and `{"id":4,"price":13}`. The second returns HTTP 400 with the default Boot error JSON. Missing or null IDs also become zero and fail validation. An empty request object sent to /prices/raw returns HTTP 200 because that handler omits @Valid.

Run `python3 integration-tests/spring-validation.py` for Maven graph parity, validation boundary and JSON coercion comparisons, source mutation checks and unsupported-constraint diagnostics.

## Use names, optional notes and String validation

The fixture in `examples/spring-string-dto` adds a name and optional note to the pricing request and response. The name uses @NotBlank and @Size(max = 12). The note uses @Size(max = 20) and accepts null. Size counts Java UTF-16 units, so an emoji commonly counts as two units.

```sh
mvn -B -f examples/spring-string-dto/pom.xml \
  org.apache.maven.plugins:maven-dependency-plugin:3.8.1:build-classpath
mvn -B -f frontend/j2r-frontend/pom.xml package
cargo fetch --locked --manifest-path runtime/spring-http/Cargo.toml
mkdir -p build
cargo run --locked -p j2r -- build examples/spring-string-dto build/spring-string-dto-demo \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
J2R_ADDR=127.0.0.1:8080 ./build/spring-string-dto-demo/release/j2r-native
```

In another terminal, send a name and omit the optional note.

```sh
curl -i -H 'Content-Type: application/json' \
  -d '{"id":4,"subtotal":10,"fee":2,"name":"Ada"}' \
  http://127.0.0.1:8080/prices/calculate
```

The response is HTTP 200 with `{"id":4,"price":13,"name":"Ada","note":null}`. A missing, null or ASCII-whitespace-only name returns 400 on the validated route. Sending the same body to /prices/raw skips validation. Fields can be copied into responses or populated with ordinary String and null literals.

Run `python3 integration-tests/spring-string-dto.py` to compare nullable fields, escaped text, Unicode, UTF-16 length checks and scalar coercion against Spring Boot. It also changes record order, names, bounds and response literals and verifies unsupported String operations fail at build time.

## Verify the baseline on GitHub Actions

The Prototype CI workflow runs on pushes, pull requests and manual dispatch in the connected repository. It sets up Java 21, explicitly installs Rust 1.96.0 and runs the frontend, compiler, HTTP runtime and all ten integration suites on Ubuntu 24.04.

The [milestone 14 verification record](docs/ci/milestone-14.md) documents the first successful remote baseline, including cold Maven-cache setup and 190 Java/native HTTP comparisons. The executable setup and verification commands are also listed in [AGENT.md](AGENT.md#verification-commands).

With GitHub CLI signed in, inspect and monitor runs using the following commands.

```sh
gh run list --repo sahilsgovekar/j2r --workflow "Prototype CI"
gh run watch RUN_ID --repo sahilsgovekar/j2r --exit-status
```

Replace RUN_ID with the run shown by the first command. The Actions page also supports manually starting the workflow through Run workflow.
