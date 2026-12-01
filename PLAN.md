# Prototype plan

1. Bootstrap a pinned Rust workspace, Maven frontend, shared schema, Calculator fixture and CI.
2. Analyze a minimal dependency-free Java 21 Maven project using JDT bindings. Emit deterministic, versioned Protobuf with source locations. Verify round-trip and rejection paths.
3. Validate the IR in Rust and emit a standalone Cargo project. Compare native and Java outputs for ordinary inputs and both overflow boundaries.
4. Record verification and the next compatibility gate in buildLog.md.

Files are grouped under `proto/`, `frontend/j2r-frontend/`, `crates/j2r/`, `examples/calculator/`, `integration-tests/` and `.github/workflows/`. Root files cover build configuration, compatibility and handoff. The supplied specification stays as the product roadmap.

## HelloWorld extension

1. Document the console entry-point flow and compatibility contract before implementation.
2. Extend the shared schema with a console profile while preserving existing Calculator fields and behavior.
3. Recognize the exact Java main and println bindings, validate console IR in Rust and emit the native entry point.
4. Add a Maven HelloWorld example, byte-for-byte differential coverage and negative coverage for unsupported calls. Re-run Calculator and document the runnable commands.

## Spring Boot acceptance gates

1. Expand core semantics using Java/Rust differential tests. Begin with static calls. Add multi-file symbols, control flow, conversions, references, constructors, fields, dispatch and exception handling as the pilot requires.
2. Resolve a pinned Maven dependency graph without invoking input-project plugins during analysis. Require stable diagnostics for unsupported dependency APIs.
3. Pin the pilot Spring Boot version and model its controller annotations, constructor injection, request binding, JSON and error behavior. Compare generated HTTP responses with the running Java service.
4. Add the customer-service persistence subset. Compare PostgreSQL state, rollback and error behavior between Java and Rust.
5. Package a JVM-free deployment with provenance, reproducible builds and an SBOM. Gate release on the pilot’s full exercised contract and rejection tests for unsupported features.

### Multi-file and dependency milestone status

- Completed batch binding for multi-file, acyclic static integer projects, with qualified method routes and Java/Rust differential coverage.
- Completed offline lookup and SHA-256 verification of explicitly listed Maven JAR coordinates for JDT binding.
- This stage left effective POM resolution, parent and BOM handling, and transitively resolved lockfiles to the effective Maven milestone below.

### Effective Maven classpath milestone

Resolve repository parents, imported BOMs, and transitives offline. Require the checked-in Spring Boot starter-web fixture to match Maven's ordered runtime artifact list and JAR hashes. Verify lock drift blocks builds and runtime-only JARs cannot satisfy Java imports. The next gate is Spring source ingestion and a binding-checked controller-to-HTTP slice.

### Spring HTTP acceptance gate

Use the locked Spring Boot starter-web graph to bind one explicit JSON GET route in Java and generate a JVM-free Axum server. Compare HTTP status, content type and bodies with Spring Boot for ordinary values, integer boundaries, invalid arguments and missing routes. Normalize only the error timestamp after checking its format. Verify source-derived output with a changed route and expression, and require source-located rejection of unsupported binding syntax.

### Constructor injection and JSON record milestone

Accept one controller, one stateless service bean, an optional service interface and one record with int components. Resolve the constructor dependency and invoked service method by JDT binding. Generate native construction and record JSON mapping. Preserve the single-route profile. Compare normal and overflow responses and the existing 400/404 contract against Spring Boot, mutate service logic and record fields to verify source-derived behavior, and require source-located errors for missing and ambiguous beans.

The constructor injection and JSON record milestone passed local acceptance. The service interface and concrete dependency forms both matched the Java reference. Follow-up work can expand the framework profile with request DTOs, validation and multiple routes before persistence.

### JSON requests and multiple-route milestone

Add POST JSON request-record binding alongside the existing GET route. Generate a native route table and binding-derived request component access. Compare both servers for valid and overflow inputs, missing/null fields, incorrect types, malformed JSON and unknown routes. Preserve constructor injection, record responses and prior profiles. Unsupported mapping or DTO constructs must block builds with source-located diagnostics.

The JSON requests and multiple-route milestone passed local acceptance. Both the two-route fixture and its three-route mutation matched Spring Boot. Validation annotations and broader DTO types remain follow-up milestones.

### Jakarta request validation milestone

Lock the Spring Boot 3.5.8 validation graph. Bind @Valid, @Min, @Max and @Positive through JDT and reject unsupported constraint attributes and annotations with source locations. Verify missing/null defaults, coercion order, inclusive bounds, positive values and route-specific validation against Spring Boot. Preserve previous profiles and document the input and error contract.

The Jakarta request validation milestone passed local acceptance. The native service matched Spring Boot for constraint boundaries, JSON conversion order, per-route activation and unsupported-constraint diagnostics. Broader DTO types and validation constraints remain follow-up work.

### String and nullable DTO milestone

Add String components in request/response records, direct component copies and String/null literals in response construction. Preserve default Jackson null serialization and validate strings with @NotBlank and @Size. Compare missing/null inputs, escapes, Unicode/emoji, whitespace and UTF-16 size bounds with Spring Boot. Keep the numeric service and previous profiles working, and reject unsupported String operations or constraint forms at source.

The String and nullable DTO milestone passed local acceptance. Typed request/response records, UTF-16 preservation, null inclusion, scalar coercion, NotBlank and Size matched the Java reference. String methods, concatenation and additional reference types remain later language/profile work.

### Milestone 14 remote baseline verification

Use the connected sahilsgovekar/j2r repository and its GitHub-hosted Ubuntu workflow to execute the complete existing baseline. Check actual job/step results and dependency-cache setup, fix observed platform failures, and publish the run URL and measured results in buildLog.md. Mark milestone 14 DONE only after the remote suites pass, then refresh the agent handoff and usage verification notes. Milestones 15 and 16 remain outside this resumed task.

Milestone 14 passed its remote acceptance gate on 2026-12-01. The full GitHub-hosted Ubuntu baseline succeeded, including cold Maven-cache setup and all 190 HTTP comparisons. The CI workflow now uses checkout/Java setup v5, explicitly installs the pinned Rust toolchain, and supports manual dispatch. See docs/ci/milestone-14.md and buildLog.md for the recorded run.
