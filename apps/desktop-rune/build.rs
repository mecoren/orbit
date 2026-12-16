//! Windows 主线程栈预留：Rune 2f4529ff 透明窗（Mica/DComp）启动路径实测栈深 >1 MiB，
//! 默认 PE 1 MiB 会在首个视图前 `STATUS_STACK_OVERFLOW`；预留 8 MiB（按需提交，几乎无内存代价）。

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
        println!("cargo:rustc-link-arg-examples=/STACK:8388608");
    }
}
