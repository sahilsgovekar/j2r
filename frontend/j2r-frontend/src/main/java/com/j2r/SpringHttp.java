package com.j2r;

import com.j2r.ir.v1.Application;
import com.j2r.ir.v1.HttpEndpoint;
import com.j2r.ir.v1.HttpRoute;
import com.j2r.ir.v1.Method;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.regex.Pattern;
import org.eclipse.jdt.core.dom.*;

final class SpringHttp {
    static final String BOOT = "org.springframework.boot.autoconfigure.SpringBootApplication";
    static final String CONTROLLER = "org.springframework.web.bind.annotation.RestController";
    private static final String BOOT_RUNNER = "org.springframework.boot.SpringApplication";
    static final String POST = "org.springframework.web.bind.annotation.PostMapping";
    private static final String REQUEST_BODY = "org.springframework.web.bind.annotation.RequestBody";
    private static final String GET = "org.springframework.web.bind.annotation.GetMapping";
    private static final String PATH_VARIABLE = "org.springframework.web.bind.annotation.PathVariable";
    private static final Pattern ROUTE = Pattern.compile("/[A-Za-z0-9_-]+/\\{([A-Za-z_][A-Za-z0-9_]*)\\}");

    static boolean hasMarker(List<?> modifiers, String name) {
        return modifiers.stream().anyMatch(node -> node instanceof MarkerAnnotation annotation
            && Analyzer.namedType(annotation.resolveTypeBinding(), name));
    }

    static Application extract(Project project, List<Analyzer> sources) throws IOException {
        var boot = sources.stream().filter(Analyzer::hasSpringBootMarker).toList();
        if (boot.size() != 1) {
            throw Project.invalid("expected exactly one Spring Boot application", "src/main/java");
        }
        var appAnalyzer = boot.getFirst();
        var app = appAnalyzer.checkedClass(BOOT);
        var appPackage = app.resolveBinding().getPackage();
        for (var analyzer : sources) {
            var declaration = analyzer.checkedDeclaration();
            if (appPackage.isUnnamed()
                    || !appPackage.getName().equals(declaration.resolveBinding().getPackage().getName())) {
                throw analyzer.unsupported(declaration, "types must be in the application package");
            }
        }
        try (var stream = SpringHttp.class.getResourceAsStream("/spring-http-profile/j2r-maven.lock")) {
            if (stream == null) throw new IOException("missing Spring HTTP profile classpath");
            var expected = new String(stream.readAllBytes(), StandardCharsets.UTF_8).lines().toList();
            if (!expected.equals(EffectiveMaven.entries(project.artifacts()))) {
                throw Project.invalid("spring-http-v1 requires the pinned Spring Boot 3.5.8 web graph",
                    EffectiveMaven.LOCK);
            }
        }
        checkBoot(appAnalyzer, app);
        if (sources.size() != 2) {
            return SpringDi.extract(project, sources, appAnalyzer, app);
        }
        var controllerAnalyzer = sources.stream().filter(source -> source != appAnalyzer).findFirst().orElseThrow();
        var controller = controllerAnalyzer.checkedClass(CONTROLLER);
        return endpoint(project, appAnalyzer.application(app), controllerAnalyzer, controller);
    }

    private static MethodDeclaration singleMethod(Analyzer analyzer, TypeDeclaration type, String role) {
        if (type.bodyDeclarations().size() != 1
                || !(type.bodyDeclarations().getFirst() instanceof MethodDeclaration method)) {
            throw analyzer.unsupported(type, "expected only the " + role + " method");
        }
        return method;
    }

    private static void checkBoot(Analyzer analyzer, TypeDeclaration app) {
        var main = singleMethod(analyzer, app, "Spring main");
        var parameter = analyzer.checkedMain(main).resolveBinding();
        if (!main.getName().getIdentifier().equals("main") || parameter == null
                || main.getBody().statements().size() != 1
                || !(main.getBody().statements().getFirst() instanceof ExpressionStatement statement)
                || !(statement.getExpression() instanceof MethodInvocation call)
                || !call.getName().getIdentifier().equals("run")
                || !call.typeArguments().isEmpty()
                || !(call.getExpression() instanceof Name owner)
                || !(owner.resolveBinding() instanceof ITypeBinding receiver)
                || !Analyzer.namedType(receiver, BOOT_RUNNER)
                || call.arguments().size() != 2
                || !(call.arguments().getFirst() instanceof TypeLiteral literal)
                || !app.resolveBinding().isEqualTo(literal.getType().resolveBinding())
                || !(call.arguments().get(1) instanceof SimpleName args)
                || !parameter.isEqualTo(args.resolveBinding())) {
            throw analyzer.unsupported(main, "expected SpringApplication.run(Application.class, args)");
        }
        var target = call.resolveMethodBinding();
        if (target == null || target.isRecovered() || !Modifier.isStatic(target.getModifiers())
                || !Analyzer.namedType(target.getDeclaringClass(), BOOT_RUNNER)
                || target.getParameterTypes().length != 2
                || !Analyzer.namedType(target.getParameterTypes()[0].getErasure(), "java.lang.Class")
                || !Analyzer.namedType(target.getParameterTypes()[1], "java.lang.String[]")) {
            throw analyzer.unsupported(call, "expected the bound SpringApplication.run(Class, String[]) overload");
        }
    }

    record Handler(MethodDeclaration method, IVariableBinding parameter,
            ReturnStatement result, NormalAnnotation mapping, String route, HttpRoute.Verb verb) {}

    private static ReturnStatement checkedHandler(Analyzer analyzer, MethodDeclaration handler, boolean intReturn) {
        if (handler.isConstructor() || handler.modifiers().size() != 2
                || handler.getModifiers() != Modifier.PUBLIC
                || !handler.typeParameters().isEmpty() || !handler.thrownExceptionTypes().isEmpty()
                || handler.getReceiverType() != null || !handler.extraDimensions().isEmpty()
                || intReturn && !Analyzer.plainInt(handler.getReturnType2()) || handler.parameters().size() != 1
                || handler.getBody() == null || handler.getBody().statements().size() != 1
                || !(handler.getBody().statements().getFirst() instanceof ReturnStatement result)
                || result.getExpression() == null) {
            throw analyzer.unsupported(handler, "expected a public GET handler returning one expression");
        }
        return result;
    }

    static Handler handler(Analyzer analyzer, MethodDeclaration handler, boolean intReturn) {
        var result = checkedHandler(analyzer, handler, intReturn);
        var mapping = handler.modifiers().stream()
            .filter(node -> node instanceof NormalAnnotation annotation
                && Analyzer.namedType(annotation.resolveTypeBinding(), GET)).findFirst();
        if (mapping.isEmpty()) {
            throw analyzer.unsupported(handler, "expected @GetMapping(value = path, produces = \"application/json\")");
        }
        var annotation = (NormalAnnotation) mapping.get();
        String route = stringMember(annotation, "value");
        var pattern = ROUTE.matcher(route);
        if (annotation.values().size() != 2 || !pattern.matches()
                || !"application/json".equals(stringMember(annotation, "produces"))) {
            throw analyzer.unsupported(annotation, "expected one fixed path segment, one path variable, and JSON output");
        }
        var parameter = (SingleVariableDeclaration) handler.parameters().getFirst();
        var variable = parameter.resolveBinding();
        if (!Analyzer.plainInt(parameter.getType()) || variable == null || variable.isRecovered()
                || parameter.isVarargs() || !parameter.extraDimensions().isEmpty()
                || parameter.modifiers().size() != 1
                || !(parameter.modifiers().getFirst() instanceof SingleMemberAnnotation pathVariable)
                || !Analyzer.namedType(pathVariable.resolveTypeBinding(), PATH_VARIABLE)
                || !(pathVariable.getValue() instanceof StringLiteral literal)
                || !pattern.group(1).equals(literal.getLiteralValue())) {
            throw analyzer.unsupported(parameter, "expected int @PathVariable matching the route placeholder");
        }

        return new Handler(handler, variable, result, annotation, route, HttpRoute.Verb.GET);
    }

    static boolean isPost(MethodDeclaration method) {
        return method.modifiers().stream().anyMatch(node -> node instanceof NormalAnnotation annotation
            && Analyzer.namedType(annotation.resolveTypeBinding(), POST));
    }

    static Handler postHandler(Analyzer analyzer, MethodDeclaration method) {
        var result = checkedHandler(analyzer, method, false);
        var mapping = method.modifiers().stream().filter(node -> node instanceof NormalAnnotation annotation
            && Analyzer.namedType(annotation.resolveTypeBinding(), POST)).findFirst();
        if (mapping.isEmpty()) throw analyzer.unsupported(method, "expected an explicit JSON @PostMapping");
        var annotation = (NormalAnnotation) mapping.get();
        String route = stringMember(annotation, "value");
        if (annotation.values().size() != 3 || !route.matches("/[A-Za-z0-9_-]+/[A-Za-z0-9_-]+")
                || !"application/json".equals(stringMember(annotation, "consumes"))
                || !"application/json".equals(stringMember(annotation, "produces"))) {
            throw analyzer.unsupported(annotation, "expected a fixed two-segment POST route consuming and producing JSON");
        }
        var parameter = (SingleVariableDeclaration) method.parameters().getFirst();
        var variable = parameter.resolveBinding();
        if (variable == null || variable.isRecovered() || !variable.getType().isRecord()
                || parameter.isVarargs() || !parameter.extraDimensions().isEmpty()
                || !(parameter.getType() instanceof SimpleType type) || !type.annotations().isEmpty()
                || parameter.modifiers().size() != 1
                || !hasMarker(parameter.modifiers(), REQUEST_BODY)) {
            throw analyzer.unsupported(parameter, "expected a plain record parameter with @RequestBody");
        }
        return new Handler(method, variable, result, annotation, route, HttpRoute.Verb.POST);
    }

    private static Application endpoint(Project project, Application.Builder app, Analyzer analyzer,
            TypeDeclaration controller) {
        var route = handler(analyzer, singleMethod(analyzer, controller, "GET route"), true);
        var handler = route.method();
        return Analyzer.addArtifacts(app, project).setProfile("spring-http-v1")
            .setHttpEndpoint(HttpEndpoint.newBuilder().setRoute(route.route()).setLocation(analyzer.at(route.mapping())))
            .addMethods(Method.newBuilder().setName(handler.getName().getIdentifier())
                .setDeclaringClass(controller.resolveBinding().getQualifiedName())
                .addIntParameters(route.parameter().getName()).setLocation(analyzer.at(handler))
                .setIntResult(analyzer.endpointExpression(route.result().getExpression(), route.parameter())))
            .build();
    }

    private static String stringMember(NormalAnnotation annotation, String name) {
        for (Object node : annotation.values()) {
            var pair = (MemberValuePair) node;
            if (pair.getName().getIdentifier().equals(name) && pair.getValue() instanceof StringLiteral literal) {
                return literal.getLiteralValue();
            }
        }
        return "";
    }
}
