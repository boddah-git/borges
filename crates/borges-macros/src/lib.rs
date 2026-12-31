//! Macros for `borges`. Use them through its `macros` feature.

mod listener;

use proc_macro::TokenStream;
use quote::quote;
use syn::{DeriveInput, ItemImpl, LitStr, Path, Type, parse_macro_input, parse_quote};

/// Implements `borges::model::Event`.
///
/// A generic type is an event whenever it is `Send + Sync + 'static`.
/// Its name is the type's, or the one in `#[event(name = "...")]`.
#[proc_macro_derive(Event, attributes(event))]
pub fn derive_event(input: TokenStream) -> TokenStream {
    implement(input, parse_quote!(::borges::model::Event), "event")
}

/// Implements `borges::model::Request`.
///
/// A generic type is a request whenever it is `Send + Sync + 'static`.
/// Its name is the type's, or the one in `#[request(name = "...")]`.
#[proc_macro_derive(Request, attributes(request))]
pub fn derive_request(input: TokenStream) -> TokenStream {
    implement(input, parse_quote!(::borges::model::Request), "request")
}

/// Makes the marked methods of an `impl` block listen to a bus:
/// `#[on(A, B)]`, `#[validates(R)]` and `#[resolves(R)]`.
///
/// Write `#[listener(State)]` if the methods use the game state. Plain
/// `#[listener]` works with any game.
#[proc_macro_attribute]
pub fn listener(context: TokenStream, block: TokenStream) -> TokenStream {
    let context = if context.is_empty() {
        None
    } else {
        Some(parse_macro_input!(context as Type))
    };
    let block = parse_macro_input!(block as ItemImpl);
    listener::expand(context, block)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Implements `marker` for the type in `input`, reading `#[attribute(..)]`.
fn implement(input: TokenStream, marker: Path, attribute: &str) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let stable_name = match stable_name(&input, attribute) {
        Ok(stable_name) => stable_name,
        Err(error) => return error.into_compile_error().into(),
    };

    let mut generics = input.generics.clone();
    generics
        .make_where_clause()
        .predicates
        .push(parse_quote!(Self: ::core::marker::Send + ::core::marker::Sync + 'static));
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();

    quote! {
        impl #impl_generics #marker for #name #type_generics #where_clause {
            const NAME: &'static str = #stable_name;
        }
    }
    .into()
}

/// The `name = "..."` given in `#[attribute(..)]`, or else the type's name.
fn stable_name(input: &DeriveInput, attribute: &str) -> syn::Result<String> {
    let mut stable_name = input.ident.to_string();
    for found in input.attrs.iter().filter(|a| a.path().is_ident(attribute)) {
        found.parse_nested_meta(|meta| {
            if !meta.path.is_ident("name") {
                return Err(meta.error("expected `name = \"...\"`"));
            }
            let value: LitStr = meta.value()?.parse()?;
            if value.value().is_empty() {
                return Err(syn::Error::new_spanned(value, "a name can't be empty"));
            }
            stable_name = value.value();
            Ok(())
        })?;
    }
    Ok(stable_name)
}
