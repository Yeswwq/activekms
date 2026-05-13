use activekms::windows_server::{PowerManager, ButtonAction, StartMenuButtonAction};
use std::process::Command;
use std::time::Duration;
use windows::core::GUID;

const BALANCED_GUID: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const HIGH_PERF_GUID: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const POWER_SAVER_GUID: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";

const VIDEO_SUBGROUP: &str = "7516b95f-f776-4464-8c53-06167f40cc99";
const SLEEP_SUBGROUP: &str = "238c9fa8-0aad-41ed-83f4-97be242c8f20";
const DISK_SUBGROUP: &str = "0012ee47-9041-4b5d-9b77-535fba8b1442";

const VIDEO_IDLE: &str = "3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e";
const SLEEP_IDLE: &str = "29f6c1db-86da-48c5-9fdb-f2b67b1f44da";
const DISK_IDLE: &str = "6738e2c4-e8a5-4a42-b16a-e040e769756e";
const HIBERNATE_IDLE: &str = "9d7815a6-7c4e-4c53-b2c2-af4495699b0a";

fn run_powercfg(args: &str) -> Option<String> {
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &format!("[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; powercfg {}", args)])
        .output()
        .ok()?;
    
    if output.status.success() {
        Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        None
    }
}

fn extract_guid_from_output(output: &str) -> Option<String> {
    let chars: Vec<char> = output.chars().collect();
    let mut guid = String::new();
    let mut in_guid = false;
    let mut dash_count = 0;
    
    for &c in &chars {
        if c.is_ascii_hexdigit() {
            in_guid = true;
            guid.push(c);
        } else if c == '-' && in_guid {
            guid.push(c);
            dash_count += 1;
        } else if in_guid {
            if dash_count == 4 && guid.len() == 36 {
                return Some(guid.to_uppercase());
            }
            guid.clear();
            in_guid = false;
            dash_count = 0;
        }
    }
    
    if dash_count == 4 && guid.len() == 36 {
        Some(guid.to_uppercase())
    } else {
        None
    }
}

fn get_active_scheme_via_cmd() -> Option<String> {
    let output = run_powercfg("/getactivescheme")?;
    println!("[调试] powercfg 输出: {}", output);
    extract_guid_from_output(&output)
}

fn get_hibernate_status_via_cmd() -> Option<bool> {
    let output = run_powercfg("/a")?;
    let lower = output.to_lowercase();
    Some(lower.contains("休眠已启用") || lower.contains("hibernate enabled"))
}

fn verify_scheme_guid(api_guid: &GUID, cmd_guid: &str) -> bool {
    let api_str = PowerManager::guid_to_string(api_guid).to_lowercase();
    let cmd_str = cmd_guid.to_lowercase();
    api_str == cmd_str
}

fn get_timeout_value(scheme_guid: &str, subgroup: &str, setting: &str) -> Option<(u32, u32)> {
    let output = run_powercfg(&format!("/q {} {} {}", scheme_guid, subgroup, setting))?;
    
    let mut ac_value: Option<u32> = None;
    let mut dc_value: Option<u32> = None;
    
    for line in output.lines() {
        let line_lower = line.to_lowercase();
        if line_lower.contains("当前交流电源设置索引") || line_lower.contains("current ac power setting index") {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 2 {
                let val_str = parts[1].trim().replace("0x", "").replace("0X", "");
                if let Ok(val) = u32::from_str_radix(&val_str, 16) {
                    ac_value = Some(val);
                }
            }
        }
        if line_lower.contains("当前直流电源设置索引") || line_lower.contains("current dc power setting index") {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 2 {
                let val_str = parts[1].trim().replace("0x", "").replace("0X", "");
                if let Ok(val) = u32::from_str_radix(&val_str, 16) {
                    dc_value = Some(val);
                }
            }
        }
    }
    
    match (ac_value, dc_value) {
        (Some(ac), Some(dc)) => Some((ac, dc)),
        _ => None,
    }
}

fn get_button_action_value(scheme_guid: &str, button_setting: &str) -> Option<(u32, u32)> {
    let output = run_powercfg(&format!("/q {} {} {}", scheme_guid, "4f971e89-eebd-4455-a8de-9e59040e7347", button_setting))?;
    
    let mut ac_value: Option<u32> = None;
    let mut dc_value: Option<u32> = None;
    
    for line in output.lines() {
        let line_lower = line.to_lowercase();
        if line_lower.contains("当前交流电源设置索引") || line_lower.contains("current ac power setting index") {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 2 {
                let val_str = parts[1].trim().replace("0x", "").replace("0X", "");
                if let Ok(val) = u32::from_str_radix(&val_str, 16) {
                    ac_value = Some(val);
                }
            }
        }
        if line_lower.contains("当前直流电源设置索引") || line_lower.contains("current dc power setting index") {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 2 {
                let val_str = parts[1].trim().replace("0x", "").replace("0X", "");
                if let Ok(val) = u32::from_str_radix(&val_str, 16) {
                    dc_value = Some(val);
                }
            }
        }
    }
    
    match (ac_value, dc_value) {
        (Some(ac), Some(dc)) => Some((ac, dc)),
        _ => None,
    }
}

fn button_action_name(value: u32) -> &'static str {
    match value {
        0 => "不执行任何操作",
        1 => "睡眠",
        2 => "休眠",
        3 => "关机",
        4 => "关闭显示器",
        _ => "未知",
    }
}

fn run_test_get_active_scheme_cross_validation() {
    println!("\n========== 测试获取活动电源方案交叉验证 ==========");
    
    let api_result = PowerManager::get_active_scheme();
    let cmd_result = get_active_scheme_via_cmd();
    
    match (api_result, cmd_result) {
        (Ok(api_guid), Some(cmd_guid)) => {
            println!("[API] 活动电源方案: {}", PowerManager::guid_to_string(&api_guid));
            println!("[CMD] 活动电源方案: {}", cmd_guid);
            
            if verify_scheme_guid(&api_guid, &cmd_guid) {
                println!("[成功] API 和 CMD 返回的电源方案一致");
            } else {
                panic!("[失败] API 和 CMD 返回的电源方案不一致");
            }
        }
        (Err(e), _) => {
            panic!("[失败] API 获取电源方案失败: {}", e);
        }
        (_, None) => {
            panic!("[失败] CMD 获取电源方案失败");
        }
    }
}

fn run_test_set_high_performance_cross_validation() {
    println!("\n========== 测试设置高性能电源方案交叉验证 ==========");
    
    let result = PowerManager::set_high_performance();
    match result {
        Ok(_) => {
            println!("[API] 设置高性能电源方案成功");
        }
        Err(e) => {
            panic!("[失败] API 设置高性能电源方案失败: {}", e);
        }
    }
    
    std::thread::sleep(Duration::from_millis(100));
    
    let api_result = PowerManager::get_active_scheme();
    let cmd_result = get_active_scheme_via_cmd();
    
    match (api_result, cmd_result) {
        (Ok(api_guid), Some(cmd_guid)) => {
            println!("[API] 当前电源方案: {}", PowerManager::guid_to_string(&api_guid));
            println!("[CMD] 当前电源方案: {}", cmd_guid);
            
            let expected = HIGH_PERF_GUID.to_uppercase();
            let api_str = PowerManager::guid_to_string(&api_guid).to_uppercase();
            let cmd_str = cmd_guid.to_uppercase();
            
            if api_str == expected && cmd_str == expected {
                println!("[成功] 电源方案已正确设置为高性能");
            } else {
                println!("[警告] 电源方案可能未正确设置，预期: {}", expected);
            }
        }
        _ => {
            println!("[警告] 无法验证电源方案设置");
        }
    }
}

fn run_test_set_balanced_cross_validation() {
    println!("\n========== 测试设置平衡电源方案交叉验证 ==========");
    
    let result = PowerManager::set_balanced();
    match result {
        Ok(_) => {
            println!("[API] 设置平衡电源方案成功");
        }
        Err(e) => {
            panic!("[失败] API 设置平衡电源方案失败: {}", e);
        }
    }
    
    std::thread::sleep(Duration::from_millis(100));
    
    let api_result = PowerManager::get_active_scheme();
    let cmd_result = get_active_scheme_via_cmd();
    
    match (api_result, cmd_result) {
        (Ok(api_guid), Some(cmd_guid)) => {
            println!("[API] 当前电源方案: {}", PowerManager::guid_to_string(&api_guid));
            println!("[CMD] 当前电源方案: {}", cmd_guid);
            
            let expected = BALANCED_GUID.to_uppercase();
            let api_str = PowerManager::guid_to_string(&api_guid).to_uppercase();
            let cmd_str = cmd_guid.to_uppercase();
            
            if api_str == expected && cmd_str == expected {
                println!("[成功] 电源方案已正确设置为平衡");
            } else {
                println!("[警告] 电源方案可能未正确设置，预期: {}", expected);
            }
        }
        _ => {
            println!("[警告] 无法验证电源方案设置");
        }
    }
}

fn run_test_hibernate_status() {
    println!("\n========== 测试休眠状态验证 ==========");
    
    match get_hibernate_status_via_cmd() {
        Some(enabled) => {
            if enabled {
                println!("[状态] 休眠已启用");
            } else {
                println!("[状态] 休眠已禁用");
            }
        }
        None => {
            println!("[警告] 无法获取休眠状态");
        }
    }
}

fn run_test_full_power_configuration_flow() {
    println!("\n========== 测试完整电源配置流程 ==========");
    
    println!("\n--- 步骤 1: 设置高性能模式 ---");
    PowerManager::set_high_performance().expect("设置高性能模式失败");
    std::thread::sleep(Duration::from_millis(100));
    
    let api_guid = PowerManager::get_active_scheme().expect("获取电源方案失败");
    let api_str = PowerManager::guid_to_string(&api_guid);
    println!("[验证] 当前电源方案: {}", api_str);
    
    println!("\n--- 步骤 2: 恢复平衡模式 ---");
    PowerManager::set_balanced().expect("设置平衡模式失败");
    std::thread::sleep(Duration::from_millis(100));
    
    let api_guid = PowerManager::get_active_scheme().expect("获取电源方案失败");
    let api_str = PowerManager::guid_to_string(&api_guid);
    println!("[验证] 当前电源方案: {}", api_str);
    
    println!("\n[完成] 电源配置流程测试完成");
}

fn run_test_all_power_scheme_timeout_settings() {
    println!("\n========== 测试所有电源方案超时设置验证 ==========");
    
    let hibernate_enabled = get_hibernate_status_via_cmd().unwrap_or(false);
    
    let schemes = [
        (BALANCED_GUID, "平衡"),
        (POWER_SAVER_GUID, "节能"),
        (HIGH_PERF_GUID, "高性能"),
    ];
    
    let settings = [
        (VIDEO_SUBGROUP, VIDEO_IDLE, "显示器超时", true),
        (SLEEP_SUBGROUP, SLEEP_IDLE, "睡眠超时", true),
        (DISK_SUBGROUP, DISK_IDLE, "磁盘超时", true),
        (SLEEP_SUBGROUP, HIBERNATE_IDLE, "休眠超时", hibernate_enabled),
    ];
    
    let mut all_passed = true;
    let mut failed_settings: Vec<String> = Vec::new();
    
    for (scheme_guid, scheme_name) in &schemes {
        println!("\n--- 验证 {} 方案 ---", scheme_name);
        
        for (subgroup, setting, desc, should_exist) in &settings {
            match get_timeout_value(scheme_guid, subgroup, setting) {
                Some((ac, dc)) => {
                    let ac_ok = ac == 0;
                    let dc_ok = dc == 0;
                    
                    if ac_ok && dc_ok {
                        println!("  [✓] {} = 交流:0秒, 直流:0秒 (从不)", desc);
                    } else {
                        let ac_sec = if ac_ok { "0秒".to_string() } else { format!("{}秒", ac) };
                        let dc_sec = if dc_ok { "0秒".to_string() } else { format!("{}秒", dc) };
                        println!("  [✗] {} = 交流:{}, 直流:{} (应为 0)", desc, ac_sec, dc_sec);
                        all_passed = false;
                        if !ac_ok {
                            failed_settings.push(format!("{} - {} (交流): {} 秒", scheme_name, desc, ac));
                        }
                        if !dc_ok {
                            failed_settings.push(format!("{} - {} (直流): {} 秒", scheme_name, desc, dc));
                        }
                    }
                }
                None => {
                    if *should_exist {
                        println!("  [!] {} = 无法获取", desc);
                    } else {
                        println!("  [○] {} = 设置不存在（已禁用）", desc);
                    }
                }
            }
        }
    }
    
    println!("\n--- 验证结果 ---");
    if all_passed {
        println!("[成功] 所有电源方案的超时设置都已正确设置为从不 (0秒)");
    } else {
        println!("[失败] 以下设置未正确配置:");
        for setting in &failed_settings {
            println!("  - {}", setting);
        }
    }
}

fn check_button_setting_exists(scheme_guid: &str, button_setting: &str) -> bool {
    let output = run_powercfg(&format!("/q {} {} {}", scheme_guid, "4f971e89-eebd-4455-a8de-9e59040e7347", button_setting));
    match output {
        Some(o) => {
            let lower = o.to_lowercase();
            lower.contains("当前交流电源设置索引") || lower.contains("current ac power setting index")
        }
        None => false
    }
}

fn run_test_button_actions_cross_validation() {
    println!("\n========== 测试按钮动作设置交叉验证 ==========");
    
    let schemes = [
        (GUID::from_u128(0x381B4222_F694_41F0_9685_FF5BB260DF2E), BALANCED_GUID, "平衡"),
        (GUID::from_u128(0xA1841308_3541_4FAB_BC81_F71556F20B4A), POWER_SAVER_GUID, "节能"),
        (GUID::from_u128(0x8C5E7FDA_E8BF_4A96_9A85_A6E23A8C635C), HIGH_PERF_GUID, "高性能"),
    ];
    
    let power_button_exists = check_button_setting_exists(BALANCED_GUID, "7648efa3-dd9c-4e3e-b566-50f929386280");
    let sleep_button_exists = check_button_setting_exists(BALANCED_GUID, "96996bc0-ad50-47ec-923b-6f41874dd9eb");
    let lid_close_exists = check_button_setting_exists(BALANCED_GUID, "5ca83367-6e45-459f-a27b-476b1d01c936");
    let start_menu_button_exists = check_button_setting_exists(BALANCED_GUID, "a7066653-8d6c-40a8-910e-a1f54b84c7e5");
    
    if !power_button_exists && !sleep_button_exists && !lid_close_exists && !start_menu_button_exists {
        println!("[警告] 未检测到任何按钮设置，跳过验证");
        println!("[说明] 这可能表示系统电源管理配置异常");
        return;
    }
    
    if !power_button_exists {
        println!("[信息] 未检测到电源按钮设置");
    }
    if !sleep_button_exists {
        println!("[信息] 未检测到睡眠按钮设置（台式机通常没有）");
    }
    if !lid_close_exists {
        println!("[信息] 未检测到合盖设置（台式机没有盖子）");
    }
    if !start_menu_button_exists {
        println!("[信息] 未检测到「开始」菜单电源按钮设置");
    }
    
    let mut all_passed = true;
    
    for (api_guid, cmd_guid, scheme_name) in &schemes {
        println!("\n--- 验证 {} 方案按钮动作 ---", scheme_name);
        
        if power_button_exists {
            println!("\n  [设置] 电源按钮 -> 关机");
            
            match PowerManager::set_power_button_action(api_guid, ButtonAction::Shutdown, ButtonAction::Shutdown) {
                Ok(_) => println!("    [API] 电源按钮设置成功"),
                Err(e) => {
                    println!("    [API错误] 电源按钮设置失败: {}", e);
                    all_passed = false;
                }
            }
            
            std::thread::sleep(Duration::from_millis(100));
            
            println!("\n  [验证] 通过 powercfg 交叉验证:");
            
            match get_button_action_value(cmd_guid, "7648efa3-dd9c-4e3e-b566-50f929386280") {
                Some((ac, dc)) => {
                    println!("    电源按钮: 交流={} ({}), 直流={} ({})", 
                        ac, button_action_name(ac), dc, button_action_name(dc));
                    if ac != 3 || dc != 3 {
                        println!("    [✗] 电源按钮设置不正确，预期: 关机(3)");
                        all_passed = false;
                    } else {
                        println!("    [✓] 电源按钮设置正确");
                    }
                }
                None => {
                    println!("    [!] 无法获取电源按钮设置");
                }
            }
        }
        
        if sleep_button_exists {
            println!("\n  [设置] 睡眠按钮 -> 关闭显示器");
            
            match PowerManager::set_sleep_button_action(api_guid, ButtonAction::TurnOffDisplay, ButtonAction::TurnOffDisplay) {
                Ok(_) => println!("    [API] 睡眠按钮设置成功"),
                Err(e) => {
                    println!("    [API错误] 睡眠按钮设置失败: {}", e);
                    all_passed = false;
                }
            }
            
            std::thread::sleep(Duration::from_millis(100));
            
            println!("\n  [验证] 通过 powercfg 交叉验证:");
            
            match get_button_action_value(cmd_guid, "96996bc0-ad50-47ec-923b-6f41874dd9eb") {
                Some((ac, dc)) => {
                    println!("    睡眠按钮: 交流={} ({}), 直流={} ({})", 
                        ac, button_action_name(ac), dc, button_action_name(dc));
                    if ac != 4 || dc != 4 {
                        println!("    [✗] 睡眠按钮设置不正确，预期: 关闭显示器(4)");
                        all_passed = false;
                    } else {
                        println!("    [✓] 睡眠按钮设置正确");
                    }
                }
                None => {
                    println!("    [!] 无法获取睡眠按钮设置");
                }
            }
        }
        
        if lid_close_exists {
            println!("\n  [设置] 合盖操作 -> 不执行任何操作");
            
            match PowerManager::set_lid_close_action(api_guid, ButtonAction::DoNothing, ButtonAction::DoNothing) {
                Ok(_) => println!("    [API] 合盖操作设置成功"),
                Err(e) => {
                    println!("    [API错误] 合盖操作设置失败: {}", e);
                    all_passed = false;
                }
            }
            
            std::thread::sleep(Duration::from_millis(100));
            
            println!("\n  [验证] 通过 powercfg 交叉验证:");
            
            match get_button_action_value(cmd_guid, "5ca83367-6e45-459f-a27b-476b1d01c936") {
                Some((ac, dc)) => {
                    println!("    合盖操作: 交流={} ({}), 直流={} ({})", 
                        ac, button_action_name(ac), dc, button_action_name(dc));
                    if ac != 0 || dc != 0 {
                        println!("    [✗] 合盖操作设置不正确，预期: 不执行任何操作(0)");
                        all_passed = false;
                    } else {
                        println!("    [✓] 合盖操作设置正确");
                    }
                }
                None => {
                    println!("    [!] 无法获取合盖操作设置");
                }
            }
        }
        
        if start_menu_button_exists {
            println!("\n  [设置] 「开始」菜单电源按钮 -> 关机");
            
            match PowerManager::set_start_menu_button_action(api_guid, StartMenuButtonAction::Shutdown, StartMenuButtonAction::Shutdown) {
                Ok(_) => println!("    [API] 「开始」菜单电源按钮设置成功"),
                Err(e) => {
                    println!("    [API错误] 「开始」菜单电源按钮设置失败: {}", e);
                    all_passed = false;
                }
            }
            
            std::thread::sleep(Duration::from_millis(100));
            
            println!("\n  [验证] 通过 powercfg 交叉验证:");
            
            match get_button_action_value(cmd_guid, "a7066653-8d6c-40a8-910e-a1f54b84c7e5") {
                Some((ac, dc)) => {
                    let ac_name = match ac {
                        0 => "睡眠",
                        1 => "休眠",
                        2 => "关机",
                        _ => "未知",
                    };
                    let dc_name = match dc {
                        0 => "睡眠",
                        1 => "休眠",
                        2 => "关机",
                        _ => "未知",
                    };
                    println!("    「开始」菜单电源按钮: 交流={} ({}), 直流={} ({})", 
                        ac, ac_name, dc, dc_name);
                    if ac != 2 || dc != 2 {
                        println!("    [✗] 「开始」菜单电源按钮设置不正确，预期: 关机(2)");
                        all_passed = false;
                    } else {
                        println!("    [✓] 「开始」菜单电源按钮设置正确");
                    }
                }
                None => {
                    println!("    [!] 无法获取「开始」菜单电源按钮设置");
                }
            }
        }
    }
    
    println!("\n--- 按钮动作验证结果 ---");
    if all_passed {
        println!("[成功] 所有按钮动作设置正确");
    } else {
        println!("[失败] 部分按钮动作设置不正确");
    }
}

fn main() {
    println!("========== 电源计划验证测试 ==========");
    
    run_test_get_active_scheme_cross_validation();
    run_test_set_high_performance_cross_validation();
    run_test_set_balanced_cross_validation();
    run_test_hibernate_status();
    run_test_full_power_configuration_flow();
    run_test_all_power_scheme_timeout_settings();
    run_test_button_actions_cross_validation();
    
    println!("\n========== 所有测试完成 ==========");
}
