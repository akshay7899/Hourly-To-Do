fn main() {
    println!("cargo:rerun-if-changed=assets/app_icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").map(|os| os == "windows").unwrap_or(false) {
        let mut resource = winres::WindowsResource::new();
        resource.set_icon("assets/app_icon.ico");
        resource.set("ProductName", "Hourly To-Do");
        resource.set("FileDescription", "A simple to-do list with configurable reminders");
        resource
            .compile()
            .expect("Could not embed the Hourly To-Do Windows application icon");
    }
}
