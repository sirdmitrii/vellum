fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/vellum.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/vellum.ico");
        res.set("ProductName", "Vellum");
        res.set("FileDescription", "Vellum — Fast GPU Notepad");
        res.set("OriginalFilename", "vellum.exe");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon: {err}");
        }
    }
}
