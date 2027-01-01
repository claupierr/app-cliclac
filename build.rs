use std::{env, fs, process::Command};

fn run(program: &str, args: &[&str]) {
    let ok = Command::new(program)
        .current_dir("assets")
        .args(args)
        .status()
        .unwrap_or_else(|_| panic!("{program} introuvable : lancer « source env.sh »"))
        .success();
    assert!(ok, "{program} a échoué");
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

    // GCC ajoute d'office son propre manifeste (default-manifest.o), en conflit
    // avec le nôtre : on lui fait trouver un fichier objet vide à la place.
    let empty = format!("{out}/empty.c");
    fs::write(&empty, "").unwrap();
    run("gcc", &["-c", &empty, "-o", &format!("{out}/default-manifest.o")]);
    println!("cargo:rustc-link-arg-bins=-B{out}");
}
