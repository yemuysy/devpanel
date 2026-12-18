fn main() {
    for path in std::env::args().skip(1) {
        let p = devpanel::projects::Project {
            path,
            wsl: cfg!(windows),
        };
        let r = p.inspect(0, devpanel::projects::wsl_active());
        println!(
            "{} {} {:?} {} {}",
            r["name"], r["branch"], r["count"], r["stack"], r["error"]
        );
        assert!(r["count"].is_number())
    }
}
