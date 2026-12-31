//! Macros for `borges`. Use them through its `macros` feature.

mod listener;

use proc_macro::TokenStream;
use quote::quote;
use syn::{DeriveInput, ItemImpl, Path, Type, parse_macro_input, parse_quote};

/// Implements `borges::model::Event`.
///
/// A generic type is an event whenever it is `Send + Sync + 'static`.
#[proc_macro_derive(Event)]
pub fn derive_event(input: TokenStream) -> TokenStream {
    implement(input, parse_quote!(::borges::model::Event))
}

/// Implements `borges::model::Request`.
///
/// A generic type is a request whenever it is `Send + Sync + 'static`.
#[proc_macro_derive(Request)]
pub fn derive_request(input: TokenStream) -> TokenStream {
    implement(input, parse_quote!(::borges::model::Request))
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

/// Implements a marker trait for the type in `input`.
fn implement(input: TokenStream, marker: Path) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;

    let mut generics = input.generics.clone();
    generics
        .make_where_clause()
        .predicates
        .push(parse_quote!(Self: ::core::marker::Send + ::core::marker::Sync + 'static));
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();

    quote! {
        impl #impl_generics #marker for #name #type_generics #where_clause {}
    }
    .into()
}
