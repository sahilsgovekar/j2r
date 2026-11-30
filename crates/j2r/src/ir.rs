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
    let spring = app.profile == "spring-http-v1";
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
        ("spring-http-v1", None) => validate_http(app),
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
    validate_methods(&app.methods, false, true)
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
        expression(method.int_result.as_ref(), arity, targets, 0)?;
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
            expression(binary.left.as_deref(), parameters, targets, depth + 1)?;
            expression(binary.right.as_deref(), parameters, targets, depth + 1)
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
                expression(Some(argument), parameters, targets, depth + 1)?;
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
