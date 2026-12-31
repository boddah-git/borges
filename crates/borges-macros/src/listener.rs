use proc_macro2::TokenStream;
use quote::quote;
use syn::{
    Attribute, Error, FnArg, ImplItem, ImplItemFn, ItemImpl, Result, Token, Type,
    punctuated::Punctuated,
};

const MARKERS: [&str; 3] = ["on", "validates", "resolves"];

pub fn expand(context: Option<Type>, mut block: ItemImpl) -> Result<TokenStream> {
    let mut registrations = Vec::new();
    for item in &mut block.items {
        let ImplItem::Fn(method) = item else { continue };
        let (marked, kept): (Vec<_>, Vec<_>) = method.attrs.drain(..).partition(is_marker);
        method.attrs = kept;
        for marker in marked {
            let types = marker.parse_args_with(Punctuated::<Type, Token![,]>::parse_terminated)?;
            for payload in types {
                registrations.push(registration(&marker, method, &payload)?);
            }
        }
    }

    // Without a context type, the listener works with any game.
    let (generic, context) = match context {
        Some(context) => (quote!(), quote!(#context)),
        None => (quote!(<__C: 'static>), quote!(__C)),
    };
    let name = &block.self_ty;

    Ok(quote! {
        #block

        impl #generic ::borges::domain::Listener<#context> for #name {
            fn register(
                self,
                bus: &mut ::borges::domain::Bus<#context>,
            ) -> ::core::result::Result<
                ::std::rc::Rc<::core::cell::RefCell<Self>>,
                ::borges::error::RegisterError,
            > {
                let shared = ::std::rc::Rc::new(::core::cell::RefCell::new(self));
                #(#registrations)*
                ::core::result::Result::Ok(shared)
            }
        }
    })
}

fn is_marker(attribute: &Attribute) -> bool {
    MARKERS
        .iter()
        .any(|marker| attribute.path().is_ident(marker))
}

fn registration(marker: &Attribute, method: &ImplItemFn, payload: &Type) -> Result<TokenStream> {
    let name = &method.sig.ident;
    let takes = method
        .sig
        .inputs
        .iter()
        .filter(|input| matches!(input, FnArg::Typed(_)))
        .count();
    let wrong = |expected: &str| Err(Error::new_spanned(&method.sig, expected));
    let priority = quote!(::borges::model::Priority(0));

    let register = if marker.path().is_ident("on") {
        let call = match takes {
            1 => quote!(this.borrow_mut().#name(payload)),
            3 => quote!(this.borrow_mut().#name(payload, context, out)),
            _ => return wrong("#[on] methods take (event) or (event, context, outbox)"),
        };
        quote! {
            ::borges::interface::Reactors::react(
                bus,
                #priority,
                move |payload: &#payload, context, out| { let _ = (context, &out); #call; },
            )?;
        }
    } else if marker.path().is_ident("validates") {
        let call = match takes {
            1 => quote!(this.borrow_mut().#name(payload)),
            2 => quote!(this.borrow_mut().#name(payload, context)),
            _ => return wrong("#[validates] methods take (request) or (request, context)"),
        };
        quote! {
            ::borges::interface::Validators::validate(
                bus,
                #priority,
                move |payload: &#payload, context| { let _ = context; #call },
            )?;
        }
    } else {
        if takes != 3 {
            return wrong("#[resolves] methods take (request, context, outbox)");
        }
        quote! {
            ::borges::interface::Resolvers::resolve(
                bus,
                move |payload: &#payload, context, out| {
                    this.borrow_mut().#name(payload, context, out);
                },
            )?;
        }
    };

    Ok(quote! {{
        let this = ::std::rc::Rc::clone(&shared);
        #register
    }})
}
