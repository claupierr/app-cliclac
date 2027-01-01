use std::{env, fs, process::Command};

fn run(program: &str, args: &[&str]) {
    let ok = Command::new(program)
        .current_dir("assets")
        .args(args)
        .status()
        .unwrap_or_else(|_| panic!("{program} not found: run `source env.sh` first"))
        .success();
    assert!(ok, "{program} failed");
}

fn main() {
    println!("cargo:rerun-if-changed=assets");
    let out = env::var("OUT_DIR").unwrap();
    let res = format!("{out}/cliclac_res.o");
    run(
        "windres",
        &["-c", "65001", "-D", "UNICODE", "cliclac.rc", "-O", "coff", "-o", &res],
    );
    println!("cargo:rustc-link-arg-bins={res}");

    // GCC always adds its own manifest (default-manifest.o), which conflicts
    // with ours, so we make it find an empty object file instead.
    let empty = format!("{out}/empty.c");
    fs::write(&empty, "").unwrap();
    run("gcc", &["-c", &empty, "-o", &format!("{out}/default-manifest.o")]);
    println!("cargo:rustc-link-arg-bins=-B{out}");
}
