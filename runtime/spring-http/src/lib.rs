pub mod dto;
mod request;

use axum::{
    Json, Router,
    extract::{OriginalUri, Path, Request, rejection::PathRejection},
    http::{Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{MethodRouter, get, post},
};
use serde_json::json;
use time::{OffsetDateTime, macros::format_description};
use tower::ServiceExt;

pub async fn serve(
    route: &str,
    evaluate: impl Fn(i32) -> serde_json::Value + Copy + Send + Sync + 'static,
) -> std::io::Result<()> {
    serve_app(with_errors(Router::new().route(route, get_route(evaluate)))).await
}

pub fn get_route<R: serde::Serialize + Send + 'static>(
    evaluate: impl Fn(i32) -> R + Copy + Send + Sync + 'static,
) -> MethodRouter {
    get(
        move |OriginalUri(uri): OriginalUri, path: Result<Path<String>, PathRejection>| async move {
            match path.ok().and_then(|Path(value)| parse_path_int(&value)) {
                Some(value) => Json(evaluate(value)).into_response(),
                None => error(StatusCode::BAD_REQUEST, uri.path()),
            }
        },
    )
}

pub fn post_route(
    components: &'static [&'static str],
    evaluate: impl Fn(Vec<i32>) -> serde_json::Value + Copy + Send + Sync + 'static,
) -> MethodRouter {
    validated_post_route(components, |_| true, evaluate)
}

pub fn validated_post_route(
    components: &'static [&'static str],
    validate: impl Fn(&[i32]) -> bool + Copy + Send + Sync + 'static,
    evaluate: impl Fn(Vec<i32>) -> serde_json::Value + Copy + Send + Sync + 'static,
) -> MethodRouter {
    json_post_route(
        move |bytes| request::decode(bytes, components),
        move |values: &Vec<i32>| validate(values),
        evaluate,
    )
}

pub fn typed_post_route<R: serde::Serialize + Send + 'static>(
    fields: &'static [dto::Field],
    validate: impl Fn(&[dto::Value]) -> bool + Copy + Send + Sync + 'static,
    evaluate: impl Fn(Vec<dto::Value>) -> R + Copy + Send + Sync + 'static,
) -> MethodRouter {
    json_post_route(
        move |bytes| dto::decode(bytes, fields),
        move |values: &Vec<dto::Value>| validate(values),
        evaluate,
    )
}

fn json_post_route<I: Send + 'static, R: serde::Serialize + Send + 'static>(
    decode: impl Fn(&[u8]) -> Result<I, serde_json::Error> + Copy + Send + Sync + 'static,
    validate: impl Fn(&I) -> bool + Copy + Send + Sync + 'static,
    evaluate: impl Fn(I) -> R + Copy + Send + Sync + 'static,
) -> MethodRouter {
    post(move |request: Request| async move {
        let path = request.uri().path().to_owned();
        let content_type = request
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok());
        let media_type = content_type
            .and_then(|value| value.split(';').next())
            .unwrap_or("")
            .trim();
        if !media_type.eq_ignore_ascii_case("application/json") {
            return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, &path);
        }
        let bytes = match axum::body::to_bytes(request.into_body(), usize::MAX).await {
            Ok(bytes) => bytes,
            Err(_) => return error(StatusCode::BAD_REQUEST, &path),
        };
        match decode(&bytes) {
            Ok(values) if validate(&values) => Json(evaluate(values)).into_response(),
            _ => error(StatusCode::BAD_REQUEST, &path),
        }
    })
}

pub async fn serve_routes(get_routes: Router, post_routes: Router) -> std::io::Result<()> {
    // Spring chooses the verb before comparing mapping specificity.
    let combined = with_errors(get_routes.clone().merge(post_routes.clone()));
    let get_routes = get_routes.fallback_service(combined.clone());
    let post_routes = post_routes.fallback_service(combined.clone());
    let app = Router::new().fallback(move |request: Request| {
        let selected = match *request.method() {
            Method::GET | Method::HEAD => get_routes.clone(),
            Method::POST => post_routes.clone(),
            _ => combined.clone(),
        };
        async move {
            let Ok(response) = selected.oneshot(request).await;
            response
        }
    });
    serve_app(app).await
}

fn with_errors(app: Router) -> Router {
    app.fallback(
        |OriginalUri(uri): OriginalUri| async move { error(StatusCode::NOT_FOUND, uri.path()) },
    )
    .method_not_allowed_fallback(|OriginalUri(uri): OriginalUri| async move {
        error(StatusCode::METHOD_NOT_ALLOWED, uri.path())
    })
}

async fn serve_app(app: Router) -> std::io::Result<()> {
    let address = std::env::var("J2R_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_owned());
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("Listening on {}", listener.local_addr()?);
    axum::serve(listener, app).await
}

fn error(status: StatusCode, path: &str) -> Response {
    let timestamp = OffsetDateTime::now_utc()
        .format(format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]+00:00"
        ))
        .expect("formatting a UTC timestamp");
    (
        status,
        Json(json!({
            "timestamp": timestamp,
            "status": status.as_u16(),
            "error": status.canonical_reason(),
            "path": path,
        })),
    )
        .into_response()
}

fn parse_path_int(value: &str) -> Option<i32> {
    let value: String = value
        .chars()
        .filter(|c| {
            !matches!(c, '\u{09}'..='\u{0d}' | '\u{1c}'..='\u{20}' | '\u{1680}'
                | '\u{2000}'..='\u{2006}' | '\u{2008}'..='\u{200a}' | '\u{2028}'
                | '\u{2029}' | '\u{205f}' | '\u{3000}')
        })
        .collect();
    let unsigned = value.strip_prefix('-').unwrap_or(&value);
    if let Some(hex) = unsigned
        .strip_prefix("0x")
        .or_else(|| unsigned.strip_prefix("0X"))
        .or_else(|| unsigned.strip_prefix('#'))
    {
        if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let magnitude = i64::from_str_radix(hex, 16).ok()?;
        let signed = if value.starts_with('-') {
            -magnitude
        } else {
            magnitude
        };
        return i32::try_from(signed).ok();
    }
    value.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::parse_path_int;

    #[test]
    fn parses_signed_decimal_whitespace_hex_and_bounds() {
        for (input, expected) in [
            ("+7", Some(7)),
            ("1 2", Some(12)),
            ("011", Some(11)),
            ("-0x80000000", Some(i32::MIN)),
            ("#10", Some(16)),
            ("0x-1", None),
            ("+0x10", None),
            ("2147483648", None),
            ("-2147483649", None),
        ] {
            assert_eq!(parse_path_int(input), expected, "{input}");
        }
    }
    #[tokio::test]
    async fn validates_decoded_values_before_invoking_the_controller() {
        use axum::{
            Router,
            body::{Body, to_bytes},
            http::{Request, StatusCode},
        };
        use tower::ServiceExt;

        let reject = Router::new().route(
            "/check",
            super::validated_post_route(
                &["id"],
                |values| values[0] > 0,
                |_| panic!("invalid input reached the controller"),
            ),
        );
        let response = reject
            .oneshot(
                Request::post("/check")
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap()["status"],
            400
        );

        let accept = Router::new().route(
            "/check",
            super::validated_post_route(
                &["id"],
                |values| values[0] == 1,
                |values| serde_json::json!({"id": values[0]}),
            ),
        );
        let response = accept
            .oneshot(
                Request::post("/check")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"id":1.9}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({"id":1})
        );
    }
}
