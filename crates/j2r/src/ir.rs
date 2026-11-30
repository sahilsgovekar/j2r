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
    let record_profile = app.profile == "spring-di-record-v1";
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
    if !app.dependencies.iter().any(|artifact| {
        artifact.coordinate == "org.springframework.boot:spring-boot-starter-web:3.5.8"
            && artifact.scope == "compile"
    }) {
        return Err("missing Spring Boot 3.5.8 web dependency");
    }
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

fn validate_di(
    app: &Application,
    handler: &Method,
    endpoint: &HttpEndpoint,
) -> Result<(), &'static str> {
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
    location(handler.location.as_ref())?;
    if service.field_name.is_empty()
        || service.dependency_type.split('.').any(str::is_empty)
        || service.service_class.split('.').any(str::is_empty)
        || method.declaring_class != service.service_class
        || method.int_parameters.len() != 1
    {
        return Err("invalid injected service declaration");
    }
    let owners = [
        &app.class_name,
        &handler.declaring_class,
        &service.service_class,
        &record.qualified_name,
    ];
    if owners
        .iter()
        .any(|owner| owner.split('.').any(str::is_empty))
        || owners.iter().collect::<HashSet<_>>().len() != owners.len()
        || handler.name.is_empty()
        || handler.int_parameters[0].is_empty()
        || handler.int_result.is_some()
    {
        return Err("invalid controller or response record declaration");
    }
    validate_methods(std::slice::from_ref(method), false, true)?;
    if record.components.is_empty() || record.components.len() != endpoint.record_arguments.len() {
        return Err("record constructor arity does not match its components");
    }
    let mut names = HashSet::new();
    for component in &record.components {
        location(component.location.as_ref())?;
        if component.name.is_empty() || !names.insert(&component.name) {
            return Err("missing or duplicate record component name");
        }
    }
    for argument in &endpoint.record_arguments {
        expression(Some(argument), 1, &[], true, 0)?;
    }
    Ok(())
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
        if method.name.is_empty() || !names.insert(route) {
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
        expression(method.int_result.as_ref(), arity, targets, false, 0)?;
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
                depth + 1,
            )?;
            expression(
                binary.right.as_deref(),
                parameters,
                targets,
                service,
                depth + 1,
            )
        }
        Some(expr::Value::ServiceCall(call)) if service => expression(
            call.argument.as_deref(),
            parameters,
            targets,
            service,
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
                expression(Some(argument), parameters, targets, service, depth + 1)?;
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
            dependencies: vec![],
            methods: vec![Method {
                name: "identity".into(),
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
