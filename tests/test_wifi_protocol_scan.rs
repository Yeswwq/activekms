use std::collections::HashMap;
use activekms::windows_server::wlan::{WlanHandle, scan_networks};

const KNOWN_AUTH_ALGORITHMS: [(i32, &str); 12] = [
    (1, "open"),
    (2, "shared"),
    (3, "WPA"),
    (4, "WPAPSK"),
    (5, "WPA_NONE"),
    (6, "WPA2"),
    (7, "WPA2PSK"),
    (8, "WPA3"),
    (9, "WPA3SAE"),
    (10, "OWE"),
    (11, "WPA3_ENT"),
    (256, "RSN_USE_GROUP"),
];

const KNOWN_CIPHER_ALGORITHMS: [(i32, &str); 14] = [
    (0, "none"),
    (1, "WEP40"),
    (2, "TKIP"),
    (4, "AES"),
    (5, "WEP104"),
    (6, "BIP"),
    (8, "GCMP"),
    (9, "GCMP_256"),
    (10, "CCMP_256"),
    (11, "BIP_GMAC_128"),
    (12, "BIP_GMAC_256"),
    (13, "BIP_CMAC_256"),
    (256, "RSN_USE_GROUP"),
    (257, "WEP"),
];

fn main() {
    println!("========================================");
    println!("   WiFi协议和认证算法扫描工具");
    println!("========================================\n");

    let exit_code = run_protocol_scan();

    println!("\n========================================");
    println!("   扫描完成");
    println!("========================================");

    std::process::exit(exit_code);
}

fn run_protocol_scan() -> i32 {
    println!("[步骤 1] 创建WLAN句柄");
    let handle = match WlanHandle::open() {
        Ok(h) => {
            println!("[成功] WLAN句柄创建成功");
            h
        }
        Err(e) => {
            println!("[错误] WLAN句柄创建失败: {}", e);
            return 1;
        }
    };

    let interface_guid = match handle.get_interface_guid() {
        Ok(guid) => {
            println!("[成功] 获取接口GUID成功");
            guid
        }
        Err(e) => {
            println!("[错误] 获取接口GUID失败: {}", e);
            return 1;
        }
    };

    println!("\n[步骤 2] 扫描WiFi网络");
    let networks = match scan_networks(&handle, &interface_guid) {
        Ok(nets) => {
            println!("[成功] 扫描完成，发现 {} 个WiFi网络", nets.len());
            nets
        }
        Err(e) => {
            println!("[错误] 扫描失败: {}", e);
            return 1;
        }
    };

    if networks.is_empty() {
        println!("[警告] 未发现任何WiFi网络");
        return 0;
    }

    println!("\n[步骤 3] 分析WiFi网络协议");
    let mut auth_algorithms: HashMap<i32, Vec<String>> = HashMap::new();
    let mut cipher_algorithms: HashMap<i32, Vec<String>> = HashMap::new();

    for network in &networks {
        let auth_code = network.auth_algorithm.0;
        let cipher_code = network.cipher_algorithm.0;

        auth_algorithms
            .entry(auth_code)
            .or_default()
            .push(network.ssid.clone());

        cipher_algorithms
            .entry(cipher_code)
            .or_default()
            .push(network.ssid.clone());
    }

    println!("\n========================================");
    println!("   扫描结果详情");
    println!("========================================\n");

    println!("发现 {} 个WiFi网络\n", networks.len());

    println!("--- WiFi网络列表 ---\n");
    for (idx, network) in networks.iter().enumerate() {
        println!("{}. {}", idx + 1, network.ssid);
        println!("   信号强度: {}%", network.signal_quality);
        println!("   认证算法: {} (代码: {})", network.auth_algorithm_str(), network.auth_algorithm.0);
        println!("   加密算法: {} (代码: {})", network.cipher_algorithm_str(), network.cipher_algorithm.0);
        println!("   安全网络: {}", if network.is_secure { "是" } else { "否" });
        println!("   已连接: {}", if network.is_connected { "是" } else { "否" });
        if let Some(ref profile) = network.profile_name {
            println!("   配置文件: {}", profile);
        }
        println!();
    }

    println!("\n========================================");
    println!("   认证算法统计");
    println!("========================================\n");

    let mut auth_codes: Vec<i32> = auth_algorithms.keys().cloned().collect();
    auth_codes.sort();

    let mut unknown_auth_algorithms = Vec::new();

    for code in &auth_codes {
        let ssids = auth_algorithms.get(code).unwrap();
        let known_name = KNOWN_AUTH_ALGORITHMS
            .iter()
            .find(|(c, _)| c == code)
            .map(|(_, name)| *name);

        match known_name {
            Some(name) => {
                println!("✓ 认证算法代码 {}: {} (已枚举)", code, name);
                println!("  使用此算法的WiFi数量: {}", ssids.len());
                println!("  示例WiFi: {}", ssids.first().unwrap());
            }
            None => {
                let is_ihv = *code < 0;
                if is_ihv {
                    println!("⚠ 认证算法代码 {}: IHV (厂商自定义)", code);
                } else {
                    println!("✗ 认证算法代码 {}: 未知算法 (未枚举!)", code);
                    unknown_auth_algorithms.push(*code);
                }
                println!("  使用此算法的WiFi数量: {}", ssids.len());
                println!("  示例WiFi: {}", ssids.first().unwrap());
            }
        }
        println!();
    }

    println!("\n========================================");
    println!("   加密算法统计");
    println!("========================================\n");

    let mut cipher_codes: Vec<i32> = cipher_algorithms.keys().cloned().collect();
    cipher_codes.sort();

    let mut unknown_cipher_algorithms = Vec::new();

    for code in &cipher_codes {
        let ssids = cipher_algorithms.get(code).unwrap();
        let known_name = KNOWN_CIPHER_ALGORITHMS
            .iter()
            .find(|(c, _)| c == code)
            .map(|(_, name)| *name);

        match known_name {
            Some(name) => {
                println!("✓ 加密算法代码 {}: {} (已枚举)", code, name);
                println!("  使用此算法的WiFi数量: {}", ssids.len());
                println!("  示例WiFi: {}", ssids.first().unwrap());
            }
            None => {
                let is_ihv = *code < 0;
                if is_ihv {
                    println!("⚠ 加密算法代码 {}: IHV (厂商自定义)", code);
                } else {
                    println!("✗ 加密算法代码 {}: 未知算法 (未枚举!)", code);
                    unknown_cipher_algorithms.push(*code);
                }
                println!("  使用此算法的WiFi数量: {}", ssids.len());
                println!("  示例WiFi: {}", ssids.first().unwrap());
            }
        }
        println!();
    }

    println!("\n========================================");
    println!("   缺失枚举检测报告");
    println!("========================================\n");

    if unknown_auth_algorithms.is_empty() && unknown_cipher_algorithms.is_empty() {
        println!("✓ 所有扫描到的认证和加密算法都已在项目中枚举");
        println!("✓ 没有发现缺失的枚举值");
    } else {
        if !unknown_auth_algorithms.is_empty() {
            println!("✗ 发现 {} 个未枚举的认证算法:", unknown_auth_algorithms.len());
            for code in &unknown_auth_algorithms {
                println!("  - 认证算法代码: {}", code);
            }
            println!();
        }

        if !unknown_cipher_algorithms.is_empty() {
            println!("✗ 发现 {} 个未枚举的加密算法:", unknown_cipher_algorithms.len());
            for code in &unknown_cipher_algorithms {
                println!("  - 加密算法代码: {}", code);
            }
            println!();
        }

        println!("\n建议:");
        println!("1. 请在 src/windows_server/wlan/profile.rs 中添加缺失的枚举值");
        println!("2. 参考 Windows DOT11_AUTH_ALGORITHM 和 DOT11_CIPHER_ALGORITHM 文档");
        println!("3. 添加对应的字符串映射关系");
    }

    println!("\n========================================");
    println!("   已知算法枚举对照表");
    println!("========================================\n");

    println!("认证算法 (DOT11_AUTH_ALGORITHM):");
    for (code, name) in KNOWN_AUTH_ALGORITHMS.iter() {
        let found = auth_algorithms.contains_key(code);
        let status = if found { "✓ 已发现" } else { "○ 未发现" };
        println!("  {} {}: {}", status, code, name);
    }

    println!("\n加密算法 (DOT11_CIPHER_ALGORITHM):");
    for (code, name) in KNOWN_CIPHER_ALGORITHMS.iter() {
        let found = cipher_algorithms.contains_key(code);
        let status = if found { "✓ 已发现" } else { "○ 未发现" };
        println!("  {} {}: {}", status, code, name);
    }

    if !unknown_auth_algorithms.is_empty() || !unknown_cipher_algorithms.is_empty() {
        2
    } else {
        0
    }
}
