# J2R persistent agent context

Snapshot updated on 2026-12-01.

Read this file when starting a session in this repository. Use the current source, current user instructions and fresh tool output to resolve changes since this snapshot. Repository instructions in AGENTS.md point here.

## Product and user intent

J2R translates Java source into Rust and builds a native executable. Java developers keep their Java source and normal development workflow. The long-term goal is one-command conversion of enterprise Spring Boot applications with zero application-specific rewrites and zero manual generated-Rust edits. Deployment runs without a JVM.

The current implementation is a working prototype with versioned, restricted compatibility profiles. Universal Spring Boot coverage is an open-ended roadmap target involving Java semantics, dependencies, dynamic behavior and native integrations.

The user wants working increments with executed verification. Their established workflow requires architecture/supporting documentation and flow diagrams before substantial implementation, a buildLog.md entry at each build step explaining the change and rationale, and reproducible usage instructions. When asked which milestone comes next, describe the concrete scope and acceptance criteria. When asked to proceed or continue an active task, carry it through implementation and verification.

The specification's initial bootstrap-only stopping checkpoint has already been passed. Subsequent user requests authorized continued development toward enterprise Spring Boot support. The expanded milestone.md roadmap records that direction.

## Read these project documents

| Document | Purpose |
| --- | --- |
| [milestone.md](milestone.md) | Current ordered roadmap, DONE/TODO status and acceptance criteria. |
| [COMPATIBILITY.md](COMPATIBILITY.md) | Exact supported source shapes, framework profiles and HTTP contracts. |
| [buildLog.md](buildLog.md) | Implementation decisions, commands, actual verification results and remaining limitations. Start with its latest entries. |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Compiler/runtime architecture and incremental Mermaid flow diagrams. |
| [howToUse.md](howToUse.md) | User-facing setup, build, run and testing commands. |
| [Java2RustTranspilerSpec.md](Java2RustTranspilerSpec.md) | Product requirements, Java semantics, target architecture and original milestone plan. |
| [PLAN.md](PLAN.md) | Incremental implementation plans and acceptance notes. |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Contribution and semantic-regression expectations. |

Some early paragraphs describe earlier slices. Read the later profile sections and latest build log when determining present capability.

## Milestone position

The master roadmap contains 76 sequential milestones. Milestones 01 through 14 are DONE within their stated tested scope. Milestones 15 through 76 are TODO.

The latest language/framework feature is milestone 13, String and nullable String DTOs. Milestone 14 verified the complete existing baseline on remote Ubuntu CI. Build log steps 41 and 42 record the remote run and CI setup updates.

The first outstanding milestone is 15, application inventory and compatibility reporting. The repository is connected to https://github.com/sahilsgovekar/j2r on main. The full baseline passed in [GitHub Actions run 46678548833](https://github.com/sahilsgovekar/j2r/actions/runs/46678548833). See [the verification record](docs/ci/milestone-14.md) for environment and results. Repository-local commits use sahilsgovekar <sahilgovekarcoding@gmail.com>.

The roadmap proceeds through application inventory/reporting, production IR/compiler stages and broader Java semantics before expanding general Spring behavior and persistence. The current resumed task covers milestone 14. Milestones 15 and 16 await a new implementation request. Current user instructions determine the next task and its priority. Record external prerequisites accurately and keep authorized local progress moving.

## Current capability profiles

| Profile | Implemented scope |
| --- | --- |
| calculator-v1 | One public class with public instance int methods, one return expression, int parameters/literals and parenthesized addition/subtraction. Arithmetic wraps like Java. |
| console-v1 | The restricted public static main(String[] args) shape and ordered System.out.println(String-literal) calls. Console UTF-8 behavior has its own limits. |
| static-int-v1 | One class with public static int methods and unqualified calls to preceding declarations. Overloads differ by arity. |
| project-int-v1 | Multiple production Java files, explicit type imports, acyclic static-int calls across classes/packages and forward calls. CLI methods use qualified class/method names. |
| spring-http-v1 | Spring Boot 3.5.8 startup and one explicit JSON GET route with an int path variable and int response. |
| spring-di-record-v1 | One controller with a private final constructor-injected stateless service, an optional source service interface and an int record response. |
| spring-json-routes-v1 | Multiple supported GET/POST handlers, required int request records, response records, Jackson-style integer body conversion and method-aware routing. |
| spring-validation-v1 | Route-specific Valid, Min, Max and Positive on int request components, including Java long bounds. |
| spring-string-dto-v1 | Int/String records, nullable UTF-16 Strings, accessor copies, ordinary String/null literals, String scalar coercion, NotBlank and Size. |

The framework profiles still use a conventional single-module Maven project, one application/controller/service graph, a named shared package, a stateless one-int-argument service method, a shared response record and one shared request record where present. Multiple routes are supported within that controller. Use COMPATIBILITY.md for each profile's exact limits.

General Java local variables/control flow, primitive types beyond the accepted int subset, general object state, inheritance/dispatch, arrays, collections, general exceptions, String methods/concatenation, nested DTOs, boxed nullable numbers, persistence, Spring Security and general Spring auto-configuration remain roadmap work. The dedicated constructor/interface/record support is limited to its accepted framework shapes.

## Actual implementation layout

| Path | Responsibility |
| --- | --- |
| [proto/j2r_ir.proto](proto/j2r_ir.proto) | Shared schema for profiles, locations, expressions, methods, artifact provenance, routes, records and constraints. Java and Rust generate bindings from it. |
| [frontend/j2r-frontend/pom.xml](frontend/j2r-frontend/pom.xml) | Java 21 frontend build, JDT/Protobuf/Maven libraries, pinned classpath resources and shaded executable JAR. |
| [Project.java](frontend/j2r-frontend/src/main/java/com/j2r/Project.java) | Maven/source scanning, layout validation and secure root-POM parsing. |
| [LockedArtifact.java](frontend/j2r-frontend/src/main/java/com/j2r/LockedArtifact.java) | Explicit local JAR resolution, hashing and manifest checks. |
| [EffectiveMaven.java](frontend/j2r-frontend/src/main/java/com/j2r/EffectiveMaven.java) | Offline effective POM, parents/BOMs, scopes, transitive mediation and ordered lock verification. |
| [Analyzer.java](frontend/j2r-frontend/src/main/java/com/j2r/Analyzer.java) | JDT batch bindings, strict source extraction, call graph ordering and source expression generation. |
| [SpringHttp.java](frontend/j2r-frontend/src/main/java/com/j2r/SpringHttp.java) | Bound Boot startup and route/parameter shape validation. |
| [SpringDi.java](frontend/j2r-frontend/src/main/java/com/j2r/SpringDi.java) | Bean selection, constructor assignment, service/interface bindings and typed record/route extraction. |
| [SpringValidation.java](frontend/j2r-frontend/src/main/java/com/j2r/SpringValidation.java) | Exact supported framework classpath matching and Jakarta constraint extraction. |
| [main.rs](crates/j2r/src/main.rs) | Rust CLI, frontend invocation, generated project setup, rustfmt/Cargo orchestration and release publication. |
| [ir.rs](crates/j2r/src/ir.rs) | Protobuf loading and validation of profile/payload combinations, types, calls, routes, records and constraints. |
| [codegen.rs](crates/j2r/src/codegen.rs) | Structured quote-based Rust generation and validation predicates. |
| [runtime/spring-http](runtime/spring-http) | Separate Cargo workspace containing the native Axum server and JSON adapters. |
| [request.rs](runtime/spring-http/src/request.rs) | Streaming Jackson-compatible int JSON decoding. |
| [dto.rs](runtime/spring-http/src/dto.rs) | Typed int/String decoding, nullable UTF-16 JavaString values, serialization and String constraint helpers. |
| [lib.rs](runtime/spring-http/src/lib.rs) | HTTP routing, decode/validate/evaluate ordering and default error responses. |
| [examples](examples) | Accepted Java fixtures for all completed slices. |
| [integration-tests](integration-tests) | Java/native differential suites and unsupported-source tests. |
| [.github/workflows/ci.yml](.github/workflows/ci.yml) | Checked-in Ubuntu verification workflow. |

The compiler currently uses one Rust crate, crates/j2r, with loader/validator/emitter responsibilities in modules. Broader module/stage separation is milestone 16.

The HTTP runtime is embedded into generated projects using include_str in the Rust CLI. Its manifest, Cargo.lock and source files are compiler inputs. Root cargo test --workspace covers the compiler crate. Run the separate runtime tests as well.

Changing the shared schema requires rebuilding both frontend and compiler. Generate bindings through Maven/prost. Fix generated behavior in the compiler/runtime inputs and regenerate artifacts.

## Semantic details that must survive extensions

- Int addition/subtraction use explicit wrapping Rust operations.
- Calls and annotations are selected through resolved JDT bindings. Compilation derives behavior from source and rejects unsupported constructs with source locations.
- Class, method, record and operand references are validated before generation. Protobuf field numbers remain stable across schema extensions.
- Existing profiles and serialized defaults retain compatibility. Record component kind INT has value zero so earlier int-only artifacts keep their meaning.
- Acyclic multi-file calls are topologically ordered. Their native dispatcher uses package.Class.method plus integer arguments.
- Numeric JSON defaults match the pinned Jackson behavior. Missing/null int fields become zero, numeric strings can coerce, floats truncate inside int bounds, and invalid earlier duplicates still fail.
- JSON decoding finishes before validation. Validation finishes before controller/service evaluation. The same annotated request record can be used by validated and raw routes.
- Min/Max compare widened ints against exact signed long bounds. Positive is strictly greater than zero.
- Request Strings default to null. Response fields include null under the default Jackson inclusion contract.
- JavaString stores UTF-16 units. Size counts those units and permits null. Emoji and unpaired surrogates are covered by tests.
- Hibernate Validator 8.0.3.Final NotBlank uses String.trim(), with a U+0020 cutoff. Unicode spaces such as U+2003 and U+00A0 pass this pinned implementation.
- String coercion preserves numeric token spelling, including 2.50, 1e+03 and -0. The RawValue adapter preserves unpaired surrogates through JSON output.
- HTTP comparisons use status, content type and JSON values. Error timestamps are format-checked and normalized. Object property order and equivalent JSON escape spellings are insignificant in those tests.
- GET routing is selected before path specificity across verbs. GET /prices/calculate can reach the GET /prices/{id} conversion while POST reaches the fixed calculate route.
- Existing framework profiles require exact ordered pinned web or web-plus-validation graphs. Broader application-specific dependency support is milestone 36.
- Analysis reads project metadata and source. Input-project Maven lifecycle/plugin execution belongs to the planned isolated build path. The current differential tests execute trusted checked-in fixtures.

## Toolchains and dependency state

The checked-in Rust toolchain is 1.96.0 with Rust 2024 edition. The last recorded local environment used macOS arm64, JDK 21 and Maven 3.9. Rust tools were installed under $HOME/.cargo/bin. Verify current tools before starting implementation.

The pinned framework baseline is Spring Boot 3.5.8. The web graph contains 34 JARs. The web-plus-validation graph contains 39 JARs, including Hibernate Validator 8.0.3.Final and Jakarta Validation API 3.0.2.

JDT is pinned to 3.40.0. Java Protobuf is 3.25.5 and Rust prost is 0.13.5. The HTTP runtime pins Axum 0.8.8, Tokio 1.49.0 and serde_json 1.0.145 with raw_value enabled. Cargo.lock and the POMs are the source for the full dependency set.

Maven graph analysis is offline and uses the trusted local repository, normally ~/.m2/repository. Frontend property maven.repo.local selects another repository. The test harnesses also read J2R_MAVEN_REPOSITORY. Use an absolute path for repository overrides.

The scanner currently rejects production resource directories and general alternative source layouts. Framework annotation syntax and component shapes must match the accepted profiles. Application configuration and broader project ingestion are roadmap work.

The simple j2r-dependencies.lock stores coordinate/checksum pairs. Effective j2r-maven.lock starts with j2r-maven-lock-v1 and stores ordered scope/coordinate/checksum records. Lock generation creates a candidate file for review. Graph drift blocks the build. The frontend JAR packages the pinned framework lock resources from the fixtures. The locks pin selected JAR graphs and hashes, while POM descriptors remain trusted local-cache inputs.

## Bootstrap and current CLI

Run commands from the repository root. If needed, add the installed Rust tools to PATH.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
java -version
mvn -version
cargo --version
mvn -B -f frontend/j2r-frontend/pom.xml package
mvn -B -f examples/spring-string-dto/pom.xml \
  org.apache.maven.plugins:maven-dependency-plugin:3.8.1:build-classpath
cargo fetch --locked --manifest-path runtime/spring-http/Cargo.toml
```

The Maven fixture command populates the trusted dependency cache. Native compilation uses the Cargo cache offline. Java is needed during compilation and reference testing.

The current Rust CLI has build and validate entry points. A new output directory is required because the builder creates it exclusively. Create its parent first. A unique temporary parent makes the example repeatable.

```sh
mkdir -p build
j2r_run_root=$(mktemp -d "$PWD/build/agent-run.XXXXXX")
cargo run --locked -p j2r -- build examples/spring-string-dto "$j2r_run_root/app" \
  frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar
cargo run --locked -p j2r -- validate "$j2r_run_root/app/frontend/application.ir.pb"
J2R_ADDR=127.0.0.1:8080 "$j2r_run_root/app/release/j2r-native"
```

The server runs in the foreground. In another terminal, a POST to /prices/calculate with the following body returns HTTP 200 and includes a null note.

```sh
curl -i -H 'Content-Type: application/json' \
  -d '{"id":4,"subtotal":10,"fee":2,"name":"Ada"}' \
  http://127.0.0.1:8080/prices/calculate
```

Expected JSON is {"id":4,"price":13,"name":"Ada","note":null}. An ASCII-blank name returns 400 on the validated route. The /prices/raw route skips validation. Stop the server with Ctrl+C.

Each output has frontend/application.ir.pb, generated-rust/Cargo.toml and source, and release/j2r-native. HTTP projects also include the pinned generated Cargo.lock and runtime source. Existing build directories and binaries are machine-local artifacts. Regenerate outputs after source/compiler changes.

The frontend also exposes direct analysis and offline effective-graph resolution.

```sh
java -jar frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar \
  analyze --project examples/spring-string-dto --output build/frontend-inspect
java -jar frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar \
  resolve --project examples/spring-string-dto --output build/maven-candidate.lock
```

Use a new candidate lock filename on repeated resolve commands.

## Verification commands

After relevant changes, build the frontend and compiler/runtime and execute the affected differential suites. The complete current baseline is below.

```sh
mvn -B -f frontend/j2r-frontend/pom.xml package
cargo fmt --all -- --check
cargo test --workspace --locked
cargo fmt --manifest-path runtime/spring-http/Cargo.toml -- --check
cargo fetch --locked --manifest-path runtime/spring-http/Cargo.toml
cargo test --offline --locked --manifest-path runtime/spring-http/Cargo.toml

bash integration-tests/calculator.sh
bash integration-tests/hello-world.sh
bash integration-tests/static-calls.sh
bash integration-tests/project-int.sh
bash integration-tests/spring-classpath.sh
python3 integration-tests/spring-http.py
python3 integration-tests/spring-di-record.py
python3 integration-tests/spring-json-routes.py
python3 integration-tests/spring-validation.py
python3 integration-tests/spring-string-dto.py
```

The classpath suites populate their trusted fixture dependencies and compare ordered locks against Maven. HTTP tests compile the Java fixture with javac, start the original Spring Boot application and generated native server on ephemeral loopback ports, compare responses, and clean up their processes. Source mutations check that behavior follows edited Java. Negative cases check diagnostics and absence of newly published IR/releases.

### Latest recorded results

The unit and differential counts below passed locally in buildLog.md step 40 and on remote Ubuntu in step 42. Record fresh results for new changes.

| Verification | Recorded result |
| --- | --- |
| Frontend JUnit | 7 passed |
| Compiler Rust tests | 14 passed |
| HTTP runtime Rust tests | 6 passed |
| String DTO HTTP comparisons | 52 passed |
| Validation HTTP comparisons | 58 passed |
| JSON request/multiple-route comparisons | 51 passed |
| Constructor injection/record comparisons | 15 passed |
| Initial Spring HTTP comparisons | 14 passed |
| Remaining shell suites and negative cases | Passed |
| Remote Ubuntu CI | Passed, milestone 14 DONE. GitHub Actions run 46678548833. |

Native demo executables were run with only J2R_ADDR in their environment. macOS system-library inspection found no JVM dependency. Additional platform qualification remains roadmap work.

## Diagnostic reference

| Code | Current meaning |
| --- | --- |
| J2R-E101 | Java parsing/binding failure |
| J2R-E102 | Frontend artifact/input I/O failure |
| J2R-E103 | Frontend process/orchestration failure |
| J2R-E201 | Unsupported Java/source shape |
| J2R-E301 | Maven/project/classpath/lock failure |
| J2R-E401 | Missing constructor-injected service bean |
| J2R-E402 | Ambiguous service bean |
| J2R-E403 | Duplicate HTTP mapping |
| J2R-E404 | Unsupported/invalid request constraint syntax |
| J2R-E501 | Invalid or incompatible IR |
| J2R-E601 | Rust formatting/generation stage failure |
| J2R-E701 | Native build/output/publication failure |

Preserve stable diagnostic codes and useful source locations when extending behavior. Broader machine-readable reporting is a TODO in the roadmap.

## Continuing work and maintaining context

1. Reconcile the latest user request with milestone.md and the current implementation. Inspect repository state and existing changes before editing.
2. Read the relevant specification, compatibility and architecture sections. State the next concrete acceptance target when requested.
3. Update the plan and architecture/flow diagram for a substantial feature. Record build steps and their rationale in buildLog.md as work proceeds.
4. Extend the real source-to-IR-to-Rust path, with runtime behavior where needed. Add positive, negative and Java/native differential coverage at the affected boundary.
5. Rebuild both toolchains after schema changes and run the required tests. Preserve behavioral coverage for existing callers and profiles.
6. Update COMPATIBILITY.md, howToUse.md, examples, buildLog.md and milestone.md as their contents change.
7. Keep milestone statuses restricted to DONE and TODO with increasing numbers. Mark DONE only when its full acceptance criteria have actual evidence. A local run is evidence for local verification, and remote CI completion requires an actual remote result.
8. Refresh this snapshot when milestones, commands, architecture, limitations or verification counts change. Keep AGENTS.md pointing to this context file.
9. Finish with a concise, self-contained report of the working result, reproducible commands, actual checks and relevant limitations.

Maintain compatibility before optimization. Derive compiler output from the application's resolved source and dependency semantics. Test generated applications through their normal entry points and use stable diagnostics for unsupported constructs. Expand the supported surface deliberately with executed evidence.
