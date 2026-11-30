# J2R: Java 21 to Rust Native Compiler

## Product Requirements, Technical Architecture, and Codex Implementation Plan

**Document version:** 1.0\
**Status:** Engineering baseline for MVP implementation\
**Project codename:** J2R\
**Primary goal:** Allow developers to continue developing an enterprise
application in Java 21 while producing and deploying a native Rust
executable.\
**Primary quality attribute:** Behavioral compatibility with the
original Java application.

------------------------------------------------------------------------

## 1. Instructions to the Codex Engineering Agent

You are implementing **J2R**, a Java 21 source-to-source
compiler/transpiler that converts a defined, explicitly supported subset
of Java enterprise applications into Rust source code and builds a
native executable.

### Non-negotiable engineering rules

1.  **Preserve behavior before optimizing.** Correct Java semantics are
    more important than idiomatic or minimal Rust output.
2.  **Never silently approximate unsupported behavior.** Emit a stable
    diagnostic and fail strict builds when a construct is unsupported or
    cannot be translated safely.
3.  **Do not claim full Java, JVM, Spring, or third-party library
    compatibility.** Compatibility is defined by a versioned support
    profile and tests.
4.  **No JVM in production.** The Java frontend may run on Java 21 at
    build time. The deployed application must be a native Rust
    executable and must not launch a JVM.
5.  **Keep the Java developer workflow.** Developers continue editing
    Java source and using their normal Java IDE/Maven workflow.
    Generated Rust is a build artifact and must not require manual
    edits.
6.  **Keep compiler stages separated.** Java frontend, versioned IR,
    Rust compiler, compatibility runtime, framework adapters, test
    harness, and packaging must be separate modules.
7.  **Make builds reproducible.** Pin toolchain and dependency versions;
    record checksums and build metadata.
8.  **Test against the original Java program.** Use differential tests
    that run equivalent test cases against Java and generated Rust.
9.  **Do not execute arbitrary project code during static analysis.**
    Treat Maven plugins, build scripts, dependencies, and source
    repositories as untrusted.
10. **Implement in vertical slices.** Each milestone must produce a
    working, testable end-to-end result before expanding language
    coverage.

### How to work in this repository

Before coding: - Inspect the repository and report its current state. -
Create or update `PLAN.md` with a task breakdown and acceptance
criteria. - Create `ARCHITECTURE.md`, `COMPATIBILITY.md`, and
`CONTRIBUTING.md` if absent. - Identify assumptions and unresolved
design decisions. Do not invent requirements silently. - Prefer small,
reviewable commits and tests.

For every feature: - Add unit tests. - Add integration tests where a
pipeline boundary is involved. - Add at least one negative test for
unsupported or invalid input. - Update the compatibility matrix and user
documentation. - Keep diagnostics stable and machine-readable.

Do not attempt to implement the entire Java language or Spring ecosystem
in one pass. The initial goal is the **Calculator vertical slice**
described below.

------------------------------------------------------------------------

## 2. Product Vision and User Workflow

### 2.1 Product vision

J2R is a compiler platform that takes an existing Java 21 application as
input, analyzes its source and dependencies, translates supported
behavior into Rust, and produces a native executable.

The developer workflow is:

1.  Developer edits Java source code.
2.  Developer runs the normal Java tests and build workflow.
3.  J2R analyzes the Java project and dependencies.
4.  J2R emits diagnostics and a versioned semantic Intermediate
    Representation (IR).
5.  The Rust compiler lowers the IR and generates Rust source.
6.  Cargo/rustc compile the generated project.
7.  Differential tests compare the generated application with the Java
    reference.
8.  The release pipeline packages the native executable and metadata.
9.  Production runs the Rust executable without a JVM.

### 2.2 Intended users

-   Java developers who continue to author application code in Java.
-   Platform engineers who own native deployment.
-   Compiler/runtime engineers who extend language and framework
    compatibility.
-   QA engineers who validate behavioral equivalence.

### 2.3 Initial application scope

The first enterprise target is **one Maven-based Java 21 application**,
initially a small customer-management REST service.

The MVP is not a general-purpose replacement for the JVM. It is a source
compiler for a constrained, documented application profile.

------------------------------------------------------------------------

## 3. Final Architecture Decisions

  -----------------------------------------------------------------------
  Area                                Decision
  ----------------------------------- -----------------------------------
  Source language                     Java 21

  Source project                      Maven-based Java application

  Initial deployment scope            One application

  Main compiler model                 Source-to-source translation

  Java frontend                       Java 21 process using Eclipse JDT

  Dependency resolution               Maven Resolver / Maven project
                                      model

  Frontend/backend boundary           Versioned Protocol Buffers files

  Compiler core                       Rust

  Intermediate representation         Three-stage IR: semantic Java IR,
                                      lowered J2R IR, Rust-oriented IR

  Object architecture                 Hybrid managed objects and native
                                      Rust representations

  Managed object references           Handle-based references with stable
                                      object identity

  Initial garbage collector           Non-moving tracing collector,
                                      introduced only after safe
                                      root/handle design

  Code generation                     Structured Rust token generation
                                      using `quote`/`proc-macro2`

  Native build                        Cargo and rustc

  Initial web framework target        A pinned Spring Boot 3.x profile,
                                      limited to an explicit
                                      annotation/API subset

  Initial HTTP target                 Axum

  JSON                                serde / serde_json, with explicit
                                      Java/Jackson compatibility mapping

  Database pilot                      PostgreSQL

  Initial database access             Explicitly supported
                                      JDBC/repository subset translated
                                      to Rust SQL access

  Compatibility priority              Highest

  Unsupported features                Stable diagnostics; fail in strict
                                      mode

  Production runtime                  Native Rust executable; no JVM
  -----------------------------------------------------------------------

### 3.1 Hybrid object architecture

Do not map every Java object directly to an ordinary Rust struct with
Rust ownership semantics. Java permits aliasing, object identity,
cycles, null references, virtual dispatch, and garbage-collected
lifetimes.

Use two representations:

**Native representation** - Java primitives where semantic mapping is
exact. - Selected immutable/value-like types where safe. - Generated
Rust data structures where the compiler can prove the representation
preserves behavior.

**Managed representation** - Objects requiring Java reference identity,
aliasing, cycles, dynamic dispatch, or managed lifetime. - References
represented by stable runtime handles. - Class metadata and field
layouts registered with the runtime. - Null represented explicitly. -
Managed objects are not exposed as arbitrary raw pointers.

The compiler must select a representation only when its analysis proves
it safe. When uncertain, use the managed representation.

### 3.2 Important semantic warning

The Java and Rust memory models differ. A custom Rust runtime must not
pretend that `Arc<Mutex<T>>` alone is equivalent to the JVM. It does not
provide Java garbage collection, class initialization, monitor behavior,
object identity, or all Java memory-model guarantees.

Implement only the required compatibility profile, with tests. Do not
claim full JVM equivalence.

------------------------------------------------------------------------

## 4. High-Level System Architecture

``` text
                    DEVELOPER WORKFLOW
                           |
                           v
              Java 21 Maven source project
       src/main/java, resources, pom.xml, tests
                           |
                           v
             A. JAVA FRONTEND (build-time)
        +--------------------------------------+
        | Project scanner                      |
        | Maven dependency resolver             |
        | Eclipse JDT parser                    |
        | Binding/symbol resolver               |
        | Annotation analyzer                   |
        | Semantic analyzer                     |
        | IR generator                          |
        | Diagnostics                           |
        +--------------------------------------+
                           |
                           v
              Versioned Protocol Buffers
        application.ir.pb / dependencies.pb /
             diagnostics.pb / source-index.pb
                           |
                           v
                B. RUST COMPILER CORE
        +--------------------------------------+
        | IR loader and validator               |
        | Type system and Java-to-Rust mapping  |
        | Class/object analysis                 |
        | Control-flow lowering                 |
        | Exception/resource lowering           |
        | Framework lowering                    |
        | Safe semantic optimizations           |
        | Rust source code generator            |
        +--------------------------------------+
                           |
                           v
                C. GENERATED RUST PROJECT
        +--------------------------------------+
        | Cargo.toml / Cargo.lock               |
        | Generated application modules         |
        | J2R runtime dependencies               |
        | Generated configuration               |
        +--------------------------------------+
                           |
                           v
                   Cargo / rustc
                           |
                           v
             Differential and integration tests
                           |
                           v
                 Native Rust executable
                           |
                           v
             Production deployment without JVM
```

### 4.1 Processes

Initially use two build-time processes:

-   `j2r-frontend`: Java 21 CLI/JAR. It parses Java and emits IR
    artifacts.
-   `j2r`: Rust CLI. It invokes the frontend, validates IR, generates
    Rust, builds and packages.

Use files as the initial process boundary. Do not introduce a network
service or gRPC in the MVP.

### 4.2 Build artifact layout

``` text
build/j2r/
  frontend/
    application.ir.pb
    dependencies.pb
    diagnostics.pb
    source-index.pb
    frontend-manifest.json
  compiler/
    lowered.ir.pb
    compiler-report.json
  generated-rust/
    Cargo.toml
    Cargo.lock
    src/
  release/
    <application-native-binary>
```

------------------------------------------------------------------------

## 5. Repository Structure

Create a monorepo with this initial structure:

``` text
j2r/
├── README.md
├── PLAN.md
├── ARCHITECTURE.md
├── COMPATIBILITY.md
├── CONTRIBUTING.md
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── .gitignore
├── .github/
│   └── workflows/
│       └── ci.yml
├── proto/
│   └── j2r_ir.proto
├── frontend/
│   └── j2r-frontend/
│       ├── pom.xml
│       └── src/
│           ├── main/java/
│           └── test/java/
├── crates/
│   ├── j2r-cli/
│   ├── j2r-ir/
│   ├── j2r-loader/
│   ├── j2r-validator/
│   ├── j2r-analysis/
│   ├── j2r-type-system/
│   ├── j2r-lowering/
│   ├── j2r-optimizer/
│   ├── j2r-codegen/
│   ├── j2r-runtime/
│   ├── j2r-frameworks/
│   ├── j2r-builder/
│   └── j2r-test-harness/
├── runtime/
│   ├── j2r-core/
│   ├── j2r-memory/
│   ├── j2r-strings/
│   ├── j2r-collections/
│   ├── j2r-exceptions/
│   └── j2r-concurrency/
├── examples/
│   ├── calculator/
│   └── customer-service/
├── fixtures/
│   ├── java-supported/
│   └── java-unsupported/
├── integration-tests/
└── docs/
```

Avoid creating empty crates that do not have a defined use. The
structure is the target organization; the first commit should contain
only the modules needed for the initial vertical slice.

------------------------------------------------------------------------

## 6. Java 21 Frontend Requirements

### 6.1 Technology

-   Java 21.
-   Maven for frontend build.
-   Eclipse JDT for Java parsing and binding resolution.
-   Maven Resolver or Maven project-model APIs for dependency graph
    resolution.
-   Protocol Buffers generated Java classes for IR serialization.
-   JUnit 5 for frontend tests.

Pin versions in the build. Do not use an unbounded "latest" dependency.

### 6.2 Frontend modules and responsibilities

  -----------------------------------------------------------------------
  Module                              Responsibility
  ----------------------------------- -----------------------------------
  `project-scanner`                   Discover Maven project, source
                                      roots, resources, tests and
                                      compiler settings

  `maven-resolver`                    Resolve dependency graph, scopes,
                                      versions and artifacts

  `source-indexer`                    Index source files and stable
                                      source locations

  `jdt-parser`                        Parse source using explicit Java 21
                                      compiler options

  `binding-resolver`                  Resolve types, methods, fields,
                                      overloads and symbols

  `annotation-analyzer`               Extract annotations and annotation
                                      arguments

  `semantic-analyzer`                 Validate supported language
                                      constructs and build semantic model

  `dependency-analyzer`               Classify dependency compatibility

  `ir-generator`                      Produce semantic IR

  `diagnostics`                       Stable machine-readable diagnostics

  `cli`                               Frontend command-line interface
  -----------------------------------------------------------------------

### 6.3 Frontend pipeline

1.  Read project root and `pom.xml`.
2.  Identify Java source/target/release level. Require Java 21 for the
    initial profile.
3.  Resolve dependencies without executing arbitrary Maven lifecycle
    plugins.
4.  Build a classpath and source path for JDT.
5.  Parse compilation units with Java 21 compiler options explicitly
    configured.
6.  Resolve bindings. Binding recovery should not be silently treated as
    successful semantic analysis.
7.  Extract declarations, expressions, control flow, annotations, source
    locations and dependencies.
8.  Validate whether every encountered construct is supported.
9.  Generate semantic IR and diagnostics.
10. Write artifacts atomically to the requested output directory.

Do not rely on `AST.getJLSLatest()` alone to guarantee Java 21 source
compliance. Set the compiler source/compliance/target options explicitly
and test with Java 21 syntax fixtures.

### 6.4 Frontend CLI

Required initial command:

``` bash
j2r-frontend analyze \
  --project ./path/to/java-project \
  --output ./build/j2r/frontend
```

Optional flags: - `--strict` - `--java-home` - `--offline` -
`--dependency-cache` - `--diagnostics-format text|json`

### 6.5 Java interfaces

Implement clean interfaces similar to:

``` java
public interface ProjectScanner {
    ProjectModel scan(Path projectRoot) throws ProjectException;
}

public interface DependencyResolver {
    ResolvedDependencyGraph resolve(ProjectModel project)
        throws DependencyException;
}

public interface JavaParser {
    ParsedProject parse(
        ProjectModel project,
        ResolvedDependencyGraph dependencies
    ) throws ParseException;
}

public interface SemanticAnalyzer {
    SemanticProject analyze(ParsedProject project)
        throws AnalysisException;
}

public interface IrGenerator {
    Application generate(SemanticProject project)
        throws IrGenerationException;
}

public interface IrWriter {
    void write(Application application, Path outputDirectory)
        throws IOException;
}
```

The exact model classes should be designed by the implementation agent,
but these responsibilities must remain separate and testable.

------------------------------------------------------------------------

## 7. Intermediate Representation Requirements

The IR is the stable contract between the Java frontend and Rust
compiler. It is a central project asset.

### 7.1 Three IR levels

  -----------------------------------------------------------------------
  Level                   Name                    Responsibility
  ----------------------- ----------------------- -----------------------
  IR-1                    Semantic Java IR        Preserve Java types,
                                                  declarations, source
                                                  semantics and control
                                                  flow

  IR-2                    Lowered J2R IR          Convert Java constructs
                                                  to explicit runtime
                                                  operations

  IR-3                    Rust-oriented IR        Represent Rust target
                                                  types, functions,
                                                  modules and
                                                  code-generation
                                                  decisions
  -----------------------------------------------------------------------

Example: `synchronized` is retained as a Java synchronized construct in
IR-1, lowered into explicit monitor enter/exit operations in IR-2, and
emitted as calls to the Rust runtime in IR-3.

### 7.2 IR principles

Every relevant node must preserve: - Fully qualified type information. -
Method and field signatures. - Source file, line and column. -
Nullability. - Visibility and modifiers. - Generic type parameters,
bounds and erasure information. - Inheritance and interface
relationships. - Virtual/static/special invocation kind. - Exception
declarations and handler regions. - Constructor and class initialization
semantics. - Object representation decision. - Dependency and annotation
references. - Stable node IDs for source mapping.

IR must contain: - Schema version. - Frontend version. - Source language
version. - Project identity. - Dependency manifest/checksums. - Feature
flags and compatibility profile. - Diagnostics.

### 7.3 Initial Protocol Buffers schema

Create `proto/j2r_ir.proto`. The following is a starting point, not the
final complete production schema. Extend it with typed operations and
validated control-flow structures; do not use arbitrary strings for
production opcodes.

``` protobuf
syntax = "proto3";

package j2r.ir.v1;

option java_package = "com.j2r.ir.v1";
option java_multiple_files = true;

message SourceLocation {
  string file_path = 1;
  uint32 line = 2;
  uint32 column = 3;
}

enum TypeKind {
  TYPE_UNSPECIFIED = 0;
  VOID = 1;
  BOOLEAN = 2;
  BYTE = 3;
  SHORT = 4;
  INT = 5;
  LONG = 6;
  FLOAT = 7;
  DOUBLE = 8;
  CHAR = 9;
  STRING = 10;
  CLASS = 11;
  INTERFACE = 12;
  ARRAY = 13;
  GENERIC = 14;
  ENUM = 15;
  NULL_TYPE = 16;
}

message TypeRef {
  string qualified_name = 1;
  TypeKind kind = 2;
  repeated TypeRef generic_arguments = 3;
  TypeRef element_type = 4;
  bool nullable = 5;
}

message Parameter {
  string name = 1;
  TypeRef type = 2;
  SourceLocation location = 3;
}

message Field {
  string name = 1;
  TypeRef type = 2;
  string visibility = 3;
  bool is_static = 4;
  bool is_final = 5;
  string initializer_id = 6;
}

message Method {
  string id = 1;
  string name = 2;
  repeated Parameter parameters = 3;
  TypeRef return_type = 4;
  repeated string modifiers = 5;
  repeated string thrown_types = 6;
  string body_id = 7;
  SourceLocation location = 8;
}

message ClassDecl {
  string qualified_name = 1;
  TypeRef parent_type = 2;
  repeated TypeRef interfaces = 3;
  repeated Field fields = 4;
  repeated Method methods = 5;
  repeated string annotations = 6;
  bool is_abstract = 7;
  bool is_final = 8;
  SourceLocation location = 9;
}

message Instruction {
  string id = 1;
  string operation = 2;
  repeated string input_ids = 3;
  TypeRef result_type = 4;
  string literal_value = 5;
  map<string, string> attributes = 6;
  SourceLocation location = 7;
}

message BasicBlock {
  string id = 1;
  repeated Instruction instructions = 2;
  repeated string successor_ids = 3;
}

message MethodBody {
  string method_id = 1;
  repeated BasicBlock blocks = 2;
  string entry_block_id = 3;
}

message Dependency {
  string group_id = 1;
  string artifact_id = 2;
  string version = 3;
  string scope = 4;
  string strategy = 5;
}

message Application {
  string application_id = 1;
  string application_name = 2;
  string java_version = 3;
  string ir_version = 4;
  repeated ClassDecl classes = 5;
  repeated MethodBody method_bodies = 6;
  repeated Dependency dependencies = 7;
  map<string, string> metadata = 8;
}

message Diagnostic {
  string code = 1;
  string severity = 2;
  string message = 3;
  SourceLocation location = 4;
  string suggested_action = 5;
}
```

### 7.4 Required production schema extensions

Before claiming production readiness, add: - Typed expression and
instruction enums. - Explicit operand references and SSA/value
definitions. - Basic-block terminators and validated control-flow
graph. - Constructors and static/class initialization. - Field access
and method invocation kinds. - Explicit null checks and casts. - Java
numeric conversions and overflow operations. - Exception handler
regions, `finally`, and try-with-resources cleanup. - Synchronized
regions and monitor operations. - Lambda capture and functional
interface metadata. - Generic bounds and erasure mapping. - Annotation
parameters. - Reflection metadata where supported. -
Resource/configuration references. - Class initialization ordering. -
Source mapping for generated Rust. - Dependency artifact checksums and
compatibility strategy.

Add schema compatibility tests and golden serialized IR fixtures. Do not
reuse field numbers after release.

------------------------------------------------------------------------

## 8. Rust Compiler Requirements

### 8.1 Rust workspace crates

  Crate                Responsibility
  -------------------- -----------------------------------------------------
  `j2r-cli`            CLI commands and orchestration
  `j2r-ir`             Protobuf decoding and IR types
  `j2r-loader`         Artifact loading
  `j2r-validator`      IR/type/control-flow validation
  `j2r-analysis`       Class hierarchy, call graph and dependency analysis
  `j2r-type-system`    Java-to-Rust type mapping
  `j2r-lowering`       Semantic lowering from IR-1 to IR-2
  `j2r-optimizer`      Only proven semantics-preserving optimizations
  `j2r-codegen`        Structured Rust source generation
  `j2r-runtime`        Runtime dependency facade
  `j2r-frameworks`     Spring and other framework adapters
  `j2r-builder`        Cargo invocation, diagnostics and packaging
  `j2r-test-harness`   Differential and integration test execution

### 8.2 Candidate Rust libraries

Pin compatible versions when creating the project.

  Purpose            Candidate
  ------------------ ---------------------------------
  CLI                `clap`
  Errors             `thiserror`, `anyhow`
  Protobuf           `prost`, `prost-build`
  Token generation   `quote`, `proc-macro2`
  File traversal     `walkdir`
  Hashing            `sha2`
  Async runtime      `tokio`
  HTTP server        `axum`
  JSON               `serde`, `serde_json`
  Logging            `tracing`, `tracing-subscriber`
  PostgreSQL         `sqlx`
  Testing            Rust built-in test framework

Use `quote`/`proc-macro2` for generated Rust syntax. Avoid building the
entire code generator from string concatenation. Run rustfmt and Cargo
checks on generated output.

### 8.3 Compiler pipeline

1.  Load and validate frontend artifacts.
2.  Verify schema and tool versions.
3.  Build class hierarchy and symbol tables.
4.  Resolve Java types and overloads.
5.  Select native or managed object representation.
6.  Lower Java expressions and statements into explicit operations.
7.  Lower exceptions, resource cleanup and control flow.
8.  Apply only safe, tested optimizations.
9.  Generate Rust modules and runtime calls.
10. Generate Cargo manifest and dependency lock information.
11. Run formatting and native compilation.
12. Produce source maps, compatibility report and build manifest.

### 8.4 Type mapping principles

Initial mapping candidates:

  -----------------------------------------------------------------------
  Java                                Rust target
  ----------------------------------- -----------------------------------
  `boolean`                           `bool`

  `byte`                              `i8`

  `short`                             `i16`

  `int`                               `i32`

  `long`                              `i64`

  `float`                             `f32`

  `double`                            `f64`

  `char`                              `u16` (Java UTF-16 code unit)

  `void`                              `()`

  nullable reference                  managed nullable handle / `Option`
                                      at appropriate boundary

  `String`                            Java-compatible string runtime type

  array                               runtime array representation where
                                      Java semantics require it
  -----------------------------------------------------------------------

Important: - Java integer arithmetic wraps; Rust debug arithmetic may
panic. Generate explicit wrapping operations where Java semantics
require them. - Java `char` is a UTF-16 code unit, not a Unicode scalar
value. - Java string indexing and length use UTF-16 semantics. A Rust
UTF-8 `String` alone is not equivalent. - Java floating-point behavior,
NaN and signed zero must be tested. - Java reference equality and
`.equals()` must remain distinct. - Java boxed primitives are nullable
references and must not be conflated with primitive values.

------------------------------------------------------------------------

## 9. Rust Compatibility Runtime

Create a Rust runtime as a separately testable library. The runtime
should expose only the Java semantics required by the declared
compatibility profile.

### 9.1 Runtime components

``` text
runtime/
├── j2r-core/
│   ├── value.rs
│   ├── object.rs
│   ├── class.rs
│   └── reference.rs
├── j2r-memory/
│   ├── heap.rs
│   ├── allocator.rs
│   ├── collector.rs
│   └── roots.rs
├── j2r-strings/
│   ├── java_string.rs
│   └── utf16.rs
├── j2r-collections/
│   ├── java_list.rs
│   ├── java_map.rs
│   └── java_set.rs
├── j2r-exceptions/
│   ├── throwable.rs
│   └── exception.rs
└── j2r-concurrency/
    ├── monitor.rs
    ├── thread.rs
    └── executor.rs
```

### 9.2 Object model

Use a stable handle model. Conceptual initial types:

``` rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ObjectId {
    pub index: u32,
    pub generation: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClassId(pub u32);

pub struct ObjectRef {
    id: ObjectId,
}

pub enum JavaValue {
    Boolean(bool),
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Char(u16),
    Reference(Option<ObjectId>),
}
```

This is a conceptual API, not a complete memory-safe heap
implementation. The agent must design safe access, borrow discipline,
root registration, stale-handle detection and collection interaction
before implementing the collector.

### 9.3 Garbage collection

Initial collector target: non-moving tracing collector, but implement it
only after a safe managed-reference and root model exists.

Required concepts: - Managed allocation registry. - Stable handles with
generation checks. - Explicit root registration. - Mark reachable
objects. - Sweep unreachable objects. - Safe points/collection
boundaries. - Runtime tests for aliases, cycles, stale handles and
roots.

Do not scan arbitrary Rust stack memory as if it were a JVM heap. Do not
store untracked raw pointers in generated code. Avoid claiming
production-safe GC until stress tests and memory-safety review pass.

### 9.4 Null behavior

Represent nullable Java references explicitly. Centralize null checks so
a Java null dereference becomes a Java-compatible
`NullPointerException`, not a Rust panic.

Conceptual API:

``` rust
pub type JavaResult<T> = Result<T, JavaException>;
```

### 9.5 Exceptions

The MVP may start with a structured exception enum for a small supported
set, but the design must allow throwable class identity, message, cause,
suppressed exceptions and stack trace metadata.

Required semantics over time: - `try/catch` - `finally` - checked and
unchecked exception types - exception propagation - suppressed
exceptions - try-with-resources close order - correct cleanup when an
exception occurs

Do not translate Java exceptions into panics.

### 9.6 Strings and collections

Implement Java string semantics with UTF-16-aware behavior. Do not
assume Rust `String` is equivalent.

Initial collections should have documented support for: -
`ArrayList`-like list operations. - `HashMap`-like map operations. -
`HashSet`-like set operations. - Java equality/hash-code contracts for
supported element types. - Null acceptance/rejection behavior matching
the selected Java collection.

Do not claim full JDK collection compatibility.

------------------------------------------------------------------------

## 10. Java 21 Language Compatibility Profile

Compatibility must be explicit and versioned. Initial support is
deliberately limited.

  ------------------------------------------------------------------------
  Feature                 Initial MVP status      Notes
  ----------------------- ----------------------- ------------------------
  Classes and methods     Required                Core

  Primitive types         Required                Preserve Java arithmetic

  Constructors            Required                Initialization order
                                                  matters

  Fields                  Required                Static/instance
                                                  semantics

  Basic object references Required                Managed handles where
                                                  needed

  Null references         Required                Java NPE behavior

  Records                 Later/limited           Value semantics need
                                                  explicit definition

  Enums                   Later/limited           Java enum identity and
                                                  methods

  Interfaces              Basic                   Dispatch and default
                                                  methods require tests

  Inheritance             Basic                   Virtual dispatch
                                                  required

  Method overloading      Required                Resolve at frontend;
                                                  mangle Rust symbols

  Generics                Restricted              Erasure/specialization
                                                  strategy documented

  Arrays                  Basic                   Bounds and null
                                                  semantics

  Exceptions              Basic                   Explicit
                                                  result/control-flow
                                                  lowering

  Lambdas                 Later/limited           Capture semantics

  Streams                 Later                   JDK behavior surface is
                                                  large

  Switch expressions      Later                   Lower to control flow

  Pattern matching        Later                   Java 21 semantics

  Reflection              Restricted              Static metadata only
                                                  where possible

  Dynamic class loading   Unsupported initially   Emit diagnostic

  JNI                     Unsupported initially   Emit diagnostic

  Virtual threads         Unsupported initially   Do not treat as ordinary
                                                  OS threads

  Preview features        Disabled by default     Reject unless
                                                  specifically implemented
  ------------------------------------------------------------------------

The frontend should parse enough syntax to produce useful diagnostics,
but it must not label a construct supported merely because JDT can parse
it.

------------------------------------------------------------------------

## 11. Enterprise Framework Compatibility: Spring Profile

The first framework target is a pinned Spring Boot 3.x version and a
small supported subset. Select and document the exact Spring Boot
version before implementing framework behavior.

### 11.1 Initial supported annotations

  Java annotation            Intended translation
  -------------------------- -----------------------------------
  `@SpringBootApplication`   Generated application entry point
  `@RestController`          Controller discovery
  `@RequestMapping`          Route prefix
  `@GetMapping`              Axum GET route
  `@PostMapping`             Axum POST route
  `@PutMapping`              Axum PUT route
  `@DeleteMapping`           Axum DELETE route
  `@PathVariable`            URL path extraction
  `@RequestParam`            Query extraction
  `@RequestBody`             JSON request binding
  `@Service`                 Service component discovery
  `@Repository`              Repository component discovery
  `@Configuration`           Configuration module discovery
  `@Value`                   Configuration binding

Constructor-based dependency injection is the initial supported DI
style.

### 11.2 Build-time dependency injection

Analyze the component graph at build time and generate explicit Rust
construction/wiring. Do not implement a general runtime Spring bean
container in the MVP.

Initial exclusions: - Field injection. - Circular dependencies. -
Dynamic bean registration. - Arbitrary bean factory methods. -
AOP/proxies. - Runtime component scanning. - Arbitrary Spring extension
points.

### 11.3 REST compatibility

Generate Axum routes and handlers, but preserve Spring-observable
behavior for the supported subset: - HTTP method and route matching. -
Path/query/body binding. - Required vs optional values. - Default
values. - JSON naming and null behavior. - Status codes. - Error
response mapping. - Content types. - Validation where explicitly
supported.

A route that merely compiles is not necessarily Spring-compatible. Add
HTTP contract tests against the Java reference.

### 11.4 Example Java input

``` java
@RestController
@RequestMapping("/customers")
public class CustomerController {
    private final CustomerService service;

    public CustomerController(CustomerService service) {
        this.service = service;
    }

    @GetMapping("/{id}")
    public Customer getCustomer(@PathVariable Long id) {
        return service.getCustomer(id);
    }
}
```

The generated Rust may use Axum, but it must preserve the supported
behavior, including nullable boxed `Long` semantics, route binding,
error handling and serialization.

------------------------------------------------------------------------

## 12. Dependency Compatibility Strategy

Do not attempt to translate arbitrary Java dependencies automatically.

Use a dependency compatibility registry with explicit strategies:

1.  **Reimplement:** Implement a compatible subset in Rust.
2.  **Replace:** Map a Java API/framework to a Rust equivalent through a
    compatibility adapter.
3.  **Compile source:** Only if the dependency source is available and
    within the supported Java subset.
4.  **External service/process:** Only when explicitly allowed by the
    deployment architecture; this does not satisfy a fully native
    single-process goal.
5.  **Unsupported:** Emit a blocking diagnostic in strict mode.

For every dependency, record: - Maven coordinates. - Exact version. -
Artifact checksum. - License metadata where available. - Compatibility
status. - Translation strategy. - API surface used by the application. -
Required runtime crate(s).

The compiler should analyze actual referenced API usage where possible,
not just dependency names.

------------------------------------------------------------------------

## 13. Diagnostics and Error Handling

Diagnostics are a product feature. Developers must not have to decipher
generated Rust compiler errors to learn that a Java construct is
unsupported.

Each diagnostic should include: - Stable code. - Severity. - Message. -
Source file/line/column. - Relevant symbol or construct. - Suggested
action. - Optional related locations.

Suggested code ranges:

  Range   Category
  ------- ----------------------------
  E1xx    Java parsing
  E2xx    Unsupported Java semantics
  E3xx    Dependency compatibility
  E4xx    Framework compatibility
  E5xx    IR validation
  E6xx    Rust code generation
  E7xx    Native compilation
  E8xx    Behavioral validation

Example:

``` text
J2R COMPILATION REPORT
Application: customer-service
Java Version: 21

SOURCE ANALYSIS
  Java files discovered: 42
  Classes analyzed: 38
  Methods analyzed: 126

ERROR
  J2R-E102: Dynamic class loading is unsupported.
  File: CustomerPlugin.java
  Line: 42
  Action: Replace dynamic loading with build-time registration.

BUILD STATUS: BLOCKED
```

Strict mode must fail when any unsupported construct is reachable or
relevant to the application build. The reachability policy must be
documented; do not silently ignore unreferenced source files without a
deliberate policy.

------------------------------------------------------------------------

## 14. CLI Requirements

The Rust CLI should eventually expose:

``` bash
# Analyze the Java project
j2r analyze ./customer-service

# Show compatibility report
j2r report ./customer-service

# Emit or inspect IR
j2r ir ./customer-service

# Translate Java project into generated Rust
j2r translate ./customer-service

# Run differential tests
j2r test ./customer-service

# Build native executable
j2r build ./customer-service

# Package deployment artifacts
j2r package ./customer-service
```

The first MVP may implement fewer commands, but the CLI structure should
support this workflow.

### 14.1 Project configuration

Support a `j2r.yaml` configuration file. Initial example:

``` yaml
project:
  name: customer-service
  source_language: java
  java_version: "21"
  build_system: maven

compiler:
  ir_version: "1.0"
  strict_mode: true
  fail_on_unsupported: true

runtime:
  object_model: hybrid
  garbage_collector: tracing
  exception_mode: java_compatible

frameworks:
  spring_boot:
    enabled: false
    profile: spring-web-mvp

dependencies:
  strategy: compatibility_registry

target:
  language: rust
  target: native
  os: linux
  architecture: x86_64

validation:
  differential_tests: true
  compare_http_responses: true
  compare_database_effects: true

output:
  directory: build/j2r
  generate_source: true
  generate_binary: true
```

Note: Framework support must remain disabled until its adapter is
actually implemented. Do not let configuration imply unsupported
capability.

------------------------------------------------------------------------

## 15. MVP Scope

### 15.1 MVP objective

The MVP must demonstrate the full path:

**Java source → Java frontend → semantic IR → Rust compiler → generated
Rust source → native executable → equivalent test result.**

The first MVP must not start with Spring. First prove the compiler
architecture with a small Java application.

### 15.2 MVP feature scope

Required: - Java 21 Maven project ingestion. - Java source parsing and
binding resolution. - Classes, fields, methods and constructors for a
small supported subset. - Primitive types. - Basic expressions and
return statements. - Method calls within the analyzed project. - Java
integer overflow behavior. - IR serialization and validation. - Rust
source generation. - Cargo project generation. - Native build. -
Diagnostics. - Java-vs-Rust differential test for supported behavior.

Deferred: - Full object runtime/GC. - Full exception semantics. - Full
collections. - Spring Boot. - PostgreSQL. - Reflection. - Virtual
threads. - Streams. - Arbitrary third-party dependencies.

Do not make the initial vertical slice dependent on an unfinished custom
garbage collector.

### 15.3 First vertical slice: Calculator

Java input:

``` java
package example;

public class Calculator {
    public int add(int a, int b) {
        return a + b;
    }

    public int subtract(int a, int b) {
        return a - b;
    }
}
```

Expected Rust output (illustrative):

``` rust
pub struct Calculator;

impl Calculator {
    pub fn add(&self, a: i32, b: i32) -> i32 {
        a.wrapping_add(b)
    }

    pub fn subtract(&self, a: i32, b: i32) -> i32 {
        a.wrapping_sub(b)
    }
}
```

Tests must include normal values and overflow boundaries, for example: -
`add(2, 3) == 5` - `subtract(9, 4) == 5` -
`add(i32::MAX, 1) == i32::MIN`

The test harness should execute the Java reference and generated Rust
implementation with the same inputs and compare results.

------------------------------------------------------------------------

## 16. Twelve-Week MVP Roadmap

The schedule is a planning estimate, not a guarantee. Re-estimate after
the repository and toolchain are established.

  -----------------------------------------------------------------------
  Week                    Work                    Deliverable / exit
                                                  criterion
  ----------------------- ----------------------- -----------------------
  1                       Monorepo, Cargo         Both frontend and
                          workspace, Java         compiler build
                          frontend skeleton, JDT, 
                          Protobuf, CI            

  2                       Maven scanner, source   Project analysis report
                          roots, classpath, Java  
                          parser, binding         
                          resolution              

  3                       Semantic model, IR      Valid IR from
                          generation,             Calculator
                          serialization,          
                          validation              

  4                       Rust type mapping,      Calculator compiles to
                          struct/method           native Rust
                          generation, Cargo       
                          output                  

  5                       Basic runtime facade,   Runtime API and tests
                          null/value model        for selected supported
                          design, source maps     constructs

  6                       Basic control flow,     Expanded Java semantic
                          method calls, overflow  regression suite
                          semantics, diagnostics  

  7                       Object model and        Object identity and
                          reference semantics     aliasing prototype
                          design/prototype        tests

  8                       Spring annotation       Framework analysis
                          discovery and           report; no unsupported
                          dependency graph        claims
                          analysis                

  9                       REST route generation   Simple endpoint passes
                          and JSON compatibility  HTTP contract tests
                          prototype               

  10                      Differential test       Automated Java/Rust
                          harness and database    comparison
                          comparison prototype    

  11                      CLI orchestration,      End-to-end build
                          reproducible builds,    pipeline
                          SBOM, packaging         

  12                      Hardening, test         MVP release candidate
                          coverage, docs, pilot   for declared profile
                          acceptance              
  -----------------------------------------------------------------------

Important: The schedule deliberately stages Spring and runtime work
after the Calculator vertical slice. If the team is small, reduce the
MVP scope rather than sacrificing semantic correctness.

------------------------------------------------------------------------

## 17. Differential Testing Strategy

Compatibility is the primary quality attribute. Differential testing is
mandatory.

### 17.1 Test topology

``` text
                 Shared test scenarios
                         |
              +----------+----------+
              |                     |
              v                     v
       Java reference         Generated Rust
       application            executable
              |                     |
              v                     v
        Java outputs          Rust outputs
              |                     |
              +----------+----------+
                         |
                         v
                Equivalence evaluator
                         |
              PASS / FAIL / DIFF REPORT
```

### 17.2 Compare

For each supported scenario, compare: - Return values. - HTTP status. -
Response headers where part of the contract. - JSON body and field/null
behavior. - Exception type and externally observable error mapping. -
Database state and transaction effects. - Side effects and ordering
where relevant. - Numeric edge cases. - String behavior.

Use deterministic fixtures and isolated databases. Normalize only fields
that are explicitly nondeterministic, such as generated timestamps, and
document each normalization.

### 17.3 Required semantic edge cases

Build permanent regression tests for: - Java integer overflow. -
Primitive widening/narrowing. - Null dereference. - Object identity vs
equality. - Aliasing and cycles. - UTF-16 string length/indexing. -
Floating-point NaN, infinities and signed zero. - Evaluation order. -
Constructor and class initialization order. - Virtual method dispatch. -
Exception propagation and cleanup. - Collection null and equality
behavior. - Synchronization, when supported.

### 17.4 Initial acceptance criteria

These are targets to verify, not pre-existing achievements:

  -----------------------------------------------------------------------
  Metric                              MVP gate
  ----------------------------------- -----------------------------------
  Java parsing                        All pilot source files parse and
                                      bindings resolve

  Supported operations                Every encountered operation is
                                      implemented or compilation is
                                      blocked

  Unsupported constructs              Explicit diagnostics; no silent
                                      fallback

  Generated Rust                      Compiles for accepted pilot inputs

  Differential tests                  All required scenarios pass

  Manual generated-code edits         Zero

  Production JVM dependency           None

  Reproducibility                     Pinned inputs/toolchains yield
                                      equivalent build outputs
  -----------------------------------------------------------------------

Do not use "percentage of lines translated" as the primary compatibility
metric. Measure the percentage of actual application behavior and API
surface covered by tests.

------------------------------------------------------------------------

## 18. Security, Supply Chain, and Build Isolation

The compiler processes untrusted source code and dependencies.

Required safeguards: - Resolve dependencies only from configured
repositories. - Pin dependency versions and record checksums. - Do not
execute Maven plugins during static analysis. - If build plugin
execution is required, isolate it. - Restrict network access during
native compilation where possible. - Use temporary build directories and
clean them safely. - Apply CPU, memory and time limits. - Do not execute
generated binaries during ordinary compilation. - Generate an SBOM. -
Record compiler/frontend/runtime versions and dependency provenance. -
Avoid embedding secrets in generated artifacts or build logs. - Treat
generated code as untrusted until validated and compiled.

### 18.1 Native deployment

Example package:

``` text
customer-service-release/
├── bin/
│   └── customer-service
├── config/
│   └── application.yml
├── metadata/
│   ├── build-info.json
│   ├── compatibility-report.json
│   └── sbom.json
└── deployment/
    └── Dockerfile
```

The production executable must not require a Java installation. It may
still require OS libraries, certificates, configuration files or other
explicitly documented deployment resources. "Native" does not
automatically mean fully statically linked.

------------------------------------------------------------------------

## 19. Risks and Mitigations

  --------------------------------------------------------------------------
  Risk                    Severity                Mitigation
  ----------------------- ----------------------- --------------------------
  Incorrect Java object   Critical                Managed handles, identity
  semantics                                       tests, conservative
                                                  representation

  Incorrect memory/GC     Critical                Safe roots/handles, staged
  behavior                                        collector, stress testing
                                                  and review

  Third-party Java API    Critical                Compatibility registry and
  incompatibility                                 explicit diagnostics

  Spring framework        High                    Pinned profile, build-time
  complexity                                      analysis, limited adapters

  Java/JDK behavioral     High                    Semantic test suite and
  differences                                     explicit supported JDK
                                                  APIs

  Generated Rust compile  Medium                  IR validation, structured
  errors                                          codegen, compile fixtures

  Nondeterministic builds High                    Pin
                                                  toolchains/dependencies,
                                                  checksums, lockfiles

  Unsafe build execution  Critical                Isolated build sandbox and
                                                  no arbitrary plugin
                                                  execution

  Scope expansion         High                    Versioned compatibility
                                                  profile and milestone
                                                  gates
  --------------------------------------------------------------------------

------------------------------------------------------------------------

## 20. Definition of Done

A feature is complete only when all relevant conditions are met:

1.  Its supported behavior is documented in `COMPATIBILITY.md`.
2.  The frontend recognizes and semantically resolves it.
3.  The IR represents it without losing required semantics.
4.  The Rust lowering is explicit and validated.
5.  Generated Rust compiles.
6.  Runtime support exists where required.
7.  Positive unit and integration tests pass.
8.  Negative/unsupported tests produce stable diagnostics.
9.  Differential tests pass against Java for the supported behavior.
10. Source locations map to useful compiler diagnostics.
11. Documentation and examples are updated.
12. No unsupported behavior is silently accepted.

------------------------------------------------------------------------

## 21. Codex Implementation Milestones and Tasks

### Milestone 0 --- Repository bootstrap

Tasks: - Inspect repository. - Create Rust workspace and toolchain
pin. - Create Java 21 Maven frontend. - Add JDT and Protobuf
generation. - Add CI for Rust and Java. - Add a sample Java Calculator
project. - Add architecture and compatibility documents.

Exit criteria: - `cargo test --workspace` succeeds. - Frontend Maven
tests succeed. - CI runs both toolchains.

### Milestone 1 --- Java frontend and IR

Tasks: - Maven project scanner. - Classpath/dependency resolution. -
Java 21 parsing and bindings. - Extract supported class/method/field
constructs. - Generate semantic IR. - Serialize and deserialize IR. -
Validate schema version and diagnostics.

Exit criteria: - Calculator fixture produces stable IR. - Golden IR
tests pass. - Unsupported syntax is diagnosed.

### Milestone 2 --- Rust codegen vertical slice

Tasks: - Rust CLI loads IR. - IR validator checks references and
types. - Type mapper supports `void`, `boolean`, `byte`, `short`, `int`,
`long`, `float`, `double`, and `char` for the declared subset. -
Generate structs and methods. - Generate Cargo project. - Run rustfmt
and Cargo build.

Exit criteria: - Calculator Java project generates a native Rust
executable. - Java and Rust outputs match for normal and overflow test
inputs.

### Milestone 3 --- Core semantic expansion

Tasks: - Expressions and control flow. - Local variables and
assignments. - Method calls and overload resolution. - Constructors and
field initialization. - Basic arrays. - Null semantics. - Basic
exception lowering. - Class/interface analysis.

Exit criteria: - Expanded fixture suite passes differential tests. -
Unsupported constructs fail predictably.

### Milestone 4 --- Hybrid runtime prototype

Tasks: - Class metadata. - Stable object handles. - Null references. -
Field layouts. - Method dispatch. - Object identity and aliasing. - Root
registration design. - GC prototype only after safe handle/root model.

Exit criteria: - Object identity, aliasing, cycles and stale handles
have tests. - No untracked raw pointer assumptions in generated code.

### Milestone 5 --- Enterprise framework adapter

Tasks: - Pin exact Spring Boot version. - Analyze supported
annotations. - Build constructor-injection graph. - Generate Axum
routes. - Generate request/response binding. - Map errors and status
codes. - Add JSON compatibility tests.

Exit criteria: - A deliberately small Spring REST sample matches the
Java reference contract.

### Milestone 6 --- Database and packaging

Tasks: - Define supported repository/JDBC subset. - Generate PostgreSQL
access. - Compare transaction and persistence behavior. - Add
reproducible build manifest. - Add SBOM and artifact checksums. -
Package native executable.

Exit criteria: - Pilot application deploys and runs without JVM. -
Required differential tests pass.

------------------------------------------------------------------------

## 22. Initial Codex Execution Prompt

Use the following as the first task prompt when opening this
specification in Codex:

> Read this entire `J2R_SPEC.md` before making changes.
>
> You are implementing the J2R Java 21 to Rust native compiler. Follow
> the non-negotiable engineering rules, architecture decisions, IR
> boundaries, compatibility requirements, and milestone plan in the
> document.
>
> **Do not attempt to implement all milestones at once.**
>
> First inspect the existing repository. Report: 1. Current files and
> project state. 2. Available Java, Maven, Rust and Cargo toolchains. 3.
> Any conflicts between the existing repository and this specification.
> 4. The exact files you plan to create or modify.
>
> Then implement **Milestone 0 only**, followed by the smallest possible
> portion of Milestone 1 needed to demonstrate Java Calculator source
> parsing and semantic IR serialization.
>
> Required first vertical slice: - Input: the Java Calculator fixture in
> this specification. - Frontend: parse using Java 21 settings and
> resolve bindings. - Output: versioned `application.ir.pb` with source
> locations. - Rust side: load and validate the IR. - Tests: frontend
> unit tests, IR serialization round-trip tests, and an
> unsupported-input diagnostic test.
>
> Do not generate fake IR, hardcode the Calculator output, or claim a
> feature works without executing tests. The output must be derived from
> parsed Java source.
>
> Keep Java frontend and Rust compiler separate. Use the Protocol
> Buffers schema as their contract. Pin dependencies. Add CI. Document
> commands to reproduce the build.
>
> Before finishing, run all relevant tests and report exact commands,
> results, unimplemented items, and known limitations. If a required
> toolchain is unavailable, state that clearly instead of fabricating a
> successful result.
>
> After this slice works, stop and propose the next milestone with
> acceptance criteria. Do not expand into Spring, PostgreSQL, custom GC,
> or arbitrary Java library support yet.

------------------------------------------------------------------------

## 23. Final Product Principle

J2R is not a text replacement tool. It is a compiler and compatibility
platform.

The essential product contract is:

**Developers author and maintain Java. J2R analyzes and translates
supported Java behavior. Rust is generated and compiled. Production
deploys and runs the native Rust executable without a JVM.**

The project's success must be measured by behavioral compatibility of
real applications, not by how much source code can be mechanically
rewritten.
