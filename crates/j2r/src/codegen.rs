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
    let typed = app.profile == "spring-string-dto-v1";
    let field_types: Vec<_> = record
        .components
        .iter()
        .map(|component| {
            if component.kind == crate::ir::record_component::Kind::String as i32 {
                quote! { Option<j2r_native::dto::JavaString> }
            } else {
                quote! { i32 }
            }
        })
        .collect();
    let fields: Vec<_> = (0..record.components.len())
        .map(|index| format_ident!("field_{index}"))
        .collect();
    let names = record.components.iter().map(|component| &component.name);
    let serialization = if typed {
        let count = fields.len();
        quote! {
            impl serde::Serialize for ResponseRecord {
                fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                    use serde::ser::SerializeStruct;
                    let mut record = serializer.serialize_struct("ResponseRecord", #count)?;
                    #(record.serialize_field(#names, &self.#fields)?;)*
                    record.end()
                }
            }
        }
    } else {
        quote! {
            impl From<ResponseRecord> for serde_json::Value {
                fn from(record: ResponseRecord) -> Self {
                    let mut object = serde_json::Map::new();
                    #(object.insert(#names.to_owned(), serde_json::Value::from(record.#fields));)*
                    serde_json::Value::Object(object)
                }
            }
        }
    };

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
            let request = if typed && route.verb == Verb::Post as i32 {
                app.request_record.as_ref()
            } else {
                None
            };
            let values = route
                .record_arguments
                .iter()
                .map(|argument| emit_expression(argument, request));
            match Verb::try_from(route.verb).unwrap() {
                Verb::Get => {
                    handlers.push(quote! {
                        fn #function(&self, arg_0: i32) -> ResponseRecord {
                            ResponseRecord { #(#fields: #values),* }
                        }
                    });
                    let evaluate = if typed {
                        quote! { controller.#function(arg_0) }
                    } else {
                        quote! { serde_json::Value::from(controller.#function(arg_0)) }
                    };
                    get_routes.push(quote! {
                        .route(#path, j2r_native::get_route(move |arg_0: i32| #evaluate))
                    });
                }
                Verb::Post => {
                    let request_record = app.request_record.as_ref().unwrap();
                    let input_type = if typed {
                        quote! { Vec<j2r_native::dto::Value> }
                    } else {
                        quote! { Vec<i32> }
                    };
                    handlers.push(quote! {
                        fn #function(&self, input: #input_type) -> ResponseRecord {
                            ResponseRecord { #(#fields: #values),* }
                        }
                    });
                    let native_route = if typed {
                        let descriptors = request_record.components.iter().map(|component| {
                            let name = &component.name;
                            let kind = if component.kind
                                == crate::ir::record_component::Kind::String as i32
                            {
                                quote! { j2r_native::dto::FieldKind::String }
                            } else {
                                quote! { j2r_native::dto::FieldKind::Int }
                            };
                            quote! { j2r_native::dto::Field { name: #name, kind: #kind } }
                        });
                        let validate = if route.validate_body {
                            validation_predicate(request_record, true)
                        } else {
                            quote! { |_: &[j2r_native::dto::Value]| true }
                        };
                        quote! {
                            j2r_native::typed_post_route(&[#(#descriptors),*], #validate,
                                move |input: #input_type| controller.#function(input))
                        }
                    } else {
                        let components = request_record.components.iter().map(|field| &field.name);
                        let evaluate =
                            quote! { move |input: Vec<i32>| controller.#function(input).into() };
                        if route.validate_body {
                            let validate = validation_predicate(request_record, false);
                            quote! { j2r_native::validated_post_route(&[#(#components),*], #validate, #evaluate) }
                        } else {
                            quote! { j2r_native::post_route(&[#(#components),*], #evaluate) }
                        }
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

        struct ResponseRecord { #(#fields: #field_types),* }

        #serialization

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

fn validation_predicate(record: &crate::ir::RecordDecl, typed: bool) -> TokenStream {
    let mut checks = Vec::new();
    for (index, component) in record.components.iter().enumerate() {
        for constraint in &component.constraints {
            let field = if typed {
                quote! { input[#index].as_int() }
            } else {
                quote! { input[#index] }
            };
            let value = quote! { i64::from(#field) };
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
        for constraint in &component.string_constraints {
            let value = quote! { input[#index].as_string().as_ref() };
            let check = match crate::ir::string_constraint::Kind::try_from(constraint.kind).unwrap()
            {
                crate::ir::string_constraint::Kind::NotBlank => {
                    quote! { #value.is_some_and(j2r_native::dto::JavaString::not_blank) }
                }
                crate::ir::string_constraint::Kind::Size => {
                    let min = constraint.min.unwrap();
                    let max = constraint.max.unwrap();
                    quote! { #value.is_none_or(|value| value.size_between(#min, #max)) }
                }
                _ => unreachable!("validated String constraint"),
            };
            checks.push(check);
        }
    }
    let element = if typed {
        quote! { j2r_native::dto::Value }
    } else {
        quote! { i32 }
    };
    quote! { |input: &[#element]| true #(&& (#checks))* }
}

fn expression(expr: &Expr) -> TokenStream {
    emit_expression(expr, None)
}

fn emit_expression(expr: &Expr, request: Option<&crate::ir::RecordDecl>) -> TokenStream {
    match expr.value.as_ref().unwrap() {
        Value::Literal(value) => quote! { #value },
        Value::ParameterIndex(index) => {
            let arg = format_ident!("arg_{index}");
            quote! { #arg }
        }
        Value::RequestComponent(index) => {
            let index = *index as usize;
            match request {
                Some(record)
                    if record.components[index].kind
                        == crate::ir::record_component::Kind::String as i32 =>
                {
                    quote! { input[#index].as_string().clone() }
                }
                Some(_) => quote! { input[#index].as_int() },
                None => quote! { input[#index] },
            }
        }
        Value::StringLiteral(literal) => {
            let units = literal.code_units.iter().map(|unit| *unit as u16);
            quote! { Some(j2r_native::dto::JavaString::from_units(vec![#(#units),*])) }
        }
        Value::NullLiteral(true) => quote! { None::<j2r_native::dto::JavaString> },
        Value::NullLiteral(false) => unreachable!("validated null literal"),
        Value::ServiceCall(call) => {
            let argument = emit_expression(call.argument.as_ref().unwrap(), request);
            quote! { self.service.evaluate(#argument) }
        }
        Value::StaticCall(call) => {
            let target = format_ident!("method_{}", call.method_index.unwrap());
            let arguments = call
                .arguments
                .iter()
                .map(|argument| emit_expression(argument, request));
            quote! { #target(#(#arguments),*) }
        }
        Value::Binary(binary) => {
            let lhs = emit_expression(binary.left.as_ref().unwrap(), request);
            let rhs = emit_expression(binary.right.as_ref().unwrap(), request);
            match Operator::try_from(binary.operator).unwrap() {
                Operator::Add => quote! { (#lhs).wrapping_add(#rhs) },
                Operator::Subtract => quote! { (#lhs).wrapping_sub(#rhs) },
                Operator::Unspecified => unreachable!("validated operator"),
            }
        }
    }
}
