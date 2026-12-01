# Build log

## 1. Workspace and scope

The workspace contained only Java2RustTranspilerSpec.md and had no Git metadata. Local tools were GraalVM Java 21.0.7, Maven 3.9.16 and Rust 1.96.0 under ~/.cargo/bin.

The user's request for a working prototype adds a minimal native build to the spec's initial frontend/IR checkpoint. The Calculator is the first enterprise compiler slice because it exercises source discovery, binding resolution, serialization, validation and Java numeric semantics without a managed heap or framework adapter. PLAN.md defines the acceptance criteria.

## 2. Toolchains and IR contract

Pinned the frontend dependencies and Rust toolchain. Both builds generate their bindings from proto/j2r_ir.proto. The profile uses typed expression variants and parameter indices so the backend can validate operands before generating Rust. Source locations travel with every represented expression. The profile and schema version are explicit so later language coverage requires a deliberate compatibility decision.

## 3. Frontend

Implemented a fail-closed Maven scanner for the minimal POM and a JDT Java 21 analyzer with preview disabled. Scanning the entire production source root keeps ignored declarations from silently disappearing. The scanner reads the input POM directly with external XML access disabled and never invokes Maven on it. The extractor matches resolved parameter bindings and rejects syntax outside the profile. The frontend publishes a complete Protobuf file by atomic rename after successful analysis.

## 4. Rust validation and native build

Added Protobuf loading and checks for profile, schema, locations, methods, operand indices and expression structure. Used quote for syntax generation and compiler-assigned Rust identifiers to avoid collisions with Rust keywords. Explicit wrapping operations preserve Java int arithmetic. The native project has zero dependencies and builds offline. Each invocation uses a fresh output directory so a failed build cannot be mistaken for an earlier release.

## 5. Tests and handoff

Added JUnit tests for source locations, binding-derived operands and serialized round-trip, plus negative cases for unsupported arithmetic, missing symbols and dependency declarations. Added Rust round-trip and malformed IR tests. The differential script compares normal values, signed boundary cases and an edited copy of the fixture. The edited implementation checks that the binary follows the source. The script also verifies that a rejected build publishes neither IR nor a release. CI runs these same commands on Ubuntu with Java 21.

## 6. Verification fixes

The first native integration run passed in the system temporary directory. Running the README command under the repository exposed a separate Cargo failure. The generated manifest inherited the enclosing compiler workspace and Cargo refused to build it. The generated manifest now declares its own workspace. The differential harness now builds under the repository too, so CI covers the documented output layout.

## 7. Next milestone

Extend the core profile with primitive-only static methods and calls within the analyzed project. Require binding-backed call targets, validated signatures and operand types, deterministic method IDs and differential tests for nested calls, overload resolution, evaluation order and overflow. Resolve dependency policy and artifact provenance before adding external libraries. A Spring/Axum HTTP contract pilot can follow once the Java semantics it needs have differential coverage.

## 8. Local acceptance results

| Command | Result |
| --- | --- |
| `mvn -B -f frontend/j2r-frontend/pom.xml package` | 4 JUnit tests passed. The shaded frontend JAR was built. |
| `cargo fmt --all -- --check` | Passed. |
| `cargo test --workspace --locked` | 2 Rust tests passed. |
| `bash integration-tests/calculator.sh` | 10 Java/Rust comparisons matched, including the edited source. Unsupported multiplication was rejected at its source location before any IR or release was published. |
| `cargo run --locked -p j2r -- build examples/calculator build/calculator frontend/j2r-frontend/target/j2r-frontend-0.1.0.jar` | Produced Protobuf IR, generated Cargo source and an arm64 macOS executable. |
| `cargo run --locked -p j2r -- validate build/calculator/frontend/application.ir.pb` | Reported two Calculator methods under calculator-v1. |
| `env -i ./build/calculator/release/j2r-native add 2147483647 1` | Printed `-2147483648`. `otool -L` listed only the macOS system library. |

Local verification used arm64 macOS. The Ubuntu CI workflow is checked in and has yet to run remotely. Build-time dependency provenance, artifact checksums, SBOM generation and resource isolation are future hardening work.

## 9. Console extension design

Added the architecture flow diagram, plan and console profile before coding. A separate profile lets the prototype support Java's main entry point while retaining Calculator IR and its native adapter. The first console slice models an ordered sequence of binding-checked println calls with string literals. The output contract is UTF-8 on Unix, which can be compared byte for byte against Java.

## 10. Console IR and code generation

Added a console payload at a new Protobuf field number. Calculator artifacts retain their original version and fields. The frontend checks that the qualifier names the JDK System type so an expression with side effects cannot masquerade as a static field reference. Print operations require a resolved JDK println(String) call and a literal whose decoded value has valid UTF-16 pairing. Rust validates that the payload matches the selected profile and passes the decoded value as a format argument.

## 11. Console examples and verification

Added the exact HelloWorld source as a minimal Maven example. The new differential harness compares stdout files byte for byte, exercises ordered output, Unicode, Java escapes, braces and empty strings, and checks that an unsupported println overload blocks artifact publication. JUnit covers binding-derived text and rejection of an unpaired surrogate. The Rust unit test verifies console payload shape and distinguishes an empty literal from a missing one. Added the console harness to CI alongside Calculator.

## 12. Console acceptance results

`mvn -B -f frontend/j2r-frontend/pom.xml package` passed 6 tests. `cargo fmt --all -- --check` passed, and `cargo test --workspace --locked` passed 3 tests. Both integration scripts passed locally on macOS. Calculator matched Java for all 10 cases and rejected unsupported multiplication. HelloWorld matched Java for both tested programs, and unsupported println(int) produced J2R-E201 at the statement location. The README build command produced the native executable under build/hello-world. It printed Hello World with an empty environment and linked only the macOS system library. The updated Ubuntu CI workflow has yet to run remotely.

## 13. Usage guide

Added howToUse.md with the expected Maven layout, HelloWorld and Calculator commands, output paths and diagnostic guidance. It also describes how to isolate, extend or manually port Java code outside the supported profiles.

## 14. Spring Boot target and first compiler increment

The spec’s customer-management service is the acceptance target. Reaching it requires multi-file binding, dependency resolution, object identity and initialization, exception semantics, and framework adapters. This increment isolates binding-resolved static calls with primitive arguments. A separate profile and deterministic declaration indices retain the previous wire contracts. Calls can target preceding declarations, giving the Rust validator a simple acyclicity check until recursion and Java stack overflow semantics are modeled.

## 15. Static-call implementation and verification

Added the static-int-v1 profile, a typed Protobuf call expression, JDT binding-to-index resolution, and Rust validation of the call target and arity. Generated Rust dispatches overloads by name and arity at the CLI and by resolved declaration index internally. Added the source-derived pricing fixture to the integration suite and wired it into Ubuntu CI.

Local macOS verification passed Maven packaging (7 tests), Rust formatting, Cargo tests (4 tests), and all three differential scripts. The pricing fixture matched Java for 16 input pairs, including nested calls and overflow. Both CLI overloads worked. Recursion produced J2R-E201 before release publication. Calculator passed all 10 comparisons and HelloWorld passed both output comparisons. Remote CI remains unverified. Spring Boot project ingestion, adapters and behavioral parity remain open against the gates in PLAN.md.

## 16. Multi-file binding and locked classpaths

Use one JDT batch for the entire source root, then order methods by their resolved call edges. This allows forward and cross-file calls while keeping the native call graph acyclic. Method routes include the declaring class to distinguish matching names across classes. Keep existing single-file profiles on their existing path. For the first dependency milestone, accept an explicit, ordered classpath of fixed Maven coordinates with SHA-256 locks and resolve jars from the local Maven repository. This establishes artifact identity and real external binding without executing project builds. Effective POM inheritance and transitive graph discovery remain separate steps.

## 17. Project profile and dependency validation

Implemented deterministic batch binding, call graph ordering, and qualified native method names. The local resolver verifies SHA-256 and rejects manifest Class-Path entries because those could introduce jars absent from the lock. The integration fixture binds a type from a generated local Maven artifact and verifies that calling its API is blocked. It also covers forward calls, a call across packages, matching method names in two classes, cyclic calls and checksum mismatches.

## 18. Multi-file acceptance results

Maven packaging passed 7 Java tests. Rust formatting and all 4 Rust tests passed. All four integration scripts passed locally. The new suite matched 16 Java/native input pairs and checked both class-qualified routes, rejection of recursive calls, unsupported external API calls, incorrect checksums and implicit manifest classpaths. The documented multi-file command produced a native executable that returned 12 with an empty environment. Ubuntu CI has yet to run remotely. Effective POM and transitive dependency resolution remain open before the Spring Boot pilot can consume its Maven dependency graph.

## 19. Effective Maven model and transitive graph design

Keep the explicit offline classpath profile for existing inputs. Add an effective-model path backed by pinned Maven Model Builder and Maven Resolver libraries. Resolve repository parents, imported BOMs and transitives from a trusted local repository without starting Maven or processing build plugins. A separate lock command lets a developer review the ordered coordinates and SHA-256 hashes before using that graph for analysis. The acceptance fixture uses Spring Boot's published parent and starter graph to exercise real Maven metadata while keeping the translated Java body inside the existing integer profile.

## 20. Resolver implementation and scope policy

Added an offline frontend resolve command and a separate effective Maven lock format. The trusted repository supplies the parent, BOMs, descriptors and jars. Maven's effective model handles inherited properties and dependency management. Resolver graph mediation supplies the selected artifact order. The lock includes the effective scope so JDT uses only compile and provided jars while the runtime graph remains recorded in IR. Runtime-only imports are rejected. A restricted set of JVM and OS properties supports standard model profile activation, and the lock detects changes to the resulting graph.

## 21. Effective Maven acceptance results

Maven packaging passed all 7 Java tests. Rust formatting and all 4 Rust tests passed. Calculator, HelloWorld, static-call and multi-file integration suites passed locally. The Spring classpath suite matched Maven's ordered list and SHA-256 hashes for all 34 runtime JARs. The checked-in Spring Boot 3.5.8 parent supplies the Java release setting and starter version, and JDT bound a type from the transitive Spring Web JAR. Reordering the lock failed before publication. Moving the starter to runtime scope prevented JDT from resolving that import. The documented native fixture returned 42 with an empty process environment.

The fixture establishes Maven resolution and Spring type binding. Spring annotations, dependency injection, bootstrapping and HTTP parity are next-stage work. The lock describes the selected JAR graph, and POM descriptors remain trusted local cache inputs. The updated Ubuntu workflow has yet to run remotely.

## 22. Spring HTTP slice design

Use the verified Spring Boot 3.5.8 starter-web graph for a two-class application with a conventional boot entry point and one controller. Validate the Spring annotation and boot call bindings before lowering the route. Reuse the typed Java int expression tree for the handler, and generate an Axum server against a pinned Cargo lock. Establish the HTTP contract by running the same requests against the original Spring application and the native binary.

## 23. Route extraction and native runtime

Captured Spring Boot reference responses before implementing error rendering. The Java service uses application/json for the supported success and error requests and emits a timestamp, status, error label and path for errors. The default integer converter accepts embedded whitespace and hexadecimal prefixes, so the runtime implements those cases explicitly. The frontend restricts extraction to the tested starter-web artifact graph and verifies the bound boot call, annotations and parameter name. The generator embeds the pinned Axum manifest and lock and reuses the existing wrapping int code generator.

## 24. Spring HTTP acceptance results

Maven packaging passed 7 Java tests. The compiler passed 5 Rust tests, the HTTP runtime passed its conversion test, and both Rust formatting checks passed. The Calculator, HelloWorld, static calls, multi-file and Spring classpath integration suites passed. The new HTTP suite started the actual Spring Boot reference and native Axum process on separate ephemeral ports. All 14 GET comparisons matched status, content type and body under the documented contract. Errors used matching JSON fields after checking and removing the variable timestamps. Changing the controller path and arithmetic changed both servers' results. A mismatched path variable emitted J2R-E201 and produced no release. The generated macOS binary was inspected with otool and links only system libraries. The updated Ubuntu CI workflow has yet to run remotely.

## 25. Constructor injection and record response design

This increment adds a separate spring-di-record-v1 profile. One constructor-injected, stateless service supplies pure integer behavior and the controller constructs a record response. The optional service interface gives the compiler a concrete way to distinguish unique, missing and ambiguous bean candidates. The IR will preserve the selected binding, service body, record components and constructor argument expressions. This permits explicit native wiring and validates the new boundary without introducing managed-object lifetime behavior.

## 26. Bean selection and response lowering

Added explicit service binding, record component and service-call Protobuf messages. JDT verifies the private final field assignment, finds assignment-compatible @Service candidates, checks the resolved interface override, and verifies the canonical response constructor. The Rust validator checks binding owners, method and constructor arity, component names, locations and the permitted service-call context. The generated program constructs native service and controller structs once. Its handler evaluates the record arguments and maps the declared Java component names to JSON values.

## 27. Differential coverage for DI and record JSON

The fixture uses a Pricing interface, a single @Service implementation, a constructor-injected controller and a two-int response record. The HTTP harness compares decoded JSON objects so property order has no significance, while verifying field names and exact integer values. It preserves status and content-type comparisons and checks timestamp format before removing only the variable timestamp in error responses. Mutated source changes the service arithmetic, response component names and arity, route path and service-call argument. A second reference run covers direct concrete-type injection. Negative builds cover missing and ambiguous beans, a custom record accessor and manual service construction.

## 28. Constructor injection and record acceptance results

Local macOS verification completed with the following commands.

| Command | Result |
| --- | --- |
| `mvn -B -f frontend/j2r-frontend/pom.xml package` | All 7 Java tests passed and the frontend JAR was rebuilt. |
| `cargo fmt --all -- --check` and the HTTP runtime formatting check | Passed. |
| `cargo test --workspace --locked` | All 7 compiler tests passed, including record round-trip, constructor arity and invalid service-call context checks. |
| `cargo test --offline --locked --manifest-path runtime/spring-http/Cargo.toml` | The path conversion test passed. |
| `python3 integration-tests/spring-di-record.py` | All 15 new HTTP cases matched the real Spring Boot reference on status, content type and JSON values. Missing and ambiguous bean candidates produced J2R-E401 and J2R-E402. Custom record accessors and manual service construction produced source-located J2R-E201 diagnostics before artifact publication. |
| `python3 integration-tests/spring-http.py` | All 14 existing HTTP comparisons and its negative case passed. |
| Existing Calculator, HelloWorld, static calls, multi-file and Spring classpath scripts | All passed. |
| Documented build under `build/spring-di-record-demo` | Produced validated IR, generated Rust and the native server. It returned HTTP 200 and `{"id":4,"price":5}` with only J2R_ADDR supplied in its environment. |

The generated macOS executable links only system libraries. The updated Ubuntu CI workflow has yet to run remotely. The profile is limited to a single stateless service and a plain all-int record, with the HTTP restrictions documented in COMPATIBILITY.md.

## 29. Request records and multiple-route design

Extend the constructor-injection profile with multiple GET/POST handlers and one plain all-int request record. Keep the existing route fields and profiles readable and add a typed route table for the new profile. Resolve request accessors by JDT binding and preserve their component indices in IR. Establish Jackson's primitive-int body behavior against the Java reference before implementing native decoding. HTTP differential tests will cover valid bodies, absent or invalid fields, malformed JSON and route composition.

## 30. JSON binding and route generation

Added a typed route-table message, request-record metadata and an indexed request-access expression. The frontend resolves @PostMapping, @RequestBody and canonical record accessors through the locked classpath. It supports multiple controller methods and detects duplicate mappings after normalizing path-variable names. The Rust validator checks route-handler references, request component indices, record arity and method-specific input contexts.

The runtime uses separate GET and POST routers before the shared fallback. This preserves Spring's method-first route choice for the overlapping GET /prices/{id} and POST /prices/calculate paths. A streaming JSON visitor implements the observed Jackson int defaults and coercions and checks every duplicate field occurrence. The generated handlers keep request component indices tied to the source record declaration order.

## 31. JSON request differential coverage

The new suite compares the two-route fixture with its real Spring Boot reference for JSON coercions, overflow, missing and null fields, unknown and duplicate properties, malformed roots and bodies, content types and method/path overlaps. A mutated fixture reorders and renames request components, changes service arithmetic and response field names, changes a POST path and adds a third route. These changes verify that input binding and route generation follow Java source. Negative builds cover optional-body annotations, PUT mappings, a non-int record component and duplicate POST mappings.

The native executable was also run with only its loopback address in the process environment. POST /prices/calculate returned HTTP 200 and {"id":4,"price":13}. System-library inspection found no JVM dependency.

## 32. JSON request and multiple-route acceptance results

| Command | Local result |
| --- | --- |
| `mvn -B -f frontend/j2r-frontend/pom.xml package` | All 7 Java tests passed and the frontend was rebuilt. |
| Both compiler and HTTP runtime Rust formatting checks | Passed. |
| `cargo test --workspace --locked` | All 9 tests passed, including route-table round-trip, invalid handler references, request access contexts and duplicate path patterns. |
| `cargo test --offline --locked --manifest-path runtime/spring-http/Cargo.toml` | All 3 tests passed, including Jackson int coercions and invalid duplicate fields. |
| `python3 integration-tests/spring-json-routes.py` | All 51 HTTP comparisons matched Spring Boot. All 4 unsupported-source cases blocked IR and release publication with source-located diagnostics. |
| Existing Spring DI and single-route HTTP differential suites | All 15 and 14 comparisons passed respectively, along with their rejection cases. |
| Calculator, HelloWorld, static calls, multi-file and Spring classpath suites | All passed. |
| Native artifact under `build/spring-json-routes` | Validated as two HTTP routes. Returned HTTP 200 and {"id":4,"price":13} for the documented POST body with only J2R_ADDR in its environment. |

Verification ran on macOS arm64. The generated executable links only system libraries. Ubuntu CI now includes the new suite and has yet to run remotely. Request and response records remain limited to plain int components under the declared UTF-8 JSON contract.

## 33. Jakarta request validation design

Add a pinned Spring Boot starter-validation graph and a spring-validation-v1 profile. Preserve constraint kinds, integral long bounds and source locations in the request-record IR. Record @Valid activation on each POST route so the same annotated DTO can be used by validated and unvalidated handlers. Run validation after JSON coercion and defaults and before controller/service evaluation. Compare the normal Boot JSON error response and successful boundary cases with the Java service.

## 34. Validation lowering and activation

Locked the 39-JAR Spring Boot web-plus-validation graph and packaged it as a frontend support profile. JDT resolves constraint annotation types and declared member values, including integral long constants. The IR stores typed constraints with optional bounds and source locations and preserves @Valid on individual POST routes. Unsupported annotations or explicit message/group/payload attributes produce J2R-E404.

The backend validates constraint kinds, bound presence and route activation context. It generates comparisons after widening each int to i64 so bounds outside the int range retain Java behavior. The runtime decodes the whole request before applying the generated predicate and calls the controller only after that predicate succeeds. A runtime regression test checks that invalid input cannot reach the controller and that floating-point coercion happens before validation.

## 35. Validation differential coverage

The new suite verifies the ordered 39-JAR validation lock against Maven and compares validated and raw handlers with the actual Spring Boot service. It covers inclusive bounds, missing/null primitive fields, numeric-string and floating-point coercions, duplicate properties, decoding errors, unsupported media types and method/path errors.

Source mutations reorder and rename request components, change constraint values using a compile-time expression, and move @Valid to the other POST route. Wide-bound cases exercise Long.MIN_VALUE, Long.MAX_VALUE and bounds just outside int range. An impossible interval rejects every validated request while the raw route remains usable. Removing @Valid from every route preserves the DTO constraints as metadata and skips their activation. Unsupported constraints, containers and explicit custom attributes are checked for J2R-E404 before artifact publication.

## 36. Jakarta validation acceptance results

| Command | Local result |
| --- | --- |
| `mvn -B -f frontend/j2r-frontend/pom.xml package` | All 7 Java tests passed and the frontend was rebuilt with both pinned Spring classpath resources. |
| Both Rust formatting checks | Passed. |
| `cargo test --workspace --locked` | All 11 compiler tests passed, including long-bound round-trip, constraint metadata and route-activation validation. |
| `cargo test --offline --locked --manifest-path runtime/spring-http/Cargo.toml` | All 4 runtime tests passed, including validation after decoding and before controller invocation. |
| `python3 integration-tests/spring-validation.py` | All 58 HTTP comparisons matched the Java reference. The ordered 39-JAR validation graph and hashes matched Maven. All 4 unsupported constraint/attribute cases produced source-located J2R-E404 before publishing IR or a release. |
| Previous JSON, DI and single-route HTTP suites | All 51, 15 and 14 comparisons passed respectively, along with their rejection cases. |
| Calculator, HelloWorld, static calls, multi-file and Spring classpath suites | All passed. |
| Documented build under `build/spring-validation-demo` | Produced validated IR for three routes and the native server. It returned 200 for the valid example, 400 for a zero ID on the @Valid route, and 200 for an empty object on the raw route with only J2R_ADDR in its environment. |

Verification ran on macOS arm64. System-library inspection found no JVM dependency in the executable. The Ubuntu workflow includes the new suite and has yet to run remotely. The profile covers default-group validation on plain int request components with the default Boot JSON error shape.

## 37. String and nullable DTO design

Extend the JSON record boundary with explicitly typed int and nullable String components. Preserve Java String values as UTF-16 code units so validation length follows Java even for supplementary characters. Bind @NotBlank and @Size through JDT and retain per-route @Valid activation. Check the pinned Jackson and Hibernate Validator behavior for scalar coercions, missing/null fields, escapes and whitespace before choosing the native JSON mapping.

## 38. Typed strings and UTF-16 runtime

Added component kinds, UTF-16 literals and typed String constraints to the Protobuf contract. The frontend binds String accessors and accepts String/null literals in response construction. The backend checks every response expression against the target component type and rejects String values in numeric arithmetic or service calls.

The runtime stores Strings as UTF-16 units. A RawValue-backed JSON adapter preserves escaped unpaired surrogates and scalar token spelling without converting Java Strings to Rust Unicode scalar strings. Generated records implement serialization directly so surrogate values survive through output. The typed decoder shares the established integer deserializer and the HTTP decoding/validation pipeline. Hibernate Validator bytecode and reference requests confirmed NotBlank uses trim's U+0020 cutoff, and Size uses UTF-16 length.

## 39. String differential coverage

Added comparisons for missing/null fields, null inclusion, ASCII controls, Unicode spaces, combining characters, emoji boundaries, unpaired surrogates, JSON escapes, numeric/boolean coercion and duplicate fields. A changed fixture reorders and renames fields, changes Size bounds, adds a surrogate-containing Java literal and changes service arithmetic. A web-only fixture checks nullable String DTOs without a validation provider. Negative cases cover invalid Size bounds/attributes, incompatible constraints and unsupported String methods and concatenation.

The former unsupported-component regression used a String field. String fields are now supported, so that negative fixture now uses a boolean component to retain its unsupported-type check.

## 40. String and nullable DTO acceptance results

| Command | Local result |
| --- | --- |
| `mvn -B -f frontend/j2r-frontend/pom.xml package` | All 7 Java tests passed and the frontend was rebuilt. |
| Both Rust formatting checks | Passed. |
| `cargo test --workspace --locked` | All 14 compiler tests passed, including nullable UTF-16 round-trip, typed expression checks, invalid code units and String constraint metadata. |
| `cargo test --offline --locked --manifest-path runtime/spring-http/Cargo.toml` | All 6 tests passed, including scalar spelling, unpaired surrogates, nulls and pinned NotBlank/UTF-16 Size behavior. |
| `python3 integration-tests/spring-string-dto.py` | All 52 HTTP comparisons matched Spring Boot. All 6 unsupported String/constraint cases produced source-located diagnostics before publishing IR or a release. |
| Earlier validation, JSON, DI and single-route HTTP suites | All 58, 51, 15 and 14 comparisons passed respectively, along with their rejection cases. |
| Calculator, HelloWorld, static calls, multi-file and Spring classpath suites | All passed. |
| Documented build under `build/spring-string-dto-demo` | Produced validated IR for three routes and the native server. With only J2R_ADDR supplied in its environment, a valid request returned 200 and {"id":4,"price":13,"name":"Ada","note":null}, while an ASCII-blank name returned 400. |

Verification ran on macOS arm64. The executable links only system libraries. The Ubuntu workflow includes the new suite and has yet to run remotely. String support covers nullable DTO fields, direct accessor copies, ordinary literals and nulls under the declared profile.

## 41. Milestone 14 remote CI verification

The repository is now connected to https://github.com/sahilsgovekar/j2r on main, and GitHub CLI authentication is available. The first Prototype CI run is https://github.com/sahilsgovekar/j2r/actions/runs/46678548833 at commit f1ed65c3df13ec9955937967c24651eeceaf940f. Its GitHub-hosted Ubuntu execution is the baseline evidence for this milestone. Check every compiler, frontend, runtime and differential-test step and resolve actual failures before updating completion status. Repository-local author and committer defaults remain sahilsgovekar <sahilgovekarcoding@gmail.com>.

## 42. Milestone 14 remote acceptance results

GitHub Actions run 46678548833 completed successfully at https://github.com/sahilsgovekar/j2r/actions/runs/46678548833. The prototype job ran from 15:23:50 to 15:30:25 UTC on 2026-12-01 using GitHub-hosted Ubuntu 24.04.5, runner image 20261122.23.1, Temurin 21.0.13+2 and Rust 1.96.0. It tested commit f1ed65c3df13ec9955937967c24651eeceaf940f.

The remote logs confirm 7 Java tests, 14 compiler Rust tests, 6 HTTP runtime Rust tests, both formatting checks, all five shell integration suites and all five Python HTTP suites passed. The HTTP counts were 14, 15, 51, 58 and 52, totaling 190 comparisons. The Java setup log reported a Maven cache miss, and the recorded Maven/Cargo setup populated and verified the required dependencies successfully.

The run exposed deprecation warnings for Java setup v4 and implicit rustup toolchain installation. Updated checkout and Java setup to v5 for Node 24 support and added explicit pinned Rust installation, and added manual dispatch for repeat runs. The workflow update and completion documentation will be checked by the next push-triggered run.

Marked milestone 14 DONE and refreshed the handoff, roadmap and usage documentation. The detailed evidence is in docs/ci/milestone-14.md. Milestones 15 and 16 remain TODO.
