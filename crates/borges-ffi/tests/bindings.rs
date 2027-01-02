//! Writes the bindings for other languages into `bindings/`.

use std::path::Path;

use interoptopus_csharp::{RustLibrary, dispatch::Dispatch};

#[test]
fn generate() -> Result<(), Box<dyn std::error::Error>> {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("bindings");
    std::fs::create_dir_all(&out)?;

    RustLibrary::builder(borges_ffi::abi::inventory())
        .dll_name("borges_ffi")
        .dispatch(Dispatch::single_file("Borges"))
        .build()
        .process()?
        .write_buffers_to(&out)?;

    Ok(())
}
