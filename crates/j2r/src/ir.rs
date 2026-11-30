use prost::Message;
use std::{collections::HashSet, path::Path};

include!(concat!(env!("OUT_DIR"), "/j2r.ir.v1.rs"));

pub fn load(path: &Path) -> Result<Application, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let application = Application::decode(bytes.as_slice()).map_err(|error| error.to_string())?;
    validate(&application).map_err(str::to_owned)?;
    Ok(application)
}

fn validate(app: &Application) -> Result<(), &'static str> {
    if app.schema_version != 1 || app.java_version != 21 {
        return Err("unsupported schema, Java version or compatibility profile");
    }
    if app.class_name.split('.').any(str::is_empty) {
        return Err("missing class name");
    }
    location(app.location.as_ref())?;
    let routes_profile = matches!(
        app.profile.as_str(),
        "spring-json-routes-v1" | "spring-validation-v1" | "spring-string-dto-v1"
    );
    if !routes_profile && (!app.http_routes.is_empty() || app.request_record.is_some()) {
        return Err("route table and request record require the JSON routes profile");
    }
    if routes_profile && app.http_endpoint.is_some() {
        return Err("JSON routes profile uses the route table");
    }
    let record_profile = app.profile == "spring-di-record-v1" || routes_profile;
    if !record_profile && (app.service_binding.is_some() || app.response_record.is_some()) {
        return Err("service and record metadata require the DI record profile");
    }
    let spring = app.profile == "spring-http-v1" || record_profile;
    if !spring && app.http_endpoint.is_some() {
        return Err("HTTP endpoint requires the Spring profile");
    }
    if !spring && app.profile != "project-int-v1" && !app.dependencies.is_empty() {
        return Err("dependency records require the project profile");
    }
    let mut coordinates = HashSet::new();
    for artifact in &app.dependencies {
        if artifact.coordinate.split(':').count() != 3
            || artifact.coordinate.split(':').any(str::is_empty)
            || !coordinates.insert(&artifact.coordinate)
            || !matches!(
                artifact.scope.as_str(),
                "" | "compile" | "runtime" | "provided"
            )
            || artifact.sha256.len() != 64
            || !artifact
                .sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err("invalid locked Maven artifact");
        }
    }
    match (app.profile.as_str(), app.console_main.as_ref()) {
        ("calculator-v1", None) if !app.methods.is_empty() => {
            validate_methods(&app.methods, false, false)
        }
        ("static-int-v1", None) if !app.methods.is_empty() => {
            validate_methods(&app.methods, true, false)
        }
        ("project-int-v1", None) if !app.methods.is_empty() => {
            validate_methods(&app.methods, true, true)
        }
        ("spring-http-v1" | "spring-di-record-v1", None) => validate_http(app),
        ("spring-json-routes-v1" | "spring-validation-v1" | "spring-string-dto-v1", None) => {
            validate_routes(app)
        }
        ("console-v1", Some(main)) if app.methods.is_empty() => {
            location(main.location.as_ref())?;
            for line in &main.lines {
                location(line.location.as_ref())?;
                if line.text.is_none() {
                    return Err("missing console print literal");
                }
            }
            Ok(())
        }
        _ => Err("IR payload does not match a supported compatibility profile"),
    }
}

fn validate_http(app: &Application) -> Result<(), &'static str> {
    let endpoint = app
        .http_endpoint
        .as_ref()
        .ok_or("missing Spring HTTP endpoint")?;
    location(endpoint.location.as_ref())?;
    if !valid_route(&endpoint.route) {
        return Err("unsupported Spring HTTP route pattern");
    }
    validate_spring_dependency(app)?;
    let [handler] = app.methods.as_slice() else {
        return Err("expected one Spring HTTP handler");
    };
    if handler.int_parameters.len() != 1 || handler.declaring_class == app.class_name {
        return Err("expected one int parameter in a separate controller");
    }
    if app.profile == "spring-di-record-v1" {
        return validate_di(app, handler, endpoint);
    }
    if !endpoint.record_arguments.is_empty() {
        return Err("record arguments require the DI record profile");
    }
    validate_methods(&app.methods, false, true)
}

fn validate_spring_dependency(app: &Application) -> Result<(), &'static str> {
    if !app.dependencies.iter().any(|artifact| {
        artifact.coordinate == "org.springframework.boot:spring-boot-starter-web:3.5.8"
            && artifact.scope == "compile"
    }) {
        return Err("missing Spring Boot 3.5.8 web dependency");
    }
    Ok(())
}

fn validate_di(
    app: &Application,
    handler: &Method,
    endpoint: &HttpEndpoint,
) -> Result<(), &'static str> {
    validate_di_declarations(app, &handler.declaring_class)?;
    validate_handler(handler, false)?;
    validate_record_arguments(
        &endpoint.record_arguments,
        app.response_record.as_ref().unwrap(),
        1,
        0,
    )
}

fn validate_handler(handler: &Method, body: bool) -> Result<(), &'static str> {
    location(handler.location.as_ref())?;
    if handler.name.is_empty()
        || handler.int_result.is_some()
        || if body {
            !handler.int_parameters.is_empty() || handler.record_parameter.is_empty()
        } else {
            handler.int_parameters.len() != 1
                || handler.int_parameters[0].is_empty()
                || !handler.record_parameter.is_empty()
        }
    {
        return Err("invalid controller handler input or result");
    }
    Ok(())
}

fn validate_record_arguments(
    arguments: &[Expr],
    record: &RecordDecl,
    parameters: usize,
    request_components: usize,
) -> Result<(), &'static str> {
    if record.components.len() != arguments.len() {
        return Err("record constructor arity does not match its components");
    }
    for argument in arguments {
        expression(Some(argument), parameters, &[], true, request_components, 0)?;
    }
    Ok(())
}

fn validate_di_declarations(app: &Application, controller: &str) -> Result<(), &'static str> {
    let service = app
        .service_binding
        .as_ref()
        .ok_or("missing injected service")?;
    let record = app
        .response_record
        .as_ref()
        .ok_or("missing response record")?;
    let method = service.method.as_ref().ok_or("missing service method")?;
    location(service.location.as_ref())?;
    location(record.location.as_ref())?;
    if service.field_name.is_empty()
        || service.dependency_type.split('.').any(str::is_empty)
        || service.service_class.split('.').any(str::is_empty)
        || method.declaring_class != service.service_class
        || method.int_parameters.len() != 1
    {
        return Err("invalid injected service declaration");
    }
    let owners = [
        app.class_name.as_str(),
        controller,
        service.service_class.as_str(),
        record.qualified_name.as_str(),
    ];
    if owners
        .iter()
        .any(|owner| owner.split('.').any(str::is_empty))
        || owners.iter().collect::<HashSet<_>>().len() != owners.len()
    {
        return Err("invalid controller or response record declaration");
    }
    validate_methods(std::slice::from_ref(method), false, true)?;
    validate_record(record, false, app.profile == "spring-string-dto-v1")
}

fn validate_record(
    record: &RecordDecl,
    constraints_allowed: bool,
    strings_allowed: bool,
) -> Result<(), &'static str> {
    location(record.location.as_ref())?;
    if record.qualified_name.split('.').any(str::is_empty) || record.components.is_empty() {
        return Err("missing record declaration or components");
    }
    let mut names = HashSet::new();
    for component in &record.components {
        location(component.location.as_ref())?;
        if component.name.is_empty() || !names.insert(&component.name) {
            return Err("missing or duplicate record component name");
        }
        let kind = record_component::Kind::try_from(component.kind)
            .map_err(|_| "unsupported DTO component type")?;
        if !strings_allowed && kind != record_component::Kind::Int {
            return Err("String components require the String DTO profile");
        }
        if kind == record_component::Kind::String && !component.constraints.is_empty()
            || kind == record_component::Kind::Int && !component.string_constraints.is_empty()
        {
            return Err("constraint does not match its DTO component type");
        }
        if !constraints_allowed
            && (!component.constraints.is_empty() || !component.string_constraints.is_empty())
        {
            return Err("request constraints require the validation profile");
        }
        for constraint in &component.string_constraints {
            location(constraint.location.as_ref())?;
            match string_constraint::Kind::try_from(constraint.kind) {
                Ok(string_constraint::Kind::NotBlank)
                    if constraint.min.is_none() && constraint.max.is_none() => {}
                Ok(string_constraint::Kind::Size) => match (constraint.min, constraint.max) {
                    (Some(min), Some(max)) if min <= max && max <= i32::MAX as u32 => {}
                    _ => return Err("invalid String Size bounds"),
                },
                _ => return Err("unsupported String constraint metadata"),
            }
        }
        for constraint in &component.constraints {
            location(constraint.location.as_ref())?;
            match int_constraint::Kind::try_from(constraint.kind) {
                Ok(int_constraint::Kind::Min | int_constraint::Kind::Max)
                    if constraint.bound.is_some() => {}
                Ok(int_constraint::Kind::Positive) if constraint.bound.is_none() => {}
                _ => return Err("unsupported constraint kind or bound"),
            }
        }
    }
    Ok(())
}

fn validate_routes(app: &Application) -> Result<(), &'static str> {
    validate_spring_dependency(app)?;
    let strings = app.profile == "spring-string-dto-v1";
    let validation_profile = app.profile == "spring-validation-v1"
        || strings
            && (app.http_routes.iter().any(|route| route.validate_body)
                || app.request_record.as_ref().is_some_and(|record| {
                    record.components.iter().any(|component| {
                        !component.constraints.is_empty()
                            || !component.string_constraints.is_empty()
                    })
                }));
    if validation_profile {
        for coordinate in [
            "org.springframework.boot:spring-boot-starter-validation:3.5.8",
            "org.hibernate.validator:hibernate-validator:8.0.3.Final",
            "jakarta.validation:jakarta.validation-api:3.0.2",
        ] {
            if !app
                .dependencies
                .iter()
                .any(|artifact| artifact.coordinate == coordinate && artifact.scope == "compile")
            {
                return Err("missing pinned Jakarta validation dependency");
            }
        }
    }
    let first = app.methods.first().ok_or("missing route handlers")?;
    validate_di_declarations(app, &first.declaring_class)?;
    if app.http_routes.is_empty() || app.http_routes.len() != app.methods.len() {
        return Err("route and handler counts differ");
    }
    if let Some(record) = &app.request_record {
        validate_record(record, validation_profile, strings)?;
        let service = app.service_binding.as_ref().unwrap();
        if [
            &app.class_name,
            &first.declaring_class,
            &service.service_class,
            &app.response_record.as_ref().unwrap().qualified_name,
        ]
        .contains(&&record.qualified_name)
        {
            return Err("request record must have a distinct declaring type");
        }
    }
    let mut identities = HashSet::new();
    let mut referenced = HashSet::new();
    let mut post = false;
    for route in &app.http_routes {
        location(route.location.as_ref())?;
        if route.validate_body
            && (!validation_profile || route.verb != http_route::Verb::Post as i32)
        {
            return Err("body validation requires a POST route in the validation profile");
        }
        let index = route.handler_index.ok_or("missing route handler index")?;
        let handler = app
            .methods
            .get(index as usize)
            .ok_or("invalid route handler index")?;
        if !referenced.insert(index) || handler.declaring_class != first.declaring_class {
            return Err("duplicate route handler or controller mismatch");
        }
        let (parameters, request_components, identity) =
            match http_route::Verb::try_from(route.verb) {
                Ok(http_route::Verb::Get) if valid_route(&route.route) => {
                    validate_handler(handler, false)?;
                    let segment = route.route.split('/').nth(1).unwrap();
                    (1, 0, format!("GET /{segment}/{{}}"))
                }
                Ok(http_route::Verb::Post) if valid_static_route(&route.route) => {
                    validate_handler(handler, true)?;
                    let record = app
                        .request_record
                        .as_ref()
                        .ok_or("POST route requires a request record")?;
                    post = true;
                    (0, record.components.len(), format!("POST {}", route.route))
                }
                _ => return Err("unsupported HTTP route method or pattern"),
            };
        if !identities.insert(identity) {
            return Err("duplicate HTTP mapping");
        }
        if strings {
            let request = if route.verb == http_route::Verb::Post as i32 {
                app.request_record.as_ref()
            } else {
                None
            };
            validate_typed_arguments(
                &route.record_arguments,
                app.response_record.as_ref().unwrap(),
                parameters,
                request,
            )?;
        } else {
            validate_record_arguments(
                &route.record_arguments,
                app.response_record.as_ref().unwrap(),
                parameters,
                request_components,
            )?;
        }
    }
    if !post && app.request_record.is_some() {
        return Err("request record requires a POST route");
    }
    Ok(())
}

fn validate_typed_arguments(
    arguments: &[Expr],
    record: &RecordDecl,
    parameters: usize,
    request: Option<&RecordDecl>,
) -> Result<(), &'static str> {
    if arguments.len() != record.components.len() {
        return Err("record constructor arity does not match its components");
    }
    for (argument, component) in arguments.iter().zip(&record.components) {
        if dto_expression_type(argument, parameters, request, 0)? as i32 != component.kind {
            return Err("response expression type does not match record component");
        }
    }
    Ok(())
}

fn dto_expression_type(
    expr: &Expr,
    parameters: usize,
    request: Option<&RecordDecl>,
    depth: usize,
) -> Result<record_component::Kind, &'static str> {
    use record_component::Kind;
    if depth > 32 {
        return Err("expression nesting exceeds 32 levels");
    }
    location(expr.location.as_ref())?;
    match expr.value.as_ref() {
        Some(expr::Value::Literal(_)) => Ok(Kind::Int),
        Some(expr::Value::ParameterIndex(index)) if (*index as usize) < parameters => Ok(Kind::Int),
        Some(expr::Value::RequestComponent(index)) => {
            let component = request
                .and_then(|record| record.components.get(*index as usize))
                .ok_or("invalid typed request component index")?;
            Kind::try_from(component.kind).map_err(|_| "unsupported DTO component type")
        }
        Some(expr::Value::StringLiteral(literal)) => {
            if literal
                .code_units
                .iter()
                .any(|unit| *unit > u16::MAX as u32)
            {
                return Err("invalid UTF-16 literal code unit");
            }
            Ok(Kind::String)
        }
        Some(expr::Value::NullLiteral(true)) => Ok(Kind::String),
        Some(expr::Value::ServiceCall(call)) => {
            let argument = call
                .argument
                .as_deref()
                .ok_or("missing service call argument")?;
            if dto_expression_type(argument, parameters, request, depth + 1)? != Kind::Int {
                return Err("service call requires an int argument");
            }
            Ok(Kind::Int)
        }
        Some(expr::Value::Binary(binary)) => {
            if !matches!(
                binary::Operator::try_from(binary.operator),
                Ok(binary::Operator::Add | binary::Operator::Subtract)
            ) {
                return Err("unsupported binary operator");
            }
            for operand in [binary.left.as_deref(), binary.right.as_deref()] {
                if dto_expression_type(
                    operand.ok_or("missing binary operand")?,
                    parameters,
                    request,
                    depth + 1,
                )? != Kind::Int
                {
                    return Err("integer arithmetic requires int operands");
                }
            }
            Ok(Kind::Int)
        }
        _ => Err("unsupported typed DTO expression"),
    }
}

fn valid_static_route(route: &str) -> bool {
    let segments: Vec<_> = route.split('/').collect();
    segments.len() == 3
        && segments[0].is_empty()
        && segments[1..].iter().all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        })
}

fn valid_route(route: &str) -> bool {
    let Some((segment, parameter)) = route
        .strip_prefix('/')
        .and_then(|path| path.split_once('/'))
    else {
        return false;
    };
    let Some(parameter) = parameter
        .strip_prefix('{')
        .and_then(|name| name.strip_suffix('}'))
    else {
        return false;
    };
    !segment.is_empty()
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        && parameter
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && parameter
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn validate_methods(
    methods: &[Method],
    allow_calls: bool,
    project: bool,
) -> Result<(), &'static str> {
    let mut names = HashSet::new();
    for (index, method) in methods.iter().enumerate() {
        let arity = method.int_parameters.len();
        if (project && method.declaring_class.split('.').any(str::is_empty))
            || (!project && !method.declaring_class.is_empty())
        {
            return Err("invalid declaring class for profile");
        }
        let route = (
            &method.declaring_class,
            &method.name,
            if allow_calls { arity } else { 0 },
        );
        if method.name.is_empty() || !method.record_parameter.is_empty() || !names.insert(route) {
            return Err("missing or duplicate method name");
        }
        let mut params = HashSet::new();
        if method
            .int_parameters
            .iter()
            .any(|name| name.is_empty() || !params.insert(name))
        {
            return Err("missing or duplicate parameter name");
        }
        location(method.location.as_ref())?;
        let targets = if allow_calls { &methods[..index] } else { &[] };
        expression(method.int_result.as_ref(), arity, targets, false, 0, 0)?;
    }
    Ok(())
}

fn location(location: Option<&Location>) -> Result<(), &'static str> {
    match location {
        Some(at) if !at.path.is_empty() && at.line > 0 && at.column > 0 => Ok(()),
        _ => Err("missing or invalid source location"),
    }
}

fn expression(
    expr: Option<&Expr>,
    parameters: usize,
    targets: &[Method],
    service: bool,
    request_components: usize,
    depth: usize,
) -> Result<(), &'static str> {
    if depth > 32 {
        return Err("expression nesting exceeds 32 levels");
    }
    let expr = expr.ok_or("missing expression")?;
    location(expr.location.as_ref())?;
    match expr.value.as_ref() {
        Some(expr::Value::Literal(_)) => Ok(()),
        Some(expr::Value::ParameterIndex(index)) if (*index as usize) < parameters => Ok(()),
        Some(expr::Value::RequestComponent(index)) => {
            if (*index as usize) < request_components {
                Ok(())
            } else {
                Err("invalid request component index")
            }
        }
        Some(expr::Value::Binary(binary)) => {
            match binary::Operator::try_from(binary.operator) {
                Ok(binary::Operator::Add | binary::Operator::Subtract) => {}
                _ => return Err("unsupported binary operator"),
            }
            expression(
                binary.left.as_deref(),
                parameters,
                targets,
                service,
                request_components,
                depth + 1,
            )?;
            expression(
                binary.right.as_deref(),
                parameters,
                targets,
                service,
                request_components,
                depth + 1,
            )
        }
        Some(expr::Value::ServiceCall(call)) if service => expression(
            call.argument.as_deref(),
            parameters,
            targets,
            service,
            request_components,
            depth + 1,
        ),
        Some(expr::Value::ServiceCall(_)) => {
            Err("service call requires the injected controller context")
        }
        Some(expr::Value::StaticCall(call)) => {
            let target = call
                .method_index
                .and_then(|index| targets.get(index as usize))
                .ok_or("static call must target a preceding declaration")?;
            if call.arguments.len() != target.int_parameters.len() {
                return Err("static call argument count does not match target");
            }
            for argument in &call.arguments {
                expression(
                    Some(argument),
                    parameters,
                    targets,
                    service,
                    request_components,
                    depth + 1,
                )?;
            }
            Ok(())
        }
        _ => Err("missing expression variant or invalid parameter index"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn indexed(index: u32) -> Application {
        let at = Location {
            path: "Example.java".into(),
            line: 1,
            column: 1,
        };
        Application {
            schema_version: 1,
            java_version: 21,
            profile: "calculator-v1".into(),
            class_name: "example.Example".into(),
            location: Some(at.clone()),
            console_main: None,
            http_endpoint: None,
            service_binding: None,
            response_record: None,
            request_record: None,
            http_routes: vec![],
            dependencies: vec![],
            methods: vec![Method {
                name: "identity".into(),
                record_parameter: String::new(),
                declaring_class: String::new(),
                int_parameters: vec!["value".into()],
                int_result: Some(Expr {
                    location: Some(at.clone()),
                    value: Some(expr::Value::ParameterIndex(index)),
                }),
                location: Some(at),
            }],
        }
    }

    #[test]
    fn round_trip_and_validate() {
        let app = indexed(0);
        let decoded = Application::decode(app.encode_to_vec().as_slice()).unwrap();
        assert_eq!(app, decoded);
        assert_eq!(validate(&decoded), Ok(()));
    }

    #[test]
    fn console_requires_locations_literal_presence_and_matching_profile() {
        let mut app = indexed(0);
        app.profile = "console-v1".into();
        app.console_main = Some(ConsoleMain {
            location: app.location.clone(),
            lines: vec![PrintLine {
                location: app.location.clone(),
                text: Some(String::new()),
            }],
        });
        assert!(validate(&app).is_err());
        app.methods.clear();
        assert_eq!(validate(&app), Ok(()));
        let main = app.console_main.as_mut().unwrap();
        main.lines[0].text = None;
        assert_eq!(validate(&app), Err("missing console print literal"));
        app.console_main.as_mut().unwrap().lines[0].location = None;
        assert_eq!(validate(&app), Err("missing or invalid source location"));
    }

    #[test]
    fn validates_spring_route_shape_and_handler_parameter() {
        let mut app = indexed(0);
        app.profile = "spring-http-v1".into();
        app.methods[0].declaring_class = "example.Controller".into();
        app.dependencies.push(MavenArtifact {
            coordinate: "org.springframework.boot:spring-boot-starter-web:3.5.8".into(),
            sha256: "a".repeat(64),
            scope: "compile".into(),
        });
        app.http_endpoint = Some(HttpEndpoint {
            record_arguments: vec![],
            route: "/prices/{id}".into(),
            location: app.location.clone(),
        });
        assert_eq!(validate(&app), Ok(()));
        app.http_endpoint.as_mut().unwrap().route = "/prices/{*rest}".into();
        assert_eq!(validate(&app), Err("unsupported Spring HTTP route pattern"));
        app.http_endpoint.as_mut().unwrap().route = "/prices/{id}".into();
        app.methods[0].int_parameters.clear();
        assert_eq!(
            validate(&app),
            Err("expected one int parameter in a separate controller")
        );
    }

    fn injected_record() -> Application {
        let mut app = indexed(0);
        app.profile = "spring-di-record-v1".into();
        app.methods[0].declaring_class = "example.Controller".into();
        let mut service_method = app.methods[0].clone();
        service_method.declaring_class = "example.Service".into();
        let argument = app.methods[0].int_result.take().unwrap();
        app.dependencies.push(MavenArtifact {
            coordinate: "org.springframework.boot:spring-boot-starter-web:3.5.8".into(),
            sha256: "a".repeat(64),
            scope: "compile".into(),
        });
        app.http_endpoint = Some(HttpEndpoint {
            route: "/prices/{id}".into(),
            location: app.location.clone(),
            record_arguments: vec![Expr {
                location: app.location.clone(),
                value: Some(expr::Value::ServiceCall(Box::new(ServiceCall {
                    argument: Some(Box::new(argument)),
                }))),
            }],
        });
        app.service_binding = Some(ServiceBinding {
            field_name: "pricing".into(),
            dependency_type: "example.Pricing".into(),
            service_class: "example.Service".into(),
            method: Some(service_method),
            location: app.location.clone(),
        });
        app.response_record = Some(RecordDecl {
            qualified_name: "example.Response".into(),
            components: vec![RecordComponent {
                kind: record_component::Kind::Int as i32,
                string_constraints: vec![],
                constraints: vec![],
                name: "price".into(),
                location: app.location.clone(),
            }],
            location: app.location.clone(),
        });
        app
    }

    #[test]
    fn validates_record_binding_round_trip_and_constructor_arity() {
        let app = injected_record();
        let decoded = Application::decode(app.encode_to_vec().as_slice()).unwrap();
        assert_eq!(validate(&decoded), Ok(()));
        assert_eq!(app, decoded);
        let mut malformed = app.clone();
        malformed.service_binding.as_mut().unwrap().service_class = "example.Other".into();
        assert_eq!(
            validate(&malformed),
            Err("invalid injected service declaration")
        );
        malformed = app.clone();
        malformed
            .http_endpoint
            .as_mut()
            .unwrap()
            .record_arguments
            .clear();
        assert_eq!(
            validate(&malformed),
            Err("record constructor arity does not match its components")
        );
        malformed = app;
        let component = malformed.response_record.as_ref().unwrap().components[0].clone();
        malformed
            .response_record
            .as_mut()
            .unwrap()
            .components
            .push(component);
        let argument = malformed.http_endpoint.as_ref().unwrap().record_arguments[0].clone();
        malformed
            .http_endpoint
            .as_mut()
            .unwrap()
            .record_arguments
            .push(argument);
        assert_eq!(
            validate(&malformed),
            Err("missing or duplicate record component name")
        );
    }

    fn json_routes() -> Application {
        let mut app = injected_record();
        let endpoint = app.http_endpoint.take().unwrap();
        app.profile = "spring-json-routes-v1".into();
        let mut post = app.methods[0].clone();
        post.name = "calculate".into();
        post.int_parameters.clear();
        post.record_parameter = "request".into();
        app.methods.push(post);
        app.request_record = Some(RecordDecl {
            qualified_name: "example.Request".into(),
            location: app.location.clone(),
            components: vec![
                RecordComponent {
                    kind: record_component::Kind::Int as i32,
                    string_constraints: vec![],
                    constraints: vec![],
                    name: "id".into(),
                    location: app.location.clone(),
                },
                RecordComponent {
                    kind: record_component::Kind::Int as i32,
                    string_constraints: vec![],
                    constraints: vec![],
                    name: "subtotal".into(),
                    location: app.location.clone(),
                },
            ],
        });
        app.http_routes = vec![
            HttpRoute {
                validate_body: false,
                verb: http_route::Verb::Get as i32,
                route: endpoint.route,
                handler_index: Some(0),
                record_arguments: endpoint.record_arguments,
                location: endpoint.location,
            },
            HttpRoute {
                validate_body: false,
                verb: http_route::Verb::Post as i32,
                route: "/prices/calculate".into(),
                handler_index: Some(1),
                record_arguments: vec![Expr {
                    location: app.location.clone(),
                    value: Some(expr::Value::ServiceCall(Box::new(ServiceCall {
                        argument: Some(Box::new(Expr {
                            location: app.location.clone(),
                            value: Some(expr::Value::RequestComponent(1)),
                        })),
                    }))),
                }],
                location: app.location.clone(),
            },
        ];
        app
    }

    #[test]
    fn validates_json_route_table_and_request_context() {
        let app = json_routes();
        let decoded = Application::decode(app.encode_to_vec().as_slice()).unwrap();
        assert_eq!(app, decoded);
        assert_eq!(validate(&decoded), Ok(()));
        let mut invalid = app.clone();
        invalid.http_routes[1].handler_index = Some(99);
        assert_eq!(validate(&invalid), Err("invalid route handler index"));
        invalid = app.clone();
        invalid.http_routes[1].record_arguments[0].value = Some(expr::Value::RequestComponent(2));
        assert_eq!(validate(&invalid), Err("invalid request component index"));
        invalid = app.clone();
        invalid.http_routes[0].record_arguments[0].value = Some(expr::Value::RequestComponent(0));
        assert_eq!(validate(&invalid), Err("invalid request component index"));
        invalid = app;
        invalid.request_record = None;
        assert_eq!(
            validate(&invalid),
            Err("POST route requires a request record")
        );
    }

    #[test]
    fn rejects_duplicate_patterns_and_legacy_request_metadata() {
        let mut app = json_routes();
        let mut handler = app.methods[0].clone();
        handler.name = "other".into();
        app.methods.push(handler);
        let mut route = app.http_routes[0].clone();
        route.handler_index = Some(2);
        route.route = "/prices/{renamed}".into();
        app.http_routes.push(route);
        assert_eq!(validate(&app), Err("duplicate HTTP mapping"));
        let mut old = injected_record();
        old.request_record = app.request_record;
        assert_eq!(
            validate(&old),
            Err("route table and request record require the JSON routes profile")
        );
    }

    fn validated_routes() -> Application {
        let mut app = json_routes();
        app.profile = "spring-validation-v1".into();
        for coordinate in [
            "org.springframework.boot:spring-boot-starter-validation:3.5.8",
            "org.hibernate.validator:hibernate-validator:8.0.3.Final",
            "jakarta.validation:jakarta.validation-api:3.0.2",
        ] {
            app.dependencies.push(MavenArtifact {
                coordinate: coordinate.into(),
                sha256: "b".repeat(64),
                scope: "compile".into(),
            });
        }
        app.http_routes[1].validate_body = true;
        app.request_record.as_mut().unwrap().components[0].constraints = vec![IntConstraint {
            kind: int_constraint::Kind::Positive as i32,
            bound: None,
            location: app.location.clone(),
        }];
        app.request_record.as_mut().unwrap().components[1].constraints = vec![
            IntConstraint {
                kind: int_constraint::Kind::Min as i32,
                bound: Some(i64::MIN),
                location: app.location.clone(),
            },
            IntConstraint {
                kind: int_constraint::Kind::Max as i32,
                bound: Some(i64::MAX),
                location: app.location.clone(),
            },
        ];
        app
    }

    #[test]
    fn preserves_constraint_bounds_and_route_activation_in_round_trip() {
        let app = validated_routes();
        let decoded = Application::decode(app.encode_to_vec().as_slice()).unwrap();
        assert_eq!(app, decoded);
        assert_eq!(validate(&decoded), Ok(()));
        let mut no_valid = app;
        no_valid.http_routes[1].validate_body = false;
        assert_eq!(validate(&no_valid), Ok(()));
    }

    #[test]
    fn rejects_unsupported_constraint_metadata_and_activation() {
        let app = validated_routes();
        let mut invalid = app.clone();
        invalid.request_record.as_mut().unwrap().components[0].constraints[0].bound = Some(1);
        assert_eq!(
            validate(&invalid),
            Err("unsupported constraint kind or bound")
        );
        invalid = app.clone();
        invalid.request_record.as_mut().unwrap().components[1].constraints[0].bound = None;
        assert_eq!(
            validate(&invalid),
            Err("unsupported constraint kind or bound")
        );
        invalid = app.clone();
        invalid.request_record.as_mut().unwrap().components[0].constraints[0].kind = 99;
        assert_eq!(
            validate(&invalid),
            Err("unsupported constraint kind or bound")
        );
        invalid = app.clone();
        invalid.http_routes[0].validate_body = true;
        assert_eq!(
            validate(&invalid),
            Err("body validation requires a POST route in the validation profile")
        );
        invalid = app.clone();
        invalid.profile = "spring-json-routes-v1".into();
        assert_eq!(
            validate(&invalid),
            Err("request constraints require the validation profile")
        );
        invalid = app;
        invalid
            .dependencies
            .retain(|artifact| !artifact.coordinate.starts_with("org.hibernate.validator:"));
        assert_eq!(
            validate(&invalid),
            Err("missing pinned Jakarta validation dependency")
        );
    }

    fn string_routes() -> Application {
        let mut app = validated_routes();
        app.profile = "spring-string-dto-v1".into();
        app.request_record
            .as_mut()
            .unwrap()
            .components
            .push(RecordComponent {
                name: "name".into(),
                kind: record_component::Kind::String as i32,
                constraints: vec![],
                string_constraints: vec![
                    StringConstraint {
                        kind: string_constraint::Kind::NotBlank as i32,
                        min: None,
                        max: None,
                        location: app.location.clone(),
                    },
                    StringConstraint {
                        kind: string_constraint::Kind::Size as i32,
                        min: Some(0),
                        max: Some(2),
                        location: app.location.clone(),
                    },
                ],
                location: app.location.clone(),
            });
        app.response_record
            .as_mut()
            .unwrap()
            .components
            .push(RecordComponent {
                name: "name".into(),
                kind: record_component::Kind::String as i32,
                constraints: vec![],
                string_constraints: vec![],
                location: app.location.clone(),
            });
        app.http_routes[0].record_arguments.push(Expr {
            location: app.location.clone(),
            value: Some(expr::Value::StringLiteral(Utf16Literal {
                code_units: vec![0xd800],
            })),
        });
        app.http_routes[1].record_arguments.push(Expr {
            location: app.location.clone(),
            value: Some(expr::Value::RequestComponent(2)),
        });
        app
    }

    #[test]
    fn preserves_nullable_utf16_dto_values_and_string_constraints() {
        let app = string_routes();
        let decoded = Application::decode(app.encode_to_vec().as_slice()).unwrap();
        assert_eq!(app, decoded);
        assert_eq!(validate(&decoded), Ok(()));
        let mut nullable = app;
        nullable.http_routes[0].record_arguments[1].value = Some(expr::Value::NullLiteral(true));
        assert_eq!(validate(&nullable), Ok(()));
    }

    #[test]
    fn rejects_mismatched_dto_expression_types_and_invalid_utf16() {
        let app = string_routes();
        let mut invalid = app.clone();
        invalid.http_routes[1].record_arguments[1].value = Some(expr::Value::Literal(1));
        assert_eq!(
            validate(&invalid),
            Err("response expression type does not match record component")
        );
        invalid = app.clone();
        invalid.http_routes[1].record_arguments[0].value =
            Some(expr::Value::ServiceCall(Box::new(ServiceCall {
                argument: Some(Box::new(invalid.http_routes[1].record_arguments[1].clone())),
            })));
        assert_eq!(
            validate(&invalid),
            Err("service call requires an int argument")
        );
        invalid = app;
        invalid.http_routes[0].record_arguments[1].value =
            Some(expr::Value::StringLiteral(Utf16Literal {
                code_units: vec![0x10000],
            }));
        assert_eq!(validate(&invalid), Err("invalid UTF-16 literal code unit"));
    }

    #[test]
    fn rejects_string_constraints_on_incompatible_components() {
        let mut app = string_routes();
        app.request_record.as_mut().unwrap().components[2].string_constraints[1].min = Some(3);
        assert_eq!(validate(&app), Err("invalid String Size bounds"));
        app = string_routes();
        let constraint =
            app.request_record.as_ref().unwrap().components[2].string_constraints[0].clone();
        app.request_record.as_mut().unwrap().components[0]
            .string_constraints
            .push(constraint);
        assert_eq!(
            validate(&app),
            Err("constraint does not match its DTO component type")
        );
        app = string_routes();
        app.profile = "spring-validation-v1".into();
        assert_eq!(
            validate(&app),
            Err("String components require the String DTO profile")
        );
    }

    #[test]
    fn rejects_service_calls_outside_the_injected_controller() {
        let mut app = injected_record();
        let call = app.http_endpoint.as_ref().unwrap().record_arguments[0].clone();
        app.service_binding
            .as_mut()
            .unwrap()
            .method
            .as_mut()
            .unwrap()
            .int_result = Some(call.clone());
        assert_eq!(
            validate(&app),
            Err("service call requires the injected controller context")
        );
        let mut calculator = indexed(0);
        calculator.methods[0].int_result = Some(call);
        assert_eq!(
            validate(&calculator),
            Err("service call requires the injected controller context")
        );
    }

    #[test]
    fn validates_static_target_and_arity() {
        let mut app = indexed(0);
        app.profile = "static-int-v1".into();
        let mut caller = app.methods[0].clone();
        caller.name = "caller".into();
        let argument = caller.int_result.clone().unwrap();
        let result = caller.int_result.as_mut().unwrap();
        result.value = Some(expr::Value::StaticCall(StaticCall {
            method_index: Some(0),
            arguments: vec![argument],
        }));
        app.methods.push(caller);
        assert_eq!(validate(&app), Ok(()));
        let Some(expr::Value::StaticCall(call)) =
            &mut app.methods[1].int_result.as_mut().unwrap().value
        else {
            unreachable!();
        };
        call.arguments.clear();
        assert_eq!(
            validate(&app),
            Err("static call argument count does not match target")
        );
        app.methods.swap(0, 1);
        assert_eq!(
            validate(&app),
            Err("static call must target a preceding declaration")
        );
    }

    #[test]
    fn rejects_bad_reference_and_schema() {
        assert_eq!(
            validate(&indexed(1)),
            Err("missing expression variant or invalid parameter index")
        );
        let mut app = indexed(0);
        app.schema_version = 2;
        assert_eq!(
            validate(&app),
            Err("unsupported schema, Java version or compatibility profile")
        );
    }
}
