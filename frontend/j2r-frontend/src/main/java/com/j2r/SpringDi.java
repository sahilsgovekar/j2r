package com.j2r;

import com.j2r.ir.v1.*;
import java.util.List;
import org.eclipse.jdt.core.dom.*;

final class SpringDi {
    private static final String SERVICE = "org.springframework.stereotype.Service";

    private record Source(Analyzer analyzer, AbstractTypeDeclaration declaration) {}

    static Application extract(Project project, List<Analyzer> analyzers, Analyzer boot, TypeDeclaration app) {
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

        var records = sources.stream().filter(source -> source.declaration() instanceof RecordDeclaration).toList();
        if (records.size() != 1) throw boot.unsupported(app, "expected one response record");
        var record = records.getFirst();
        var recordIr = checkedRecord(record);
        for (Source source : sources) {
            if (source != controller && source != service && source != contract && source != record) {
                throw source.analyzer().unsupported(source.declaration(), "extra source type is outside spring-di-record-v1");
            }
        }

        var route = SpringHttp.handler(controller.analyzer(), members.handler(), false);
        var method = route.method();
        if (!(method.getReturnType2() instanceof SimpleType returnType) || !returnType.annotations().isEmpty()
                || !returnType.resolveBinding().isEqualTo(record.declaration().resolveBinding())
                || !(route.result().getExpression() instanceof ClassInstanceCreation creation)
                || creation.getExpression() != null || creation.getAnonymousClassDeclaration() != null
                || !creation.typeArguments().isEmpty() || !(creation.getType() instanceof SimpleType recordType)
                || !recordType.annotations().isEmpty()
                || !recordType.resolveBinding().isEqualTo(record.declaration().resolveBinding())
                || creation.arguments().size() != recordIr.getComponentsCount()) {
            throw controller.analyzer().unsupported(method, "expected a new instance of the response record");
        }
        var constructor = creation.resolveConstructorBinding();
        if (constructor == null || constructor.isRecovered()
                || !constructor.getDeclaringClass().isEqualTo(record.declaration().resolveBinding())
                || constructor.getParameterTypes().length != recordIr.getComponentsCount()) {
            throw controller.analyzer().unsupported(creation, "unresolved canonical record constructor");
        }
        var endpoint = HttpEndpoint.newBuilder().setRoute(route.route())
            .setLocation(controller.analyzer().at(route.mapping()));
        var injected = new Analyzer.InjectedCall(field, invokedMethod.getMethodDeclaration());
        for (Object argument : creation.arguments()) {
            endpoint.addRecordArguments(controller.analyzer().recordArgument(
                (Expression) argument, route.parameter(), injected));
        }
        return Analyzer.addArtifacts(boot.application(app), project).setProfile("spring-di-record-v1")
            .setHttpEndpoint(endpoint)
            .setResponseRecord(recordIr)
            .setServiceBinding(ServiceBinding.newBuilder().setFieldName(field.getName())
                .setDependencyType(field.getType().getQualifiedName())
                .setServiceClass(serviceType.resolveBinding().getQualifiedName())
                .setMethod(serviceIr).setLocation(controller.analyzer().at(members.constructor())))
            .addMethods(Method.newBuilder().setName(method.getName().getIdentifier())
                .setDeclaringClass(controllerType.resolveBinding().getQualifiedName())
                .addIntParameters(route.parameter().getName()).setLocation(controller.analyzer().at(method)))
            .build();
    }

    private record Members(IVariableBinding field, MethodDeclaration constructor, MethodDeclaration handler) {}

    private static Members controllerMembers(Analyzer analyzer, TypeDeclaration type) {
        FieldDeclaration field = null;
        MethodDeclaration constructor = null;
        MethodDeclaration handler = null;
        for (Object member : type.bodyDeclarations()) {
            if (member instanceof FieldDeclaration value && field == null) field = value;
            else if (member instanceof MethodDeclaration method && method.isConstructor() && constructor == null) {
                constructor = method;
            } else if (member instanceof MethodDeclaration method && !method.isConstructor() && handler == null) {
                handler = method;
            } else throw analyzer.unsupported((ASTNode) member, "expected one field, one constructor and one route");
        }
        if (field == null || constructor == null || handler == null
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
        return new Members(binding, constructor, handler);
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

    private static RecordDecl checkedRecord(Source source) {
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
            if (!Analyzer.plainInt(component.getType()) || !component.modifiers().isEmpty()
                    || component.isVarargs() || !component.extraDimensions().isEmpty()) {
                throw source.analyzer().unsupported(component, "expected a plain int record component");
            }
            ir.addComponents(RecordComponent.newBuilder().setName(component.getName().getIdentifier())
                .setLocation(source.analyzer().at(component)));
        }
        return ir.build();
    }
}
