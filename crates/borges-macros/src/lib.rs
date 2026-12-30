//! Macros for `borges`. Use them through its `macros` feature.

use proc_macro::TokenStream;
use quote::quote;
use syn::{DeriveInput, Path, parse_macro_input, parse_quote};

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
