fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=icons/icon.ico");
        winresource::WindowsResource::new()
            .set_icon("icons/icon.ico")
            .set("ProductName", "YATS Light")
            .set("FileDescription", "YATS Light")
            .set("CompanyName", "QLO (qlonix)")
            .compile()
            .expect("failed to embed YATS Light resources");
    }
}
