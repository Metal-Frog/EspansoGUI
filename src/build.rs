fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        if let Err(error) = res.compile() {
            eprintln!("winresource: {error}");
            std::process::exit(1);
        }
    }
}