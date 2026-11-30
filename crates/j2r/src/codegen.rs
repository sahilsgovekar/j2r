use crate::ir::{
    Application, Expr, binary::Operator, expr::Value, http_route::Verb, int_constraint::Kind,
};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};

pub fn emit(app: &Application) -> TokenStream {
    if app.service_binding.is_some() {
        return emit_injected_http(app);
    }
    if let Some(endpoint) = &app.http_endpoint {
        let route = &endpoint.route;
        let handler = expression(app.methods[0].int_result.as_ref().unwrap());
        return quote! {
            #[tokio::main]
            async fn main() -> std::io::Result<()> {
                j2r_native::serve(#route, |arg_0: i32| serde_json::Value::from(#handler)).await
            }
        };
    }
    if let Some(main) = &app.console_main {
        let lines = main.lines.iter().map(|line| line.text.as_ref().unwrap());
        return quote! {
            fn main() {
                #(println!("{}", #lines);)*
            }
        };
    }
    let mut methods = Vec::new();
    let mut routes = Vec::new();
    for (index, method) in app.methods.iter().enumerate() {
        let name = if method.declaring_class.is_empty() {
            method.name.clone()
        } else {
            format!("{}.{}", method.declaring_class, method.name)
        };
        let function = format_ident!("method_{index}");
        let arity = method.int_parameters.len();
        let params: Vec<_> = (0..arity)
            .map(|index| format_ident!("arg_{index}"))
            .collect();
        let indices = 0..arity;
        let result = expression(method.int_result.as_ref().unwrap());
        methods.push(quote! {
            fn #function(#(#params: i32),*) -> i32 { #result }
        });
        routes.push(quote! {
            #name if values.len() == #arity => Ok(#function(#(values[#indices]),*)),
        });
    }
    quote! {
        #(#methods)*

        fn run() -> Result<i32, String> {
            let mut args = std::env::args().skip(1);
            let method = args.next().ok_or("expected a Java method name")?;
            let values = args.map(|arg| {
                arg.parse::<i32>().map_err(|_| format!("invalid int: {arg}"))
            }).collect::<Result<Vec<_>, _>>()?;
            match method.as_str() {
                #(#routes)*
                _ => Err("unknown method or wrong argument count".to_owned()),
            }
        }

        fn main() -> std::process::ExitCode {
            match run() {
                Ok(value) => {
                    println!("{value}");
                    std::process::ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("{error}");
                    std::process::ExitCode::FAILURE
                }
            }
        }
    }
}

fn emit_injected_http(app: &Application) -> TokenStream {
    let service = app.service_binding.as_ref().unwrap();
    let service_result = expression(
        service
            .method
            .as_ref()
            .unwrap()
            .int_result
            .as_ref()
            .unwrap(),
    );
    let record = app.response_record.as_ref().unwrap();
    let fields: Vec<_> = (0..record.components.len())
        .map(|index| format_ident!("field_{index}"))
        .collect();
    let names = record.components.iter().map(|component| &component.name);
    let mut handlers = Vec::new();
    let mut get_routes = Vec::new();
    let mut post_routes = Vec::new();

    let startup = if let Some(endpoint) = &app.http_endpoint {
        let route = &endpoint.route;
        let values = endpoint.record_arguments.iter().map(expression);
        handlers.push(quote! {
            fn handle_0(&self, arg_0: i32) -> ResponseRecord {
                ResponseRecord { #(#fields: #values),* }
            }
        });
        quote! { j2r_native::serve(#route, move |arg_0: i32| controller.handle_0(arg_0).into()).await }
    } else {
        for route in &app.http_routes {
            let function = format_ident!("handle_{}", route.handler_index.unwrap());
            let path = &route.route;
            let values = route.record_arguments.iter().map(expression);
            match Verb::try_from(route.verb).unwrap() {
                Verb::Get => {
                    handlers.push(quote! {
                        fn #function(&self, arg_0: i32) -> ResponseRecord {
                            ResponseRecord { #(#fields: #values),* }
                        }
                    });
                    get_routes.push(quote! {
                        .route(#path, j2r_native::get_route(move |arg_0: i32| controller.#function(arg_0).into()))
                    });
                }
                Verb::Post => {
                    let components = app
                        .request_record
                        .as_ref()
                        .unwrap()
                        .components
                        .iter()
                        .map(|field| &field.name);
                    handlers.push(quote! {
                        fn #function(&self, input: Vec<i32>) -> ResponseRecord {
                            ResponseRecord { #(#fields: #values),* }
                        }
                    });
                    let evaluate =
                        quote! { move |input: Vec<i32>| controller.#function(input).into() };
                    let native_route = if route.validate_body {
                        let validate = validation_predicate(app.request_record.as_ref().unwrap());
                        quote! { j2r_native::validated_post_route(&[#(#components),*], #validate, #evaluate) }
                    } else {
                        quote! { j2r_native::post_route(&[#(#components),*], #evaluate) }
                    };
                    post_routes.push(quote! { .route(#path, #native_route) });
                }
                Verb::Unspecified => unreachable!("validated HTTP verb"),
            }
        }
        quote! {
            let get_routes = axum::Router::new() #(#get_routes)*;
            let post_routes = axum::Router::new() #(#post_routes)*;
            j2r_native::serve_routes(get_routes, post_routes).await
        }
    };

    quote! {
        #[derive(Clone, Copy)]
        struct Service;

        impl Service {
            fn evaluate(&self, arg_0: i32) -> i32 { #service_result }
        }

        struct ResponseRecord { #(#fields: i32),* }

        impl From<ResponseRecord> for serde_json::Value {
            fn from(record: ResponseRecord) -> Self {
                let mut object = serde_json::Map::new();
                #(object.insert(#names.to_owned(), serde_json::Value::from(record.#fields));)*
                serde_json::Value::Object(object)
            }
        }

        #[derive(Clone, Copy)]
        struct Controller { service: Service }

        impl Controller { #(#handlers)* }

        #[tokio::main]
        async fn main() -> std::io::Result<()> {
            let service = Service;
            let controller = Controller { service };
            #startup
        }
    }
}

fn validation_predicate(record: &crate::ir::RecordDecl) -> TokenStream {
    let mut checks = Vec::new();
    for (index, component) in record.components.iter().enumerate() {
        for constraint in &component.constraints {
            let value = quote! { i64::from(input[#index]) };
            let check = match Kind::try_from(constraint.kind).unwrap() {
                Kind::Min => {
                    let bound = constraint.bound.unwrap();
                    quote! { #value >= #bound }
                }
                Kind::Max => {
                    let bound = constraint.bound.unwrap();
                    quote! { #value <= #bound }
                }
                Kind::Positive => quote! { #value > 0 },
                Kind::Unspecified => unreachable!("validated constraint kind"),
            };
            checks.push(check);
        }
    }
    quote! { |input: &[i32]| true #(&& (#checks))* }
}

fn expression(expr: &Expr) -> TokenStream {
    match expr.value.as_ref().unwrap() {
        Value::Literal(value) => quote! { #value },
        Value::ParameterIndex(index) => {
            let arg = format_ident!("arg_{index}");
            quote! { #arg }
        }
        Value::RequestComponent(index) => {
            let index = *index as usize;
            quote! { input[#index] }
        }
        Value::ServiceCall(call) => {
            let argument = expression(call.argument.as_ref().unwrap());
            quote! { self.service.evaluate(#argument) }
        }
        Value::StaticCall(call) => {
            let target = format_ident!("method_{}", call.method_index.unwrap());
            let arguments = call.arguments.iter().map(expression);
            quote! { #target(#(#arguments),*) }
        }
        Value::Binary(binary) => {
            let lhs = expression(binary.left.as_ref().unwrap());
            let rhs = expression(binary.right.as_ref().unwrap());
            match Operator::try_from(binary.operator).unwrap() {
                Operator::Add => quote! { (#lhs).wrapping_add(#rhs) },
                Operator::Subtract => quote! { (#lhs).wrapping_sub(#rhs) },
                Operator::Unspecified => unreachable!("validated operator"),
            }
        }
    }
}
