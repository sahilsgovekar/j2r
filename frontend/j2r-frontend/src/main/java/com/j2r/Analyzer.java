package com.j2r;

import com.j2r.ir.v1.*;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.HashMap;
import java.util.Map;
import java.util.List;
import org.eclipse.jdt.core.JavaCore;
import org.eclipse.jdt.core.dom.*;

final class Analyzer {
    private final CompilationUnit unit;
    private final String path;
    private final boolean projectCalls;

    private Analyzer(CompilationUnit unit, String path, boolean projectCalls) {
        this.unit = unit;
        this.path = path;
        this.projectCalls = projectCalls;
    }

    static Application analyze(Project project) throws IOException {
        var options = JavaCore.getOptions();
        JavaCore.setComplianceOptions(JavaCore.VERSION_21, options);
        options.put(JavaCore.COMPILER_PB_ENABLE_PREVIEW_FEATURES, JavaCore.DISABLED);
        var parser = ASTParser.newParser(AST.JLS21);
        parser.setCompilerOptions(options);
        parser.setKind(ASTParser.K_COMPILATION_UNIT);
        parser.setEnvironment(project.artifacts().stream().filter(LockedArtifact::onCompileClasspath)
                .map(artifact -> artifact.jar().toString())
                .toArray(String[]::new), new String[]{project.sourceRoot().toString()},
            new String[]{StandardCharsets.UTF_8.name()}, true);
        parser.setResolveBindings(true);
        parser.setBindingsRecovery(false);
        parser.setStatementsRecovery(false);
        if (project.sources().size() > 1 || !project.artifacts().isEmpty()) {
            String[] paths = project.sources().stream().map(Path::toString).toArray(String[]::new);
            String[] encodings = new String[paths.length];
            Arrays.fill(encodings, StandardCharsets.UTF_8.name());
            var units = new HashMap<Path, CompilationUnit>();
            parser.createASTs(paths, encodings, new String[0], new FileASTRequestor() {
                @Override
                public void acceptAST(String sourceFilePath, CompilationUnit ast) {
                    units.put(Path.of(sourceFilePath), ast);
                }
            }, null);
            var analyzers = new ArrayList<Analyzer>();
            for (Path source : project.sources()) {
                var ast = units.get(source);
                if (ast == null) throw new IOException("JDT did not return an AST for " + source);
                analyzers.add(checked(project, source, ast, true));
            }
            if (analyzers.stream().anyMatch(Analyzer::hasSpringMarker)) {
                return SpringHttp.extract(project, analyzers);
            }
            return extractProject(project, analyzers);
        }
        parser.setSource(Files.readString(project.source()).toCharArray());
        parser.setUnitName(project.sourceRoot().relativize(project.source()).toString());
        return checked(project, project.source(), (CompilationUnit) parser.createAST(null), false).extract();
    }

    private static Analyzer checked(Project project, Path source, CompilationUnit unit, boolean projectCalls) {
        String path = project.root().relativize(source).toString();
        for (var problem : unit.getProblems()) {
            if (problem.isError()) {
                throw new Rejected("J2R-E101", path, Math.max(1, problem.getSourceLineNumber()),
                    Math.max(1, unit.getColumnNumber(problem.getSourceStart()) + 1), problem.getMessage());
            }
        }
        return new Analyzer(unit, path, projectCalls);
    }

    boolean hasSpringBootMarker() {
        return hasClassMarker(SpringHttp.BOOT);
    }

    private boolean hasSpringMarker() {
        return hasSpringBootMarker() || hasClassMarker(SpringHttp.CONTROLLER);
    }

    private boolean hasClassMarker(String name) {
        for (Object node : unit.types()) {
            if (node instanceof TypeDeclaration type && SpringHttp.hasMarker(type.modifiers(), name)) return true;
        }
        return false;
    }

    private TypeDeclaration checkedClass() {
        return checkedClass(null);
    }

    AbstractTypeDeclaration checkedDeclaration() {
        for (Object node : unit.imports()) {
            var declaration = (ImportDeclaration) node;
            if (!projectCalls || declaration.isStatic() || declaration.isOnDemand()
                    || !(declaration.resolveBinding() instanceof ITypeBinding imported) || imported.isRecovered()) {
                throw unsupported(declaration, "expected an explicit type import in the project profile");
            }
        }
        if (unit.getModule() != null
                || unit.getPackage() != null && !unit.getPackage().annotations().isEmpty()
                || unit.types().size() != 1 || !(unit.types().getFirst() instanceof AbstractTypeDeclaration type)) {
            throw unsupported(unit, "expected one top-level type");
        }
        var binding = type.resolveBinding();
        if (binding == null || binding.isRecovered()) throw unsupported(type, "unresolved type binding");
        return type;
    }

    TypeDeclaration checkedClass(String marker) {
        var declaration = checkedDeclaration();
        if (!(declaration instanceof TypeDeclaration type)) {
            throw unsupported(declaration, "expected an ordinary class");
        }
        boolean approvedModifiers = marker == null ? onlyPublic(type.modifiers())
            : type.getModifiers() == Modifier.PUBLIC && type.modifiers().size() == 2
                && SpringHttp.hasMarker(type.modifiers(), marker);
        if (type.isInterface() || !approvedModifiers || type.getSuperclassType() != null
                || !type.superInterfaceTypes().isEmpty() || !type.typeParameters().isEmpty()
                || !type.permittedTypes().isEmpty() || type.bodyDeclarations().isEmpty()) {
            throw unsupported(type, "expected a public class with an implicit constructor");
        }
        var binding = type.resolveBinding();
        if (binding == null || binding.isRecovered()) throw unsupported(type, "unresolved class binding");
        return type;
    }

    Application.Builder application(TypeDeclaration type) {
        return Application.newBuilder().setSchemaVersion(1).setJavaVersion(21)
            .setClassName(type.resolveBinding().getQualifiedName()).setLocation(at(type));
    }

    private Application extract() {
        var type = checkedClass();
        var app = application(type);
        if (type.bodyDeclarations().size() == 1
                && type.bodyDeclarations().getFirst() instanceof MethodDeclaration main
                && main.getName().getIdentifier().equals("main")
                && main.getReturnType2() instanceof PrimitiveType mainResult
                && mainResult.getPrimitiveTypeCode() == PrimitiveType.VOID
                && Modifier.isStatic(main.getModifiers())) {
            return app.setProfile("console-v1").setConsoleMain(consoleMain(main)).build();
        }
        boolean staticProfile = type.bodyDeclarations().getFirst() instanceof MethodDeclaration first
            && Modifier.isStatic(first.getModifiers());
        app.setProfile(staticProfile ? "static-int-v1" : "calculator-v1");
        var targets = new HashMap<String, Integer>();
        var names = new HashSet<String>();
        for (Object member : type.bodyDeclarations()) {
            if (!(member instanceof MethodDeclaration method)) {
                throw unsupported((ASTNode) member, "only method declarations are supported");
            }
            if (!staticProfile && !names.add(method.getName().getIdentifier())) {
                throw unsupported(method, "method overloading is outside calculator-v1");
            }
            app.addMethods(method(method, staticProfile, targets));
            if (staticProfile) {
                targets.put(method.resolveBinding().getKey(), app.getMethodsCount() - 1);
            }
        }
        return app.build();
    }

    private record Declaration(Analyzer analyzer, MethodDeclaration method, String owner) {}

    private static Application extractProject(Project project, List<Analyzer> analyzers) {
        var declarations = new LinkedHashMap<String, Declaration>();
        var owners = new HashSet<String>();
        Application.Builder app = null;
        for (Analyzer analyzer : analyzers) {
            var type = analyzer.checkedClass();
            String owner = type.resolveBinding().getQualifiedName();
            if (!owners.add(owner)) throw analyzer.unsupported(type, "duplicate declaring class");
            if (app == null) app = addArtifacts(analyzer.application(type).setProfile("project-int-v1"), project);
            for (Object member : type.bodyDeclarations()) {
                if (!(member instanceof MethodDeclaration method) || method.resolveBinding() == null
                        || method.resolveBinding().isRecovered()) {
                    throw analyzer.unsupported((ASTNode) member, "expected a resolved static method declaration");
                }
                var previous = declarations.putIfAbsent(method.resolveBinding().getKey(),
                    new Declaration(analyzer, method, owner));
                if (previous != null) throw analyzer.unsupported(method, "duplicate method declaration");
            }
        }
        var waiting = new HashMap<String, Integer>();
        var callers = new HashMap<String, List<String>>();
        var ready = new ArrayDeque<String>();
        declarations.forEach((key, declaration) -> {
            var dependencies = new java.util.LinkedHashSet<String>();
            declaration.method().accept(new ASTVisitor() {
                @Override
                public boolean visit(MethodInvocation call) {
                    var target = methodKey(call);
                    if (declarations.containsKey(target)) dependencies.add(target);
                    return true;
                }
            });
            waiting.put(key, dependencies.size());
            if (dependencies.isEmpty()) ready.add(key);
            for (String target : dependencies) {
                callers.computeIfAbsent(target, ignored -> new ArrayList<>()).add(key);
            }
        });

        var targets = new HashMap<String, Integer>();
        while (!ready.isEmpty()) {
            String key = ready.remove();
            var declaration = declarations.get(key);
            app.addMethods(declaration.analyzer().method(declaration.method(), true, targets)
                .toBuilder().setDeclaringClass(declaration.owner()));
            targets.put(key, app.getMethodsCount() - 1);
            for (String caller : callers.getOrDefault(key, List.of())) {
                if (waiting.computeIfPresent(caller, (ignored, count) -> count - 1) == 0) ready.add(caller);
            }
        }
        for (var entry : declarations.entrySet()) {
            if (!targets.containsKey(entry.getKey())) {
                var declaration = entry.getValue();
                throw declaration.analyzer().unsupported(declaration.method(), "recursive project call graph");
            }
        }
        return app.build();
    }

    static Application.Builder addArtifacts(Application.Builder app, Project project) {
        for (LockedArtifact artifact : project.artifacts()) {
            app.addDependencies(MavenArtifact.newBuilder()
                .setCoordinate(artifact.coordinate()).setSha256(artifact.sha256()).setScope(artifact.scope()));
        }
        return app;
    }

    private static String methodKey(MethodInvocation call) {
        var binding = call.resolveMethodBinding();
        return binding == null || binding.isRecovered() ? null : binding.getMethodDeclaration().getKey();
    }

    SingleVariableDeclaration checkedMain(MethodDeclaration main) {
        var binding = main.resolveBinding();
        if (binding == null || binding.isRecovered() || main.isConstructor()
                || main.modifiers().size() != 2
                || main.getModifiers() != (Modifier.PUBLIC | Modifier.STATIC)
                || !(main.getReturnType2() instanceof PrimitiveType result)
                || result.getPrimitiveTypeCode() != PrimitiveType.VOID || !result.annotations().isEmpty()
                || !main.typeParameters().isEmpty() || !main.thrownExceptionTypes().isEmpty()
                || main.getReceiverType() != null || main.getBody() == null
                || main.parameters().size() != 1) {
            throw unsupported(main, "expected public static void main(String[] args)");
        }
        var parameter = (SingleVariableDeclaration) main.parameters().getFirst();
        if (!parameter.modifiers().isEmpty() || parameter.isVarargs()
                || !parameter.extraDimensions().isEmpty()
                || !(parameter.getType() instanceof ArrayType array) || array.getDimensions() != 1
                || !((Dimension) array.dimensions().getFirst()).annotations().isEmpty()
                || !(array.getElementType() instanceof SimpleType element) || !element.annotations().isEmpty()
                || !namedType(element.resolveBinding(), "java.lang.String")) {
            throw unsupported(parameter, "expected a plain String[] main parameter");
        }
        return parameter;
    }

    private ConsoleMain consoleMain(MethodDeclaration main) {
        checkedMain(main);
        var console = ConsoleMain.newBuilder().setLocation(at(main));
        for (Object node : main.getBody().statements()) {
            console.addLines(printLine((Statement) node));
        }
        return console.build();
    }

    private PrintLine printLine(Statement statement) {
        if (!(statement instanceof ExpressionStatement expression)
                || !(expression.getExpression() instanceof MethodInvocation call)
                || !call.typeArguments().isEmpty() || call.arguments().size() != 1
                || !(call.arguments().getFirst() instanceof StringLiteral literal)
                || !(call.getExpression() instanceof QualifiedName receiver)
                || !(receiver.getQualifier().resolveBinding() instanceof ITypeBinding owner)
                || !namedType(owner, "java.lang.System")
                || !(receiver.resolveBinding() instanceof IVariableBinding field)
                || !field.isField() || !Modifier.isStatic(field.getModifiers())
                || !field.getName().equals("out") || !namedType(field.getDeclaringClass(), "java.lang.System")) {
            throw unsupported(statement, "expected System.out.println with a string literal");
        }
        var target = call.resolveMethodBinding();
        if (target == null || target.isRecovered() || !target.getName().equals("println")
                || Modifier.isStatic(target.getModifiers())
                || !namedType(target.getDeclaringClass(), "java.io.PrintStream")
                || target.getParameterTypes().length != 1
                || !namedType(target.getParameterTypes()[0], "java.lang.String")) {
            throw unsupported(call, "expected java.io.PrintStream.println(java.lang.String)");
        }
        String text = literal.getLiteralValue();
        if (text.codePoints().anyMatch(value -> value >= Character.MIN_SURROGATE
                && value <= Character.MAX_SURROGATE)) {
            throw unsupported(literal, "unpaired UTF-16 surrogate cannot be printed by console-v1");
        }
        return PrintLine.newBuilder().setLocation(at(statement)).setText(text).build();
    }

    static boolean namedType(ITypeBinding type, String qualifiedName) {
        return type != null && !type.isRecovered() && qualifiedName.equals(type.getQualifiedName());
    }

    private Method method(MethodDeclaration method, boolean staticProfile, Map<String, Integer> targets) {
        return method(method, staticProfile, targets, false);
    }

    private Method method(MethodDeclaration method, boolean staticProfile, Map<String, Integer> targets,
            boolean service) {
        var binding = method.resolveBinding();
        if (binding == null || binding.isRecovered() || method.isConstructor()
                || !(staticProfile ? method.modifiers().size() == 2
                    && method.getModifiers() == (Modifier.PUBLIC | Modifier.STATIC)
                    : publicInstanceModifiers(method, service)) || !isInt(binding.getReturnType())
                || !method.typeParameters().isEmpty() || !method.thrownExceptionTypes().isEmpty()
                || method.getReceiverType() != null || method.getBody() == null
                || method.getBody().statements().size() != 1
                || !(method.getBody().statements().getFirst() instanceof ReturnStatement result)) {
            throw unsupported(method, "expected a public int method matching the class profile with one return statement");
        }
        var ir = Method.newBuilder().setName(binding.getName()).setLocation(at(method));
        var keys = new ArrayList<String>();
        for (Object node : method.parameters()) {
            var parameter = (SingleVariableDeclaration) node;
            var variable = parameter.resolveBinding();
            if (variable == null || variable.isRecovered() || !parameter.modifiers().isEmpty()
                    || !isInt(variable.getType()) || !plainInt(parameter.getType())) {
                throw unsupported(parameter, "expected a plain int parameter");
            }
            keys.add(variable.getKey());
            ir.addIntParameters(variable.getName());
        }
        if (!plainInt(method.getReturnType2())) {
            throw unsupported(method, "expected a plain int return type");
        }
        return ir.setIntResult(expr(result.getExpression(), keys, targets, 0)).build();
    }

    Method serviceMethod(MethodDeclaration method) {
        return method(method, false, Map.of(), true);
    }

    Expr endpointExpression(Expression node, IVariableBinding parameter) {
        return expr(node, List.of(parameter.getKey()), Map.of(), 0);
    }

    record InjectedCall(IVariableBinding field, IMethodBinding method,
            IVariableBinding request, List<String> requestComponents) {
        InjectedCall(IVariableBinding field, IMethodBinding method) {
            this(field, method, null, List.of());
        }
    }

    Expr recordArgument(Expression node, IVariableBinding parameter, InjectedCall service) {
        return expr(node, List.of(parameter.getKey()), Map.of(), service, 0);
    }

    Expr stringRecordArgument(Expression node, IVariableBinding parameter, InjectedCall service) {
        int depth = 0;
        while (node instanceof ParenthesizedExpression parent) {
            if (++depth > 32) throw unsupported(node, "String expression nesting exceeds 32 levels");
            node = parent.getExpression();
        }
        var ir = Expr.newBuilder().setLocation(at(node));
        if (node instanceof NullLiteral) return ir.setNullLiteral(true).build();
        if (!namedType(node.resolveTypeBinding(), "java.lang.String")) {
            throw unsupported(node, "expected a String record component expression");
        }
        if (node instanceof StringLiteral literal) {
            var value = Utf16Literal.newBuilder();
            literal.getLiteralValue().chars().forEach(value::addCodeUnits);
            return ir.setStringLiteral(value).build();
        }
        if (node instanceof MethodInvocation call && service.request() != null
                && call.getExpression() instanceof SimpleName receiver
                && service.request().isEqualTo(receiver.resolveBinding())
                && call.typeArguments().isEmpty() && call.arguments().isEmpty()) {
            var target = call.resolveMethodBinding();
            int index = service.requestComponents().indexOf(call.getName().getIdentifier());
            if (index >= 0 && target != null && !target.isRecovered()
                    && target.getDeclaringClass().isEqualTo(service.request().getType())) {
                return ir.setRequestComponent(index).build();
            }
        }
        throw unsupported(node, "expected a request String accessor, String literal or null");
    }

    private Expr expr(Expression node, List<String> keys, Map<String, Integer> targets, int depth) {
        return expr(node, keys, targets, null, depth);
    }

    private Expr expr(Expression node, List<String> keys, Map<String, Integer> targets,
            InjectedCall service, int depth) {
        if (depth > 32) throw unsupported(node, "expression nesting exceeds 32 levels");
        if (!isInt(node.resolveTypeBinding())) throw unsupported(node, "expected an int expression");
        var ir = Expr.newBuilder().setLocation(at(node));
        if (node instanceof ParenthesizedExpression parent) {
            return expr(parent.getExpression(), keys, targets, service, depth + 1).toBuilder().setLocation(at(node)).build();
        }
        if ((node instanceof NumberLiteral || node instanceof PrefixExpression prefix
                && prefix.getOperator() == PrefixExpression.Operator.MINUS
                && prefix.getOperand() instanceof NumberLiteral)
                && node.resolveConstantExpressionValue() instanceof Integer value) {
            return ir.setLiteral(value).build();
        }
        if (node instanceof SimpleName name && name.resolveBinding() instanceof IVariableBinding variable) {
            int index = keys.indexOf(variable.getKey());
            if (index >= 0) return ir.setParameterIndex(index).build();
        }
        if (node instanceof InfixExpression binary && !binary.hasExtendedOperands()) {
            var operator = binary.getOperator();
            if (operator == InfixExpression.Operator.PLUS || operator == InfixExpression.Operator.MINUS) {
                return ir.setBinary(Binary.newBuilder()
                    .setOperator(operator == InfixExpression.Operator.PLUS
                        ? Binary.Operator.ADD : Binary.Operator.SUBTRACT)
                    .setLeft(expr(binary.getLeftOperand(), keys, targets, service, depth + 1))
                    .setRight(expr(binary.getRightOperand(), keys, targets, service, depth + 1))).build();
            }
        }
        if (service != null && service.request() != null
                && node instanceof MethodInvocation call && call.typeArguments().isEmpty()
                && call.arguments().isEmpty() && call.getExpression() instanceof SimpleName receiver
                && service.request().isEqualTo(receiver.resolveBinding())) {
            var target = call.resolveMethodBinding();
            int index = service.requestComponents().indexOf(call.getName().getIdentifier());
            if (index >= 0 && target != null && !target.isRecovered()
                    && target.getDeclaringClass().isEqualTo(service.request().getType())) {
                return ir.setRequestComponent(index).build();
            }
            throw unsupported(call, "expected a canonical request record accessor");
        }
        if (service != null && node instanceof MethodInvocation call && call.typeArguments().isEmpty()
                && call.arguments().size() == 1) {
            IBinding receiver = null;
            if (call.getExpression() instanceof SimpleName field) receiver = field.resolveBinding();
            if (call.getExpression() instanceof FieldAccess field
                    && field.getExpression() instanceof ThisExpression self && self.getQualifier() == null) {
                receiver = field.resolveFieldBinding();
            }
            var target = call.resolveMethodBinding();
            if (service.field().isEqualTo(receiver) && target != null && !target.isRecovered()
                    && service.method().isEqualTo(target.getMethodDeclaration())) {
                return ir.setServiceCall(ServiceCall.newBuilder().setArgument(
                    expr((Expression) call.arguments().getFirst(), keys, targets, service, depth + 1))).build();
            }
            throw unsupported(call, "expected a call to the injected service method");
        }
        if (node instanceof MethodInvocation call && call.typeArguments().isEmpty()
                && (call.getExpression() == null || projectCalls
                    && call.getExpression() instanceof Name qualifier
                    && qualifier.resolveBinding() instanceof ITypeBinding owner && !owner.isRecovered())) {
            Integer target = targets.get(methodKey(call));
            if (target == null) {
                throw unsupported(call, projectCalls ? "call must resolve to a supported project static method"
                    : "call must resolve to a preceding static method in this class");
            }
            var invocation = StaticCall.newBuilder().setMethodIndex(target);
            for (Object argument : call.arguments()) {
                invocation.addArguments(expr((Expression) argument, keys, targets, service, depth + 1));
            }
            return ir.setStaticCall(invocation).build();
        }
        throw unsupported(node, "unsupported int expression or qualified call");
    }

    static boolean plainInt(Type type) {
        return type instanceof PrimitiveType primitive
            && primitive.getPrimitiveTypeCode() == PrimitiveType.INT && primitive.annotations().isEmpty();
    }

    static boolean plainString(Type type) {
        return type instanceof SimpleType value && value.annotations().isEmpty()
            && namedType(value.resolveBinding(), "java.lang.String");
    }

    private static boolean isInt(ITypeBinding type) {
        return type != null && type.isPrimitive() && "int".equals(type.getName());
    }

    private static boolean publicInstanceModifiers(MethodDeclaration method, boolean allowOverride) {
        if (onlyPublic(method.modifiers())) return true;
        return allowOverride && method.getModifiers() == Modifier.PUBLIC && method.modifiers().size() == 2
            && method.modifiers().stream().anyMatch(node -> node instanceof MarkerAnnotation annotation
                && namedType(annotation.resolveTypeBinding(), "java.lang.Override"));
    }

    private static boolean onlyPublic(List<?> modifiers) {
        return modifiers.size() == 1 && modifiers.getFirst() instanceof Modifier modifier && modifier.isPublic();
    }

    Location at(ASTNode node) {
        int start = node.getStartPosition();
        return Location.newBuilder().setPath(path).setLine(Math.max(1, unit.getLineNumber(start)))
            .setColumn(Math.max(1, unit.getColumnNumber(start) + 1)).build();
    }

    Rejected framework(ASTNode node, String code, String message) {
        var at = at(node);
        return new Rejected(code, path, at.getLine(), at.getColumn(), message);
    }

    Rejected unsupported(ASTNode node, String message) {
        return framework(node, "J2R-E201", message);
    }
}
