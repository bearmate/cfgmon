use std::env;
use std::path::PathBuf;

fn main() {
    let bindings = bindgen::Builder::default()
        .header("wrapper.h")
        .derive_default(true)
        .dynamic_library_name("ControlLib")
        .newtype_enum("_ctl_result_t")
        .newtype_enum("_ctl_device_type_t")
        .generate()
        .expect("Failed to generate IGCL Rust bindings");

    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap());

    bindings
        .write_to_file(out_path.join("bindings.rs"))
        .expect("Failed to write IGCL Rust bindings");
}
