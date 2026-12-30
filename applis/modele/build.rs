fn main() {
    let ici = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let commun = ici.join("../commun/teraoctet.slint");
    let c = slint_build::CompilerConfiguration::new().with_style("fluent".into()).with_library_paths([("teraoctet".to_string(), commun)].into());
    slint_build::compile_with_config("ui.slint", c).unwrap();
}
