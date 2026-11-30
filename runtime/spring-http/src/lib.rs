use axum::{
    Json, Router,
    extract::{OriginalUri, Path, rejection::PathRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::json;
use time::{OffsetDateTime, macros::format_description};

pub async fn serve(
    route: &str,
    evaluate: impl Fn(i32) -> serde_json::Value + Copy + Send + Sync + 'static,
) -> std::io::Result<()> {
    let app =
        Router::new()
            .route(
                route,
                get(
                    move |OriginalUri(uri): OriginalUri,
                          path: Result<Path<String>, PathRejection>| async move {
                        match path.ok().and_then(|Path(value)| parse_path_int(&value)) {
                            Some(value) => Json(evaluate(value)).into_response(),
                            None => error(StatusCode::BAD_REQUEST, uri.path()),
                        }
                    },
                ),
            )
            .fallback(|OriginalUri(uri): OriginalUri| async move {
                error(StatusCode::NOT_FOUND, uri.path())
            });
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
}
