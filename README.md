# J2R prototype

J2R compiles a small Java 21 Maven project to a native Rust executable. The Calculator demonstrates the compiler pipeline for the future enterprise application profile. See [COMPATIBILITY.md](COMPATIBILITY.md) for the accepted subset and [buildLog.md](buildLog.md) for the build decisions and continuation notes.

## Build and run

Use JDK 21, Maven 3.9, and rustup with Cargo and rustfmt on PATH. The repository selects Rust 1.96.0. If rustup is installed in its default location, add `$HOME/.cargo/bin` to PATH. Maven builds the checked-in frontend. J2R analyzes the input project's POM and source without running its Maven lifecycle.

```sh
mvn -B -f frontend/j2r-frontend/pom.xml package
mkdir -p build
cargo run --locked -p j2r -- build examples/calculator build/calculator \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
./build/calculator/release/j2r-native add 2147483647 1
```

Expected output is `-2147483648`. Choose a new output directory for each build. Its parent must already exist. The native executable runs without a JVM. The Java frontend runs during compilation.

The build writes `frontend/application.ir.pb`, `generated-rust/` and `release/j2r-native` under the output directory. Inspect the validated class and method count with:

```sh
cargo run --locked -p j2r -- validate build/calculator/frontend/application.ir.pb
```

## Verify

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
mvn -B -f frontend/j2r-frontend/pom.xml package
bash integration-tests/calculator.sh
```

The differential harness runs only the checked-in Calculator fixture and a copy with a deliberate implementation change. It compares Java and Rust outputs and checks that unsupported input blocks release generation.

## Transpile HelloWorld

The example is a minimal Maven project with `HelloWorld.java` under `src/main/java`. To run your own source, use the same layout and copy the example POM or point the build at the included example.

```sh
mvn -B -f frontend/j2r-frontend/pom.xml package
mkdir -p build
cargo run --locked -p j2r -- build examples/hello-world build/hello-world \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
./build/hello-world/release/j2r-native
```

The native binary prints `Hello World`. The generated Rust source is in `build/hello-world/generated-rust/src/main.rs`. Use a fresh output directory on each build. To compare Java and native output for this profile, run `bash integration-tests/hello-world.sh`.

For a step-by-step guide to converting your own Java source, see [howToUse.md](howToUse.md).

The multi-file example exercises binding-resolved calls across packages. See the [usage guide](howToUse.md#build-a-multi-file-java-project) for its native CLI invocation and the optional locked Maven classpath.

The Spring classpath fixture verifies offline effective Maven resolution against a real Spring Boot dependency graph. See the [Maven lock workflow](howToUse.md#use-maven-parents-boms-and-transitive-dependencies).

The [Spring HTTP example](howToUse.md#run-the-native-spring-http-example) compiles a single JSON GET route into an Axum server and includes Java-versus-native HTTP tests.

The [constructor injection example](howToUse.md#run-a-service-injected-controller-with-a-record-response) wires a stateless service into the controller and returns a Java record as JSON.

The [JSON request example](howToUse.md#post-json-and-get-routes-in-the-same-application) adds POST request records alongside GET routes and compares native request binding with Jackson.

The [Jakarta validation example](howToUse.md#validate-a-json-request-record) adds @Valid, @Min, @Max and @Positive to the JSON request pipeline and checks behavior against Hibernate Validator on Spring Boot.

The [String DTO example](howToUse.md#use-names-optional-notes-and-string-validation) adds nullable names/notes, UTF-16 String preservation, @NotBlank and @Size.
