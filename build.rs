fn main() {
    slint_build::compile("ui/app.slint").expect("Slint UI failed to compile");

    // Give tara.exe its icon in Explorer and the taskbar.
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/tara.ico");
        res.set("ProductName", "Tara");
        res.set("FileDescription", "Tara: desktop widgets and app drawer");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the icon: {e}");
        }
    }
}
