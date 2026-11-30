# Compatibility profile calculator-v1

One dependency-free Java 21 Maven project with a minimal POM, one Java source file, one public ordinary class with an implicit constructor and public instance methods returning int. Each method takes zero or more int parameters and contains a single return expression using int parameter references, int literals, parentheses or binary addition and subtraction. Arithmetic wraps at 32 bits. Group chains with parentheses so JDT represents them as binary expressions. Expression nesting is limited to 32 levels. Method names must be unique within the class. The native adapter accepts the Java method name followed by decimal i32 arguments.

Analysis covers the entire production source root. Java syntax or binding errors emit J2R-E101, unsupported Java emits J2R-E201, and unsupported Maven layouts or configuration emit J2R-E301. Invalid IR emits J2R-E501. Builds fail on these diagnostics.

The scanner uses the checked-in POM and conventional production source root as input. Maven settings, test sources and Maven command-line overrides are outside the analysis contract.

The profile excludes explicit constructors, fields, calls, inheritance, other Java types and statements, dependencies, Spring, JDBC and PostgreSQL.

## Console profile console-v1

One public ordinary class with an implicit constructor and a single `public static void main(String[] args)`. The parameter name may vary. The body may be empty or contain an ordered sequence of `System.out.println("literal")` calls resolving to the JDK String overload. Java escapes and Unicode scalar values are supported. Output is UTF-8 with Unix line endings. Valid Java strings containing unpaired UTF-16 surrogates are rejected. The argument array cannot be read. Variables, concatenation, other overloads and calls, and mixing console entry points with Calculator methods are outside this profile. The same Maven restrictions and diagnostic codes apply.

## Static method profile static-int-v1

One public ordinary class with public static methods taking only int parameters and returning int from one return statement. In addition to Calculator expressions, it supports unqualified calls to preceding declarations in the same class, including nested calls. Overloads may differ by arity. JDT resolves each invocation and IR records the resolved target. The native adapter selects CLI methods by name and argument count. Forward calls, recursion, mixed instance and static members, and cross-class calls are outside the profile.

## Multi-file profile project-int-v1

Multiple production Java files can each declare one public ordinary class with public static methods of the same all-int signature set as static-int-v1. Source methods may use explicit type imports and call source methods with an unqualified name or type-qualified name. Forward calls and cross-class calls are supported in acyclic graphs. The CLI names methods as `package.Class.method` and selects the arity from the supplied arguments. A single source with declared locked dependencies also uses this profile.

A minimal POM may declare an ordered list of direct default-scope JAR dependencies using literal release coordinates. The project-root `j2r-dependencies.lock` must contain one `group:artifact:version sha256` line per declaration. J2R reads the artifacts from the local Maven repository, verifies their hashes and passes the JARs to JDT only for binding. Calls to their methods are rejected. Dependency inheritance, BOMs, exclusions, JAR manifest classpath entries, automatic transitive dependency discovery, Maven plugin execution and remote artifact fetching are outside this profile.

### Effective Maven classpath

A separate effective-model mode accepts repository parent POMs, imported BOMs, dependency management, exclusions and Maven's transitive mediation. The project must be a single Java 21 JAR module with conventional production sources. The repository must already contain the required POMs and JARs. The ordered `j2r-maven.lock` records effective compile, provided and runtime artifact scopes and hashes. Runtime-only artifacts are excluded from JDT's compile classpath. Maven settings, remote fetching, build plugins, alternative source layouts, classified artifacts, system scope, snapshots and multi-module reactors are outside this profile. Artifact POMs come from the trusted local cache. The lock pins the selected JAR graph and hashes.

The Spring Boot 3.5.8 classpath fixture binds a Spring Web type from a transitive JAR and translates an integer method. The Spring HTTP profile below adds a controller annotation and native server path.

## Spring HTTP profile spring-http-v1

The profile uses the pinned Spring Boot 3.5.8 starter-web dependency graph. It accepts two public classes in a named package with the standard `@SpringBootApplication` entry point and one `@RestController`. The controller declares a single `@GetMapping(value = "/segment/{name}", produces = "application/json")` with one explicitly named `@PathVariable("name") int`. Its body returns an integer literal, the bound parameter, or a parenthesized addition/subtraction expression. Java integer arithmetic wraps at 32 bits.

The HTTP contract covers GET requests for JSON on normal paths. The path variable accepts ASCII decimal and Spring's supported signed hexadecimal prefixes, with Java whitespace removal. The response is a JSON integer on success, a JSON 400 error for malformed or out-of-range values, and a JSON 404 error for unknown application routes. The error clock uses UTC with millisecond precision. General content negotiation, non-GET behavior, Unicode digits, servlet-specific path normalization, Boot infrastructure endpoints, configuration, dependency injection, DTOs and persistence are outside this profile.

## Constructor injection and record profile spring-di-record-v1

This profile uses the same pinned Spring Boot 3.5.8 graph and single JSON GET route as spring-http-v1. All source types share the application's named package. The controller declares one private final service field and one public single-argument constructor whose body assigns that argument to the field. A unique marker-annotated `@Service` class must satisfy that dependency. The service is stateless, has an implicit constructor, and declares one public `int` method with one plain `int` parameter and one return expression. A plain public service interface with one implicit-public method is optional. The service implementation may use `@Override`.

The controller returns a new public record with one or more plain `int` components. The record has its implicit canonical constructor and accessors. Constructor arguments may use the handler parameter, integer literals, addition, subtraction, parentheses, and calls to the injected service's resolved method. Calls can use `service.method(value)` or `this.service.method(value)`. Arithmetic keeps Java's wrapping int behavior. JSON property names come from the record component names and values follow constructor argument order. JSON object property order has no significance in the contract tests.

Missing beans produce J2R-E401 and ambiguous interface bindings produce J2R-E402 at the controller constructor. Extra source types, additional services, explicit service initialization, mutable service state, other constructors, record methods, nullable or reference components, Jackson annotations, scopes, qualifiers and bean factory methods are outside this profile.

## JSON request and route profile spring-json-routes-v1

The profile extends constructor injection with multiple handlers in one controller, one response record, and an optional distinct request record. Every record component is a plain int. The same stateless service, optional interface, package, constructor and pinned Spring Boot 3.5.8 graph restrictions apply.

GET mappings use the existing explicit JSON path-variable form. POST mappings use `@PostMapping(value = "/segment/action", consumes = "application/json", produces = "application/json")` and one required `@RequestBody RequestRecord request`. All POST handlers share that request record. All handlers construct the shared response record. Response expressions may read canonical request accessors, perform supported integer arithmetic and call the injected service. Duplicate method/path patterns produce J2R-E403 at the mapping annotation.

The supported body encoding is UTF-8 JSON with ASCII numeric strings. Missing and null int fields default to zero. Empty, blank and lowercase "null" strings also coerce to zero. Decimal numeric strings are parsed within int bounds, and finite JSON floats inside int bounds truncate toward zero. Unknown properties are ignored. Duplicate known properties are decoded in order and the last valid occurrence wins. An invalid earlier occurrence still fails. The decoder reads one JSON object, matching Jackson's default handling of trailing root tokens.

The HTTP contract compares status, application/json content type, and JSON values. Malformed bodies, invalid roots, booleans or structured values in int fields and out-of-range values produce 400. Unsupported request media types produce 415. Unmatched paths produce 404 and supported paths with an unsupported verb produce 405. Method-specific route selection preserves the GET path-variable route when a fixed POST path overlaps it. Other response headers, general content negotiation, other encodings, Unicode numeric-string coercion, record annotations, validation annotations and persistence are outside this profile.

## Jakarta request validation profile spring-validation-v1

The profile extends spring-json-routes-v1 with the checked-in Spring Boot 3.5.8 validation graph, including Jakarta Validation 3.0.2 and Hibernate Validator 8.0.3.Final. It supports @Valid on a required POST request-record parameter and @Min, @Max and @Positive on plain int request components. @Valid() is also accepted. Constraints apply in the default validation group. Min and Max accept one integral constant value, including named constants and constant expressions. Their signed Java long bounds remain exact when compared with the widened int field. Bounds are inclusive and Positive requires a value strictly greater than zero.

Validation runs after JSON defaults/coercion and before the controller/service. A missing or null primitive int becomes zero, which fails @Positive and satisfies @Min(0). Each route activates validation independently. The same annotated record can be used by an unvalidated POST handler. Supported constraints are retained even when every handler omits @Valid. GET path variables and response records receive no request-record validation.

The HTTP contract uses Boot's default application/json error body and status 400 for constraint failures. Timestamp normalization follows the earlier HTTP suites. The pinned default error response excludes individual violation messages and binding-error lists. Custom messages, explicit groups or payloads, constraint containers, custom or other constraints, validation on other types, group sequences, method validation, nested records and validation-related configuration are outside this profile. Unsupported constraint syntax produces source-located J2R-E404.

## String and nullable DTO profile spring-string-dto-v1

This profile extends the JSON record boundary with plain java.lang.String components alongside primitive int components. Every String component is nullable. Request String accessors, ordinary String literals and null literals can supply String response components. Integer service logic and expressions keep their earlier semantics. String methods, concatenation, text blocks, other nullable reference types and nested DTOs are outside this profile.

The native String representation preserves UTF-16 code units, including supplementary characters and unpaired surrogates. JSON escapes are decoded without losing those units and serialization escapes surrogate units. Null and missing String fields both produce null. Response String fields are included even when null, matching Jackson's default inclusion. Numeric and boolean JSON scalars coerce to String, preserving numeric token spelling. Object and array values in String fields produce 400. The earlier UTF-8 body and route contract applies.

With the pinned validation graph, @NotBlank and @Size apply to String request components when the POST handler has @Valid. Size counts UTF-16 units, uses inclusive min/max bounds and allows null. Default bounds are 0 and Integer.MAX_VALUE. Invalid negative or reversed bounds are rejected at build time. NotBlank rejects null and Strings containing only units up to U+0020, matching Hibernate Validator 8.0.3.Final's String.trim() implementation. Unicode spaces such as U+2003 and U+00A0 pass that pinned NotBlank check.

Only default constraint attributes and Size min/max are supported. Unsupported constraint/type combinations, attributes and String operations emit source-located diagnostics. JSON values and null inclusion are compared in tests, with object property order and equivalent JSON escape spellings treated as insignificant. Unvalidated String DTOs also work on the pinned web-only graph.
