//! `#[action]` — one declaration per htmx endpoint.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote, quote_spanned};
use syn::ext::IdentExt;
use syn::punctuated::Punctuated;
use syn::{Attribute, Error, Fields, GenericArgument, ItemStruct, Meta, PathArguments, Type};
use syn::{LitStr, Token, parse_quote};

/// One declaration per htmx endpoint: a struct that names its route type and
/// lists the fields the request carries.
pub fn expand(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut action_struct = match syn::parse2::<ItemStruct>(item) {
        Ok(action_struct) => {
            if !action_struct.generics.params.is_empty() {
                let err = Error::new_spanned(
                    &action_struct.generics,
                    "`#[action]` does not support generic structs",
                )
                .to_compile_error();
                return quote! { #err #action_struct };
            }

            action_struct
        }
        Err(err) => {
            let err = Error::new(err.span(), "`#[action]` expects a struct with named fields")
                .to_compile_error();
            return quote! { #err };
        }
    };

    let path = match syn::parse2::<LitStr>(attr) {
        Ok(path) => path,
        Err(err) => {
            let err = Error::new(
                err.span(),
                r#"`#[action]` expects a path literal, e.g. `#[action("/feedback")]`"#,
            )
            .to_compile_error();
            return quote! { #err #action_struct };
        }
    };

    if let Some(err) = serde_rename(&action_struct.attrs, "rename_all") {
        return err.to_compile_error();
    }

    let action_ident = action_struct.ident.clone();
    let vis = &action_struct.vis;

    // structs
    let span = action_ident.span();
    let action_path_ident = format_ident!("{}Path", action_ident, span = span);
    let action_builder_ident = format_ident!("{}Action", action_ident, span = span);
    let action_fields_ident = format_ident!("{}Fields", action_ident, span = span);

    // field_name: "field_name"
    let mut action_field_idents = Vec::new();
    let mut action_field_keys = Vec::new();

    // ::ilek::agent::Field { .. } for Name::skill()
    #[cfg(feature = "agent")]
    let mut action_skill_fields = Vec::new();

    // fn field_name(val: FieldType) {}
    let mut action_setters = Vec::new();

    // #[cursor] field_name: Option<T> -> impl PagedAction
    let mut paged_action = None;

    let Fields::Named(ref mut action_fields) = action_struct.fields else {
        let err = Error::new(
            action_ident.span(),
            "`#[action]` expects a struct with named fields",
        )
        .to_compile_error();
        return quote! { #err #action_struct };
    };

    for field in action_fields.named.iter_mut() {
        if let Some(err) = serde_rename(&field.attrs, "rename") {
            return err.to_compile_error();
        }

        let is_cursor = field.attrs.iter().any(|a| a.path().is_ident("cursor"));
        field.attrs.retain(|a| !a.path().is_ident("cursor"));

        let field_name = &field.ident;
        let field_type = &field.ty;

        let Some(field_name) = field_name else {
            continue;
        };

        let key = LitStr::new(&field_name.unraw().to_string(), field_name.span());

        action_field_idents.push(field_name.clone());
        action_field_keys.push(key.clone());

        // Option<Vec<T>> -> T, optional, repeated
        #[cfg(feature = "agent")]
        {
            let mut inner = field_type;
            let mut optional = serde_meta(&field.attrs, "default").is_some();
            let mut repeated = false;

            while let Type::Path(type_path) = inner
                && let Some(seg) = type_path.path.segments.last()
                && (seg.ident == "Option" || seg.ident == "Vec")
                && let PathArguments::AngleBracketed(ref args) = seg.arguments
                && args.args.len() == 1
                && let Some(GenericArgument::Type(arg_type)) = args.args.first()
            {
                if seg.ident == "Option" {
                    optional = true;
                } else {
                    repeated = true;
                }
                inner = arg_type;
            }

            let ty = if is_cursor {
                String::from("cursor")
            } else {
                inner.to_token_stream().to_string().replace(' ', "")
            };
            let ty = LitStr::new(&ty, field_name.span());

            action_skill_fields.push(quote! {
                ::ilek::agent::Field {
                    name: #key,
                    ty: #ty,
                    values: {
                        #[allow(unused_imports)]
                        use ::ilek::agent::{NoValues as _, Values as _};
                        (&::ilek::agent::Probe::<#inner>::new()).values()
                    },
                    optional: #optional,
                    repeated: #repeated,
                }
            });
        }

        // (val: #field_type, kv(key, #val_expr), Option<T> -> T)
        // TODO: Recognize only unqualified or canonical standard-library `String` /
        // `Option<T>` paths (with exactly one type argument for `Option`); matching
        // only the final segment also catches qualified user-defined types.
        let (field_type, val_expr, option_arg) = match field_type {
            // String -> impl Into<String>
            Type::Path(type_path)
                if type_path
                    .path
                    .segments
                    .last()
                    .is_some_and(|seg| seg.ident == "String" && seg.arguments.is_empty()) =>
            {
                (
                    quote! { impl ::std::convert::Into<::std::string::String> },
                    quote! { ::ilek::__private::serde_json::Value::String(::std::convert::Into::into(val)) },
                    None,
                )
            }
            // Option<T> -> T
            Type::Path(type_path)
                if let Some(seg) = type_path.path.segments.last()
                    && seg.ident == "Option"
                    && let PathArguments::AngleBracketed(ref args) = seg.arguments
                    && let Some(GenericArgument::Type(arg_type)) = args.args.first() =>
            {
                match arg_type {
                    // Option<String> -> impl Into<String>
                    Type::Path(type_path)
                        if type_path.path.segments.last().is_some_and(|seg| {
                            seg.ident == "String" && seg.arguments.is_empty()
                        }) =>
                    {
                        (
                            quote! { impl ::std::convert::Into<::std::string::String> },
                            quote! { ::ilek::__private::serde_json::Value::String(::std::convert::Into::into(val)) },
                            Some(arg_type),
                        )
                    }
                    _ => (
                        arg_type.to_token_stream(),
                        quote! { ::ilek::__private::serde_json::to_value(val).unwrap_or(::ilek::__private::serde_json::Value::Null) },
                        Some(arg_type),
                    ),
                }
            }
            _ => (
                field_type.to_token_stream(),
                quote! { ::ilek::__private::serde_json::to_value(val).unwrap_or(::ilek::__private::serde_json::Value::Null) },
                None,
            ),
        };

        let setter = quote_spanned! { field_name.span() =>
            #[allow(unused)]
            #vis fn #field_name(mut self, val: #field_type) -> Self {
                self.0 = self.0.val(#key, #val_expr);
                self
            }
        };

        action_setters.push(setter);

        // Option<T> -> also fn maybe_field_name(val: Option<T>) {}
        if option_arg.is_some() {
            let maybe_name = format_ident!("maybe_{}", field_name, span = field_name.span());
            let maybe_doc = format!(
                "Sets `{}` when `Some`. `None` is a no-op and won't clear an earlier `.{0}(..)`, so don't chain both.",
                key.value()
            );
            let maybe_setter = quote_spanned! { field_name.span() =>
                #[doc = #maybe_doc]
                #[allow(unused)]
                #vis fn #maybe_name(self, val: ::std::option::Option<#field_type>) -> Self {
                    match val {
                        ::std::option::Option::Some(val) => self.#field_name(val),
                        ::std::option::Option::None => self,
                    }
                }
            };

            action_setters.push(maybe_setter);
        }

        if is_cursor {
            let Some(option_arg) = option_arg else {
                return Error::new_spanned(&field.ty, "`#[cursor]` expects an `Option<_>` field")
                    .to_compile_error();
            };

            if paged_action.is_some() {
                return Error::new(
                    field_name.span(),
                    "`#[action]` expects at most one `#[cursor]` field",
                )
                .to_compile_error();
            }

            paged_action = Some(quote_spanned! { field_name.span() =>
                impl ::ilek::PagedAction for #action_ident {
                    type Cursor = #option_arg;

                    #[allow(clippy::clone_on_copy)]
                    fn cursor(&self) -> ::std::option::Option<Self::Cursor> {
                        ::std::clone::Clone::clone(&self.#field_name)
                    }

                    fn next(&self, val: Self::Cursor) -> ::ilek::HxAction {
                        Self::action().hx().vals(self).val(#key, #val_expr)
                    }
                }
            });
        }
    }

    // The first doc line says what the action returns; a `/** */` comment is one attribute.
    #[cfg(feature = "agent")]
    let returns = action_struct
        .attrs
        .iter()
        .find_map(|attr| match &attr.meta {
            Meta::NameValue(syn::MetaNameValue {
                path,
                value:
                    syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(doc),
                        ..
                    }),
                ..
            }) if path.is_ident("doc") => doc
                .value()
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .map(str::to_owned),
            _ => None,
        })
        .map_or_else(
            || quote! { ::std::option::Option::None },
            |doc| quote! { ::std::option::Option::Some(#doc) },
        );

    // `::ilek::agent` exists only with the feature.
    #[cfg(feature = "agent")]
    let skill = quote! {
        /// Returns this action's route and form fields for `ilek::skill!`.
        pub fn skill() -> ::ilek::agent::Action {
            ::ilek::agent::Action {
                base: ::ilek::base_path!(),
                path: <#action_path_ident as ::axum_extra::routing::TypedPath>::PATH,
                fields: ::std::vec![#(#action_skill_fields,)*],
                returns: #returns,
            }
        }
    };
    #[cfg(not(feature = "agent"))]
    let skill = TokenStream::new();

    let doc = format!("Route: `POST {}`", path.value());
    let builder_doc = format!(
        "`hx-action` attribute for [`{0}`]. Setters fill `hx-vals`; `.hx()` continues with htmx options.",
        action_ident
    );
    if action_struct.attrs.iter().any(|a| a.path().is_ident("doc")) {
        action_struct.attrs.push(parse_quote! {#[doc = ""]});
    }
    action_struct.attrs.push(parse_quote! {#[doc = #doc]});

    quote! {
        #[derive(
            ::ilek::__private::serde::Deserialize,
            ::ilek::__private::serde::Serialize,
            ::axum::extract::FromRequest,
        )]
        #[serde(crate = "::ilek::__private::serde")]
        #[from_request(via(::ilek::__private::ActionForm))]
        #action_struct

        #[derive(::ilek::__private::serde::Deserialize, ::axum_extra::routing::TypedPath)]
        #[serde(crate = "::ilek::__private::serde")]
        #[typed_path(#path)]
        #vis struct #action_path_ident;

        // TypedPath's glue

        impl ::axum_extra::routing::TypedPath for #action_ident {
            const PATH: &'static str =  <#action_path_ident as ::axum_extra::routing::TypedPath>::PATH;
        }

        impl ::ilek::Action for #action_ident {
            const BASE_PATH: &'static str = ::ilek::base_path!();
        }

        impl ::std::fmt::Display for #action_ident {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                ::std::fmt::Display::fmt(&#action_path_ident, f)
            }
        }

        #[doc = #builder_doc]
        #vis struct #action_builder_ident(::ilek::HxAction);

        impl #action_builder_ident {
            #(#action_setters)*

            /// Continues with htmx options: `trigger`, `target`, `swap`, `sync`.
            #vis fn hx(self) -> ::ilek::HxAction {
                self.0
            }
        }

        impl ::std::convert::From<#action_builder_ident> for ::ilek::HxAction {
            fn from(action: #action_builder_ident) -> Self {
                action.0
            }
        }

        impl ::ilek::maud::Render for #action_builder_ident {
            fn render_to(&self, buffer: &mut ::std::string::String) {
                ::ilek::maud::Render::render_to(&self.0, buffer)
            }
        }

        #vis struct #action_fields_ident {
            #(pub #action_field_idents: &'static str,)*
        }

        impl #action_ident {
            pub const FIELD: #action_fields_ident = #action_fields_ident {
                #(#action_field_idents: #action_field_keys,)*
            };

            /// Starts an `hx-action=(...)` value for this route.
            pub fn action() -> #action_builder_ident {
                #action_builder_ident(
                    ::ilek::HxAction::new(
                        <#action_path_ident as ::axum_extra::routing::TypedPath>::PATH,
                    )
                    .base(<Self as ::ilek::Action>::BASE_PATH),
                )
            }

            pub fn path(&self) -> &'static str {
                <#action_path_ident as ::axum_extra::routing::TypedPath>::PATH
            }

            #skill
        }

        #paged_action
    }
}

// Serde renames would make the generated setters and `FIELD` keys inconsistent.
fn serde_rename(attrs: &[Attribute], rename: &str) -> Option<Error> {
    serde_meta(attrs, rename).map(|meta| {
        Error::new_spanned(
            meta.path(),
            format!("`#[action]` does not support `#[serde({rename})]`"),
        )
    })
}

fn serde_meta(attrs: &[Attribute], name: &str) -> Option<Meta> {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("serde"))
        .filter_map(|attr| {
            attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
                .ok()
        })
        .flatten()
        .find(|meta| meta.path().is_ident(name))
}
