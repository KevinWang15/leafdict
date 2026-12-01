fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/brand/leafdict.ico");
        println!("cargo:rerun-if-changed=assets/brand/icon.rc");
        embed_resource::compile_for(
            "assets/brand/icon.rc",
            ["leafdict"],
            embed_resource::ParamsIncludeDirs(["assets/brand"]),
        )
        .manifest_required()
        .expect("embed Leafdict application icon");
    }
}
