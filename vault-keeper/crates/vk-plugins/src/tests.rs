use super::*;

fn plugins_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins")
}

fn manifest(name: &str) -> Manifest {
    Manifest {
        name: name.into(),
        version: "0".into(),
        description: String::new(),
        stage: "redact".into(),
        permissions: vec!["text".into()],
        module: "x.wat".into(),
        fuel: None,
    }
}

#[test]
fn shipped_examples_work() {
    let found = discover(&plugins_dir());
    assert_eq!(found.len(), 2);
    let up = Plugin::load_dir(&plugins_dir().join("majuscules")).unwrap();
    assert_eq!(up.process("Bonjour é!").unwrap(), "BONJOUR é!");
    let sp = Plugin::load_dir(&plugins_dir().join("espaces")).unwrap();
    assert_eq!(sp.process("a   b  \nc").unwrap(), "a b\nc");
    // grosse entrée : la mémoire grandit
    let big = "x ".repeat(200_000);
    assert_eq!(sp.process(&big).unwrap().len(), big.len() - 1);
}

#[test]
fn imports_are_forbidden() {
    for wat in [
        r#"(module (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32))))"#,
        r#"(module (import "env" "socket" (func)))"#,
        r#"(module (import "env" "mem" (memory 1)))"#,
    ] {
        let r = Plugin::from_bytes(manifest("evil"), wat.as_bytes());
        assert!(r.is_err(), "{wat}");
    }
}

#[test]
fn infinite_loop_runs_out_of_fuel() {
    let wat = r#"(module (memory (export "memory") 1)
        (func (export "vk_alloc") (param i32) (result i32) (i32.const 0))
        (func (export "vk_process") (param i32 i32) (result i64) (loop $l (br $l)) (i64.const 0)))"#;
    let p = Plugin::from_bytes(manifest("loop"), wat.as_bytes()).unwrap();
    let t = std::time::Instant::now();
    assert!(p.process("x").is_err());
    assert!(t.elapsed() < std::time::Duration::from_secs(20));
}

#[test]
fn memory_bomb_is_capped() {
    let wat = r#"(module (memory (export "memory") 1)
        (func (export "vk_alloc") (param i32) (result i32) (i32.const 0))
        (func (export "vk_process") (param i32 i32) (result i64)
          (if (i32.eq (memory.grow (i32.const 60000)) (i32.const -1)) (then unreachable))
          (i64.const 0)))"#;
    let p = Plugin::from_bytes(manifest("bomb"), wat.as_bytes()).unwrap();
    assert!(p.process("x").is_err(), "la croissance au-delà de 64 Mo doit échouer");
}

#[test]
fn out_of_bounds_output_rejected() {
    let wat = r#"(module (memory (export "memory") 1)
        (func (export "vk_alloc") (param i32) (result i32) (i32.const 0))
        (func (export "vk_process") (param i32 i32) (result i64) (i64.const 0x0000FFFF00001000)))"#;
    let p = Plugin::from_bytes(manifest("oob"), wat.as_bytes()).unwrap();
    assert!(p.process("x").is_err());
}

#[test]
fn unknown_permission_and_path_traversal_rejected() {
    let mut m = manifest("p");
    m.permissions = vec!["network".into()];
    assert!(Plugin::from_bytes(m, b"(module)").is_err());
    let d = tempfile::tempdir().unwrap();
    #[allow(clippy::disallowed_methods)]
    std::fs::write(d.path().join("plugin.toml"), "name='x'\nversion='0'\nmodule='../../etc/passwd'\n").unwrap();
    assert!(Plugin::load_dir(d.path()).is_err());
}
