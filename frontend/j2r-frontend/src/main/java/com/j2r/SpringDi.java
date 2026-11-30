package com.j2r;

import com.j2r.ir.v1.*;
import java.util.List;
import java.util.ArrayList;
import java.util.HashSet;
import org.eclipse.jdt.core.dom.*;

final class SpringDi {
    private static final String SERVICE = "org.springframework.stereotype.Service";

    private record Source(Analyzer analyzer, AbstractTypeDeclaration declaration) {}

    static Application extract(Project project, List<Analyzer> analyzers, Analyzer boot, TypeDeclaration app, boolean validationClasspath) {
        var sources = analyzers.stream().filter(analyzer -> analyzer != boot)
            .map(analyzer -> new Source(analyzer, analyzer.checkedDeclaration())).toList();
        var controllers = sources.stream().filter(source ->
            SpringHttp.hasMarker(source.declaration().modifiers(), SpringHttp.CONTROLLER)).toList();
        if (controllers.size() != 1) {
            throw boot.unsupported(app, "spring-di-record-v1 requires exactly one controller");
        }
        var controller = controllers.getFirst();
        var controllerType = controller.analyzer().checkedClass(SpringHttp.CONTROLLER);
        var members = controllerMembers(controller.analyzer(), controllerType);
        var field = members.field();
        var candidates = sources.stream().filter(source ->
            SpringHttp.hasMarker(source.declaration().modifiers(), SERVICE)
                && source.declaration().resolveBinding().isAssignmentCompatible(field.getType())).toList();
        if (candidates.isEmpty()) {
            throw controller.analyzer().framework(members.constructor(), "J2R-E401",
                "no @Service bean satisfies constructor dependency " + field.getType().getQualifiedName());
        }
        if (candidates.size() > 1) {
            throw controller.analyzer().framework(members.constructor(), "J2R-E402",
                "multiple @Service beans satisfy constructor dependency " + field.getType().getQualifiedName());
        }
        var service = candidates.getFirst();
        var serviceType = checkedService(service);
        var serviceMethod = (MethodDeclaration) serviceType.bodyDeclarations().getFirst();
        var serviceIr = service.analyzer().serviceMethod(serviceMethod).toBuilder()
            .setDeclaringClass(serviceType.resolveBinding().getQualifiedName()).build();
        if (serviceIr.getIntParametersCount() != 1) {
            throw service.analyzer().unsupported(serviceMethod, "expected one int service parameter");
        }
        IMethodBinding invokedMethod = serviceMethod.resolveBinding();
        Source contract = null;
        if (field.getType().isInterface()) {
            var matches = sources.stream().filter(source ->
                source.declaration().resolveBinding().isEqualTo(field.getType())).toList();
            if (matches.size() != 1) {
                throw controller.analyzer().unsupported(members.constructor(), "expected a source service interface");
            }
            contract = matches.getFirst();
            invokedMethod = checkInterface(contract, serviceMethod);
        } else if (!field.getType().isEqualTo(serviceType.resolveBinding())) {
            throw controller.analyzer().unsupported(members.constructor(), "expected exact service type or its interface");
        }

        var routes = members.handlers().stream().map(method -> SpringHttp.isPost(method)
            ? SpringHttp.postHandler(controller.analyzer(), method)
            : SpringHttp.handler(controller.analyzer(), method, false)).toList();
        var responseBinding = routes.getFirst().method().getReturnType2().resolveBinding();
        var records = sources.stream().filter(source -> source.declaration() instanceof RecordDeclaration).toList();
        var responseSource = recordSource(records, responseBinding, controller.analyzer(), routes.getFirst().method());
        var recordIr = checkedRecord(responseSource, false);
        Source requestSource = null;
        RecordDecl requestIr = null;
        for (var route : routes) {
            if (route.verb() == HttpRoute.Verb.POST) {
                var candidate = recordSource(records, route.parameter().getType(), controller.analyzer(), route.method());
                if (requestSource != null && candidate != requestSource) {
                    throw controller.analyzer().unsupported(route.method(), "POST handlers must use the same request record");
                }
                requestSource = candidate;
                requestIr = checkedRecord(candidate, validationClasspath);
            }
        }
        if (requestSource == responseSource) {
            throw controller.analyzer().unsupported(responseSource.declaration(), "use distinct request and response records");
        }
        for (Source source : sources) {
            if (source != controller && source != service && source != contract
                    && source != responseSource && source != requestSource) {
                throw source.analyzer().unsupported(source.declaration(), "extra source type is outside the Spring route profile");
            }
        }

        boolean validates = routes.stream().anyMatch(SpringHttp.Handler::validateBody);
        boolean constrained = requestIr != null && requestIr.getComponentsList().stream()
            .anyMatch(component -> component.getConstraintsCount() > 0 || component.getStringConstraintsCount() > 0);
        boolean validationProfile = validates || constrained;
        if (validationProfile && !validationClasspath) {
            throw boot.unsupported(app, "request validation requires the pinned validation dependency graph");
        }
        boolean routeTable = routes.size() > 1 || requestSource != null;
        boolean strings = recordIr.getComponentsList().stream()
            .anyMatch(component -> component.getKind() == RecordComponent.Kind.STRING)
            || requestIr != null && requestIr.getComponentsList().stream()
                .anyMatch(component -> component.getKind() == RecordComponent.Kind.STRING);
        String profile = strings ? "spring-string-dto-v1"
            : validationProfile ? "spring-validation-v1"
            : routeTable ? "spring-json-routes-v1" : "spring-di-record-v1";
        routeTable = routeTable || strings;
        var application = Analyzer.addArtifacts(boot.application(app), project)
            .setProfile(profile)
            .setResponseRecord(recordIr)
            .setServiceBinding(ServiceBinding.newBuilder().setFieldName(field.getName())
                .setDependencyType(field.getType().getQualifiedName())
                .setServiceClass(serviceType.resolveBinding().getQualifiedName())
                .setMethod(serviceIr).setLocation(controller.analyzer().at(members.constructor())));
        if (requestIr != null) application.setRequestRecord(requestIr);
        var identities = new HashSet<String>();
        for (var route : routes) {
            String identity = route.verb().name() + " " + route.route();
            // Path variable names do not distinguish Spring mappings.
            String matchingIdentity = identity.replaceAll("\\{[^}]+\\}", "{}");
            if (!identities.add(matchingIdentity)) {
                throw controller.analyzer().framework(route.mapping(), "J2R-E403", "duplicate HTTP mapping " + identity);
            }
            var handler = Method.newBuilder().setName(route.method().getName().getIdentifier())
                .setDeclaringClass(controllerType.resolveBinding().getQualifiedName())
                .setLocation(controller.analyzer().at(route.method()));
            var injected = new Analyzer.InjectedCall(field, invokedMethod.getMethodDeclaration());
            if (route.verb() == HttpRoute.Verb.POST) {
                handler.setRecordParameter(route.parameter().getName());
                injected = new Analyzer.InjectedCall(field, invokedMethod.getMethodDeclaration(), route.parameter(),
                    requestIr.getComponentsList().stream().map(RecordComponent::getName).toList());
            } else {
                handler.addIntParameters(route.parameter().getName());
            }
            var arguments = responseArguments(controller.analyzer(), route, responseSource, recordIr, injected);
            if (routeTable) {
                application.addHttpRoutes(HttpRoute.newBuilder().setVerb(route.verb()).setRoute(route.route())
                    .setValidateBody(route.validateBody())
                    .setHandlerIndex(application.getMethodsCount()).addAllRecordArguments(arguments)
                    .setLocation(controller.analyzer().at(route.mapping())));
            } else {
                application.setHttpEndpoint(HttpEndpoint.newBuilder().setRoute(route.route())
                    .addAllRecordArguments(arguments).setLocation(controller.analyzer().at(route.mapping())));
            }
            application.addMethods(handler);
        }
        return application.build();
    }

    private static Source recordSource(List<Source> records, ITypeBinding binding, Analyzer analyzer, ASTNode node) {
        for (Source source : records) {
            if (source.declaration().resolveBinding().isEqualTo(binding)) return source;
        }
        throw analyzer.unsupported(node, "expected a source record type");
    }

    private static List<Expr> responseArguments(Analyzer analyzer, SpringHttp.Handler route,
            Source record, RecordDecl recordIr, Analyzer.InjectedCall injected) {
        var method = route.method();
        if (!(method.getReturnType2() instanceof SimpleType returnType) || !returnType.annotations().isEmpty()
                || !returnType.resolveBinding().isEqualTo(record.declaration().resolveBinding())
                || !(route.result().getExpression() instanceof ClassInstanceCreation creation)
                || creation.getExpression() != null || creation.getAnonymousClassDeclaration() != null
                || !creation.typeArguments().isEmpty() || !(creation.getType() instanceof SimpleType recordType)
                || !recordType.annotations().isEmpty()
                || !recordType.resolveBinding().isEqualTo(record.declaration().resolveBinding())
                || creation.arguments().size() != recordIr.getComponentsCount()) {
            throw analyzer.unsupported(method, "expected a new instance of the response record");
        }
        var constructor = creation.resolveConstructorBinding();
        if (constructor == null || constructor.isRecovered()
                || !constructor.getDeclaringClass().isEqualTo(record.declaration().resolveBinding())
                || constructor.getParameterTypes().length != recordIr.getComponentsCount()) {
            throw analyzer.unsupported(creation, "unresolved canonical record constructor");
        }
        var arguments = new ArrayList<Expr>();
        for (int index = 0; index < creation.arguments().size(); index++) {
            var argument = (Expression) creation.arguments().get(index);
            var component = recordIr.getComponents(index);
            arguments.add(component.getKind() == RecordComponent.Kind.STRING
                ? analyzer.stringRecordArgument(argument, route.parameter(), injected)
                : analyzer.recordArgument(argument, route.parameter(), injected));
        }
        return arguments;
    }

    private record Members(IVariableBinding field, MethodDeclaration constructor, List<MethodDeclaration> handlers) {}

    private static Members controllerMembers(Analyzer analyzer, TypeDeclaration type) {
        FieldDeclaration field = null;
        MethodDeclaration constructor = null;
        var handlers = new ArrayList<MethodDeclaration>();
        for (Object member : type.bodyDeclarations()) {
            if (member instanceof FieldDeclaration value && field == null) field = value;
            else if (member instanceof MethodDeclaration method && method.isConstructor() && constructor == null) {
                constructor = method;
            } else if (member instanceof MethodDeclaration method && !method.isConstructor()) {
                handlers.add(method);
            } else throw analyzer.unsupported((ASTNode) member, "expected one field, one constructor and route methods");
        }
        if (field == null || constructor == null || handlers.isEmpty()
                || field.modifiers().size() != 2 || field.getModifiers() != (Modifier.PRIVATE | Modifier.FINAL)
                || !(field.getType() instanceof SimpleType fieldType) || !fieldType.annotations().isEmpty()
                || field.fragments().size() != 1) {
            throw analyzer.unsupported(type, "expected a private final service field and a public injection constructor");
        }
        var fragment = (VariableDeclarationFragment) field.fragments().getFirst();
        var binding = fragment.resolveBinding();
        if (binding == null || binding.isRecovered() || fragment.getInitializer() != null
                || !fragment.extraDimensions().isEmpty() || binding.getType().isArray()
                || constructor.modifiers().size() != 1 || constructor.getModifiers() != Modifier.PUBLIC
                || !constructor.typeParameters().isEmpty() || !constructor.thrownExceptionTypes().isEmpty()
                || constructor.getReceiverType() != null || constructor.parameters().size() != 1
                || constructor.getBody() == null || constructor.getBody().statements().size() != 1) {
            throw analyzer.unsupported(constructor, "expected one plain constructor dependency and field assignment");
        }
        var parameter = (SingleVariableDeclaration) constructor.parameters().getFirst();
        var variable = parameter.resolveBinding();
        if (variable == null || variable.isRecovered() || !parameter.modifiers().isEmpty()
                || parameter.isVarargs() || !parameter.extraDimensions().isEmpty()
                || !(parameter.getType() instanceof SimpleType paramType) || !paramType.annotations().isEmpty()
                || !variable.getType().isEqualTo(binding.getType())
                || !(constructor.getBody().statements().getFirst() instanceof ExpressionStatement statement)
                || !(statement.getExpression() instanceof Assignment assignment)
                || assignment.getOperator() != Assignment.Operator.ASSIGN
                || !(assignment.getLeftHandSide() instanceof FieldAccess access)
                || !(access.getExpression() instanceof ThisExpression self) || self.getQualifier() != null
                || !binding.isEqualTo(access.resolveFieldBinding())
                || !(assignment.getRightHandSide() instanceof SimpleName value)
                || !variable.isEqualTo(value.resolveBinding())) {
            throw analyzer.unsupported(constructor, "expected this.service = constructorParameter");
        }
        return new Members(binding, constructor, List.copyOf(handlers));
    }

    private static TypeDeclaration checkedService(Source source) {
        var analyzer = source.analyzer();
        if (!(source.declaration() instanceof TypeDeclaration type) || type.isInterface()
                || type.modifiers().size() != 2 || type.getModifiers() != Modifier.PUBLIC
                || !SpringHttp.hasMarker(type.modifiers(), SERVICE)
                || type.getSuperclassType() != null || !type.typeParameters().isEmpty()
                || !type.permittedTypes().isEmpty() || type.superInterfaceTypes().size() > 1
                || type.bodyDeclarations().size() != 1
                || !(type.bodyDeclarations().getFirst() instanceof MethodDeclaration)) {
            throw analyzer.unsupported(source.declaration(), "expected a stateless @Service with one int method");
        }
        for (Object implemented : type.superInterfaceTypes()) {
            if (!(implemented instanceof SimpleType contract) || !contract.annotations().isEmpty()) {
                throw analyzer.unsupported(type, "expected a plain service interface");
            }
        }
        return type;
    }

    private static IMethodBinding checkInterface(Source source, MethodDeclaration implementation) {
        if (!(source.declaration() instanceof TypeDeclaration type) || !type.isInterface()
                || type.modifiers().size() != 1 || type.getModifiers() != Modifier.PUBLIC
                || !type.typeParameters().isEmpty() || !type.superInterfaceTypes().isEmpty()
                || !type.permittedTypes().isEmpty() || type.bodyDeclarations().size() != 1
                || !(type.bodyDeclarations().getFirst() instanceof MethodDeclaration method)
                || !method.modifiers().isEmpty() || !method.typeParameters().isEmpty()
                || !method.thrownExceptionTypes().isEmpty() || method.getReceiverType() != null
                || !method.extraDimensions().isEmpty() || !Analyzer.plainInt(method.getReturnType2())
                || method.getBody() != null || method.parameters().size() != 1) {
            throw source.analyzer().unsupported(source.declaration(), "expected a plain one-method int service interface");
        }
        var parameter = (SingleVariableDeclaration) method.parameters().getFirst();
        if (!Analyzer.plainInt(parameter.getType()) || !parameter.modifiers().isEmpty()
                || parameter.isVarargs() || !parameter.extraDimensions().isEmpty()
                || method.resolveBinding() == null || method.resolveBinding().isRecovered()
                || !implementation.resolveBinding().overrides(method.resolveBinding())) {
            throw source.analyzer().unsupported(method, "service must implement the declared int signature");
        }
        return method.resolveBinding();
    }

    private static RecordDecl checkedRecord(Source source, boolean constraintsAllowed) {
        var record = (RecordDeclaration) source.declaration();
        if (record.modifiers().size() != 1 || record.getModifiers() != Modifier.PUBLIC
                || !record.typeParameters().isEmpty() || !record.superInterfaceTypes().isEmpty()
                || !record.bodyDeclarations().isEmpty() || record.recordComponents().isEmpty()) {
            throw source.analyzer().unsupported(record, "expected a public record with plain int components");
        }
        var ir = RecordDecl.newBuilder().setQualifiedName(record.resolveBinding().getQualifiedName())
            .setLocation(source.analyzer().at(record));
        for (Object node : record.recordComponents()) {
            var component = (SingleVariableDeclaration) node;
            boolean string = Analyzer.plainString(component.getType());
            if (!Analyzer.plainInt(component.getType()) && !string || !constraintsAllowed && !component.modifiers().isEmpty()
                    || component.isVarargs() || !component.extraDimensions().isEmpty()) {
                throw source.analyzer().unsupported(component, "expected a plain int record component or String component");
            }
            var value = RecordComponent.newBuilder().setName(component.getName().getIdentifier())
                .setKind(string ? RecordComponent.Kind.STRING : RecordComponent.Kind.INT)
                .setLocation(source.analyzer().at(component));
            for (Object modifier : component.modifiers()) {
                if (!(modifier instanceof Annotation annotation)) {
                    throw source.analyzer().unsupported(component, "expected request constraint annotations");
                }
                if (string) value.addStringConstraints(SpringValidation.stringConstraint(source.analyzer(), annotation));
                else value.addConstraints(SpringValidation.constraint(source.analyzer(), annotation));
            }
            ir.addComponents(value);
        }
        return ir.build();
    }
}
