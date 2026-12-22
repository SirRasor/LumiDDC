fn main() {
    if cfg!(target_os = "windows") {
        let mut res = winres::WindowsResource::new();

        // Program ikonja
        res.set_icon("LumiDDC.ico");

        res.compile().unwrap();
    }
}