# Architecture

The Java frontend scans a conventional Maven source root and uses Eclipse JDT to bind Java 21 source. Its strict semantic extractor emits a typed expression tree with source locations. Both toolchains generate bindings from one Protobuf schema. Rust validates the version, declarations and operand references before generating Rust with quote. Cargo builds a dependency-free native executable.

The prototype fits the Rust loader, validator and emitter in one crate. Validated expression trees lower directly to wrapping Rust operations. Separate serialized lowering stages and a managed-object runtime belong to later profiles. A native command-line dispatcher exposes method results for the differential harness. It is a prototype-specific interface.

## Console entry points

A class may use the Calculator profile or declare a console entry point. The console profile models a bound Java main method and an ordered list of print operations. JDT resolves the entry-point signature, the JDK System.out field and PrintStream.println overload before the frontend emits IR. The native emitter selects the output path by profile. Calculator retains its argument dispatcher.

```mermaid
flowchart TD
    A[Java 21 Maven source] --> B[Project scanner and JDT bindings]
    B --> C{Supported class shape}
    C -->|Instance int methods| D[Calculator expression IR]
    C -->|Static main| E[Console print IR]
    C -->|Unsupported source| X[Source-located diagnostic]
    D --> F[Versioned Protobuf]
    E --> F
    F --> G[Rust validation]
    G -->|Valid| H[Generate Rust and build with Cargo]
    G -->|Invalid| Y[IR diagnostic]
    H --> I[Native executable]
```

Console operations carry resolved string literal values and source locations. Rust writes values as data, so Rust format syntax inside a Java string remains literal. Console execution ignores command-line arguments because the supported body cannot read them. Differential tests compare stdout byte for byte under UTF-8 on Unix.

## Static method calls

The static integer profile records a resolved JDT declaration as its index in the IR method table. Requiring earlier declarations makes the supported call graph acyclic. Rust checks the target index and arity and emits calls to generated identifiers. Native command dispatch uses the method name and arity for the all-int signature set.

## Multi-file projects and Maven artifact identity

The project profile scans and sorts the production source files, resolves an explicitly locked Maven JAR classpath, and asks JDT for a single batch of bound compilation units. It indexes source declarations by JDT binding key. A deterministic topological order puts callees before callers and rejects cycles. IR records qualified method owners, resolved call indices and the coordinates and SHA-256 of each bound artifact. The backend validates the records and emits class-qualified CLI routes.

```mermaid
flowchart LR
    P[POM and SHA-256 lock] --> R[Resolve local Maven jars]
    S[Sorted source files] --> J[JDT batch bindings]
    R --> J
    J --> C[Source call graph]
    C --> T[Topological order]
    C --> E[Reject cycles and unsupported calls]
    T --> I[Protobuf IR with owners and artifact hashes]
    I --> N[Validated native Rust build]
```

## Effective Maven dependency resolution

The frontend embeds Maven Model Builder and Maven Resolver. The model builder assembles a single JAR project's effective POM using repository parents and imported BOMs. The resolver mediates the compile, provided and runtime graph using the trusted local repository. The frontend verifies the ordered scope, coordinate and JAR SHA-256 records against `j2r-maven.lock`. JDT receives the compile/provided subset. The semantic IR carries the full locked graph's artifact records for downstream analysis. Build plugins and repository downloads are outside this frontend path.

```mermaid
flowchart LR
    P[Root POM] --> M[Effective model]
    R[Local parent and BOM POMs] --> M
    M --> G[Maven Resolver transitive graph]
    G --> L[Verify scopes, order and JAR hashes]
    F[j2r-maven.lock] --> L
    L --> J[JDT compile classpath]
    L --> I[Artifact provenance in IR]
```

## Spring HTTP route lowering

The effective Maven path verifies the exact Spring Boot 3.5.8 starter-web graph. JDT resolves the boot call and annotation types in a two-class application. The frontend accepts one controller route with an explicit JSON media type and one primitive path variable. The IR contains the verified route, controller method and normal Java integer expression. The backend validates the shape and supplies the expression closure to a pinned Axum runtime.

```mermaid
flowchart LR
    A[Boot application and controller source] --> B[Locked Maven bindings]
    B --> C[Validate startup and route annotations]
    C --> D[Route and typed handler IR]
    D --> E[Generate Axum entry point and build offline]
    E --> F[Native server]
    A --> G[Spring Boot reference server]
    F --> H[HTTP differential tests]
    G --> H
```

## Constructor injection and record responses

The next HTTP profile resolves one constructor dependency from a controller to a stateless service bean. A service may implement one explicit interface so binding checks can detect missing and ambiguous candidates. The compiler verifies the constructor assignment, the service method binding and the canonical record constructor. An all-int record response preserves component names and declaration order in the IR. Rust generates service and controller structs, constructs them once, and serializes the handler's record values as a JSON object.

```mermaid
flowchart LR
    A[Controller constructor] --> B[Resolve exactly one Service candidate]
    B --> C[Verify field assignment and service call]
    D[Record components and canonical constructor] --> E[Response IR]
    C --> E
    E --> F[Generate service and controller wiring]
    F --> G[Axum JSON response]
    H[Java Spring Boot reference] --> I[HTTP comparison]
    G --> I
```

## Request records and route composition

The next profile adds a typed HTTP route table and an optional input record. Each route identifies its handler and input shape. JDT binds request-record accessors to their declared components, which lower to indexed integer input values. A native JSON decoder applies the pinned Jackson profile's integer conversions before invoking the generated controller. Existing path-variable and service-call expressions retain their meanings.

```mermaid
flowchart LR
    A[Controller GET and POST annotations] --> B[Typed route table]
    C[Request record components and accessors] --> D[Input binding IR]
    B --> E[Generate method-specific Axum routes]
    D --> E
    E --> F[Decode JSON and invoke injected service]
    F --> G[Serialize response record]
    H[Spring Boot reference] --> I[HTTP contract comparisons]
    G --> I
```

Request JSON is decoded sequentially into the component-indexed input vector. Missing primitive fields keep Java's zero default, and duplicate fields are checked in source order. Generated POST handlers only receive the completed vector after successful decoding. The runtime selects a router by HTTP method before path specificity, preserving an existing GET variable route when a POST literal route overlaps it.

## Jakarta request validation

The validation profile adds the pinned validation provider to the effective Maven graph. The frontend binds Jakarta annotations, stores typed int constraints with Java long bounds on request components, and marks each @Valid route. The native route decodes JSON first, applies active constraints, and invokes the generated handler only after validation succeeds.

```mermaid
flowchart LR
    A[Request record constraints] --> B[Typed validation IR]
    C[POST parameter with Valid] --> D[Route activation]
    B --> E[Generated validation predicate]
    D --> E
    F[HTTP JSON body] --> G[Jackson-compatible decoding]
    G --> E
    E -->|Valid| H[Controller and injected service]
    E -->|Invalid| I[Spring-compatible 400 JSON]
```

## Typed nullable String records

The DTO boundary will carry a component kind and typed String constraints. Generated handlers use nullable Java String values backed by UTF-16 code units and preserve those values through record construction. Request decoding precedes route-specific validation. Size checks count Java UTF-16 units and NotBlank follows the pinned validation provider. The JSON adapter maps nullable values using Jackson's default field inclusion behavior.

```mermaid
flowchart LR
    A[Bound Java record types] --> B[Typed component and constraint IR]
    C[JSON request] --> D[Typed decoding with nullable UTF-16 strings]
    B --> D
    D --> E[NotBlank and UTF-16 Size checks]
    E --> F[Generated controller and service]
    F --> G[Response fields including nulls]
    G --> H[Java/native HTTP comparison]
```
