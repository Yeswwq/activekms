use std::env;
use std::fs;

fn main() {
    println!("========================================");
    println!("    Rust 自我删除测试 (Windows)");
    println!("========================================\n");

    let exe_path = match env::current_exe() {
        Ok(path) => {
            println!("[信息] 当前可执行文件路径: {}", path.display());
            path
        }
        Err(e) => {
            eprintln!("[错误] 无法获取当前可执行文件路径: {}", e);
            std::process::exit(1);
        }
    };

    println!("\n[步骤 1] 验证文件存在");
    if exe_path.exists() {
        println!("[成功] 可执行文件存在: {}", exe_path.display());
    } else {
        eprintln!("[错误] 可执行文件不存在");
        std::process::exit(1);
    }

    println!("\n[步骤 2] 尝试标准删除 (预期失败)");
    match fs::remove_file(&exe_path) {
        Ok(_) => {
            println!("[意外] 标准删除成功 (这在 Windows 上通常不可能)");
        }
        Err(e) => {
            println!("[预期] 标准删除失败: {}", e);
            println!("[说明] Windows 锁定了正在运行的可执行文件");
        }
    }

    println!("\n[步骤 3] 使用 self-replace 进行自我删除");
    match self_replace::self_delete() {
        Ok(_) => {
            println!("[成功] 自我删除已调度");
            println!("\n[说明] 程序将在退出后自动删除");
            println!("[说明] 请检查文件是否已被删除: {}", exe_path.display());
            println!("\n[退出] 程序即将退出...");
        }
        Err(e) => {
            eprintln!("[错误] 自我删除失败: {}", e);
            std::process::exit(1);
        }
    }
}
