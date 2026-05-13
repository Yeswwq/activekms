use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

use crate::console::{AppEvent, LogHelper};
use crate::error::{WlanError, ActiveKmsError};

use super::{
    check_network_connectivity_fast, check_network_connectivity_full, check_network_connectivity_full_with_log, check_network_connectivity_with_retry, disconnect_wifi, get_connection_status,
    get_current_network_type, scan_networks_with_log, WlanHandle, WifiConfig, WifiConfigs, NetworkType,
    NetworkInfo, connect_with_profile, delete_wifi_profile, find_network_by_ssid, find_best_network_by_ssid, find_best_network_from_list,
    delete_all_profiles, ConnectionStatus, ConnectivityResult, connect_wifi_with_algorithm,
    WlanCacheManager,
};

const NETWORK_CHECK_TIMEOUT_MS: u64 = 2000;
const NETWORK_CHECK_MAX_RETRIES: usize = 2;
const NETWORK_CHECK_RETRY_DELAY_MS: u64 = 500;

lazy_static::lazy_static! {
    static ref GLOBAL_CACHE_MANAGER: WlanCacheManager = WlanCacheManager::default();
}

pub struct WifiManager {
    handle: WlanHandle,
    configs: WifiConfigs,
}

impl WifiManager {
    pub fn new() -> Result<Self, WlanError> {
        let handle = WlanHandle::open().map_err(|e| WlanError::InterfaceFailed(format!("无法打开 WLAN 句柄: {}", e)))?;
        let configs = WifiConfigs::from_env();
        Ok(Self { handle, configs })
    }

    pub fn configs(&self) -> &WifiConfigs {
        &self.configs
    }

    pub fn get_network_type(&self) -> NetworkType {
        get_current_network_type()
    }

    pub fn check_network(&self) -> Result<(Duration, String, Option<String>), WlanError> {
        check_network_connectivity_fast(NETWORK_CHECK_TIMEOUT_MS)
    }

    pub fn check_network_full(&self) -> Result<ConnectivityResult, WlanError> {
        check_network_connectivity_full(NETWORK_CHECK_TIMEOUT_MS)
    }

    pub fn check_network_full_with_log(&self, sender: &Sender<AppEvent>) -> Result<ConnectivityResult, WlanError> {
        check_network_connectivity_full_with_log(sender, NETWORK_CHECK_TIMEOUT_MS)
    }

    pub fn check_network_with_retry(&self) -> Result<(Duration, String, Option<String>), WlanError> {
        check_network_connectivity_with_retry(
            NETWORK_CHECK_TIMEOUT_MS,
            NETWORK_CHECK_MAX_RETRIES,
            NETWORK_CHECK_RETRY_DELAY_MS,
        )
    }

    pub fn is_network_available(&self) -> bool {
        check_network_connectivity_fast(NETWORK_CHECK_TIMEOUT_MS).is_ok()
    }

    pub fn get_current_wifi(&self) -> Result<Option<String>, WlanError> {
        let interface_guid = self
            .handle
            .get_interface_guid()
            .map_err(|e| WlanError::InterfaceFailed(format!("获取接口 GUID 失败: {}", e)))?;

        let status = get_connection_status(&self.handle, &interface_guid)
            .map_err(|e| WlanError::InterfaceFailed(format!("获取连接状态失败: {}", e)))?;

        Ok(status.ssid)
    }

    pub fn get_connection_status(&self) -> Result<ConnectionStatus, WlanError> {
        let interface_guid = self
            .handle
            .get_interface_guid()
            .map_err(|e| WlanError::InterfaceFailed(format!("获取接口 GUID 失败: {}", e)))?;

        get_connection_status(&self.handle, &interface_guid)
            .map_err(|e| WlanError::InterfaceFailed(format!("获取连接状态失败: {}", e)))
    }

    pub fn scan_and_find(&self, sender: Option<&Sender<AppEvent>>, ssid: &str) -> Result<Option<NetworkInfo>, WlanError> {
        let interface_guid = self
            .handle
            .get_interface_guid()
            .map_err(|e| WlanError::InterfaceFailed(format!("获取接口 GUID 失败: {}", e)))?;

        if let Some(s) = sender {
            LogHelper::info(s, "正在扫描WiFi网络...");
        }
        
        let networks = scan_networks_with_log(&self.handle, &interface_guid, sender, &GLOBAL_CACHE_MANAGER)
            .map_err(|e| WlanError::ScanFailed(format!("扫描网络失败: {}", e)))?;

        if let Some(s) = sender {
            LogHelper::info(s, format!("扫描完成，发现 {} 个WiFi网络", networks.len()));
        }

        if let Some(network) = find_network_by_ssid(&networks, ssid) {
            if let Some(s) = sender {
                LogHelper::info(s, format!("找到目标WiFi '{}' 信号强度:{}%", ssid, network.signal_quality));
            }
            Ok(Some(network.clone()))
        } else {
            if let Some(s) = sender {
                LogHelper::warning(s, format!("未找到WiFi '{}'", ssid));
            }
            Ok(None)
        }
    }

    pub fn disconnect(&self) -> Result<(), WlanError> {
        let interface_guid = self
            .handle
            .get_interface_guid()
            .map_err(|e| WlanError::InterfaceFailed(format!("获取接口 GUID 失败: {}", e)))?;

        disconnect_wifi(&self.handle, &interface_guid)?;

        for i in 0..10 {
            let delay = Duration::from_millis(300 + (i * 50).min(200));
            thread::sleep(delay);
            
            let status = get_connection_status(&self.handle, &interface_guid)?;
            
            if !status.is_connected {
                return Ok(());
            }
        }
        
        Err(WlanError::DisconnectionTimeout)
    }

    pub fn connect_smart(&self, sender: &Sender<AppEvent>, config: &WifiConfig) -> Result<(), WlanError> {
        let interface_guid = self
            .handle
            .get_interface_guid()
            .map_err(|e| WlanError::InterfaceFailed(format!("获取接口 GUID 失败: {}", e)))?;

        LogHelper::info(sender, format!("正在扫描WiFi网络 '{}'...", config.ssid));
        let networks = scan_networks_with_log(&self.handle, &interface_guid, Some(sender), &GLOBAL_CACHE_MANAGER)
            .map_err(|e| WlanError::ScanFailed(format!("扫描网络失败: {}", e)))?;

        LogHelper::info(sender, format!("扫描完成，发现 {} 个WiFi网络", networks.len()));

        let network = find_network_by_ssid(&networks, &config.ssid);
        
        if let Some(net) = network {
            LogHelper::info(sender, format!(
                "找到WiFi '{}' - 信号强度:{}% 认证:{} 加密:{}",
                config.ssid, 
                net.signal_quality,
                net.auth_algorithm_str(),
                net.cipher_algorithm_str()
            ));

            if let Some(ref profile_name) = net.profile_name {
                LogHelper::info(sender, format!("使用已有配置文件连接: {}", profile_name));
                connect_with_profile(&self.handle, &interface_guid, profile_name)?;
            } else {
                LogHelper::info(sender, "创建动态配置文件并连接...");
                connect_wifi_with_algorithm(
                    &self.handle,
                    &interface_guid,
                    config,
                    net.auth_algorithm,
                    net.cipher_algorithm,
                )?;
            }
        } else {
            LogHelper::error(sender, format!("未找到WiFi '{}'，无法连接", config.ssid));
            return Err(WlanError::new(0, format!("未找到WiFi网络: {}", config.ssid)));
        }

        const MAX_WAIT_TIME: Duration = Duration::from_secs(30);
        const STABLE_CHECK_COUNT: usize = 2;
        const CHECK_INTERVAL_MS: u64 = 1000;
        let start_time = Instant::now();
        let mut stable_count = 0;
        let mut first_connected_time: Option<Instant> = None;

        LogHelper::debug(sender, "开始等待连接建立...");
        
        while start_time.elapsed() < MAX_WAIT_TIME {
            thread::sleep(Duration::from_millis(CHECK_INTERVAL_MS));
            
            let status = get_connection_status(&self.handle, &interface_guid)?;
            
            LogHelper::debug(sender, format!(
                "连接状态: is_connected={}, is_connecting={}, is_authenticating={}, ssid={:?}, stable_count={}",
                status.is_connected, status.is_connecting, status.is_authenticating, status.ssid, stable_count
            ));
            
            if status.is_connected {
                if let Some(ref connected_ssid) = status.ssid {
                    if connected_ssid == &config.ssid {
                        if first_connected_time.is_none() {
                            first_connected_time = Some(Instant::now());
                            LogHelper::debug(sender, "首次检测到连接成功，开始稳定性验证");
                        }
                        
                        stable_count += 1;
                        LogHelper::debug(sender, format!(
                            "连接稳定计数: {}/{} (已稳定 {:?})",
                            stable_count, STABLE_CHECK_COUNT, first_connected_time.unwrap().elapsed()
                        ));
                        
                        if stable_count >= STABLE_CHECK_COUNT {
                            LogHelper::debug(sender, format!("连接验证完成，总耗时 {:?}", start_time.elapsed()));
                            return Ok(());
                        }
                    } else {
                        LogHelper::debug(sender, format!("连接到错误的WiFi: {} (期望: {})", connected_ssid, config.ssid));
                        stable_count = 0;
                        first_connected_time = None;
                    }
                } else {
                    LogHelper::debug(sender, "已连接但SSID为空，可能正在进行DHCP配置");
                    if first_connected_time.is_some() {
                        stable_count += 1;
                        if stable_count >= STABLE_CHECK_COUNT {
                            LogHelper::debug(sender, format!("连接验证完成(SSID为空)，总耗时 {:?}", start_time.elapsed()));
                            return Ok(());
                        }
                    }
                }
            } else if status.is_connecting {
                LogHelper::debug(sender, format!(
                    "正在连接中... 状态: {}",
                    if status.is_authenticating { "认证中" }
                    else if status.is_associating { "关联中" }
                    else if status.is_discovering { "发现中" }
                    else { "连接中" }
                ));
            } else {
                LogHelper::debug(sender, format!("未连接状态: {}", status.interface_state));
                stable_count = 0;
                first_connected_time = None;
            }
        }
        
        LogHelper::error(sender, format!("连接超时，已等待 {:?}", start_time.elapsed()));
        Err(WlanError::ConnectionTimeout)
    }

    pub fn connect_smart_with_retry(&self, sender: &Sender<AppEvent>, config: &WifiConfig, retries: usize) -> Result<(), WlanError> {
        for attempt in 0..=retries {
            if attempt > 0 {
                let delay = Duration::from_secs(1 << attempt.min(4));
                LogHelper::info(sender, format!("智能重试连接 {} ({}/{})，等待 {:?}...", config.ssid, attempt, retries, delay));
                thread::sleep(delay);
            }

            LogHelper::info(sender, format!("WiFi连接尝试中 ({}/{})...", attempt + 1, retries + 1));
            match self.connect_smart(sender, config) {
                Ok(_) => {
                    LogHelper::info(sender, "WiFi连接成功，等待网络就绪...");
                    for check_attempt in 0..5 {
                        if check_attempt > 0 {
                            LogHelper::debug(sender, format!("网络未就绪，继续等待... ({}/5)", check_attempt));
                        }
                        
                        thread::sleep(Duration::from_secs(1));
                        
                        if self.is_network_available() {
                            LogHelper::success(sender, "网络已就绪");
                            return Ok(());
                        }
                    }
                    
                    LogHelper::warning(sender, "WiFi已连接但网络未就绪，继续尝试...");
                }
                Err(_e) => {
                    LogHelper::warning(sender, format!("智能连接 {} 失败: {}", config.ssid, _e));
                }
            }
        }
        Err(WlanError::ConnectionTimeout)
    }

    pub fn delete_profile(&self, profile_name: &str) -> Result<(), WlanError> {
        let interface_guid = self
            .handle
            .get_interface_guid()
            .map_err(|e| WlanError::InterfaceFailed(format!("获取接口 GUID 失败: {}", e)))?;

        delete_wifi_profile(&self.handle, &interface_guid, profile_name)?;

        Ok(())
    }

    pub fn cleanup_all_profiles(&self) -> Result<(), WlanError> {
        let interface_guid = self
            .handle
            .get_interface_guid()
            .map_err(|e| WlanError::InterfaceFailed(format!("获取接口 GUID 失败: {}", e)))?;
        
        delete_all_profiles(&self.handle, &interface_guid)?;
        
        Ok(())
    }

    pub fn connect_best_signal(&self, sender: &Sender<AppEvent>, configs: &[&WifiConfig]) -> Result<String, WlanError> {
        let interface_guid = self
            .handle
            .get_interface_guid()
            .map_err(|e| WlanError::InterfaceFailed(format!("获取接口 GUID 失败: {}", e)))?;

        LogHelper::info(sender, "正在扫描WiFi网络...");
        let networks = scan_networks_with_log(&self.handle, &interface_guid, Some(sender), &GLOBAL_CACHE_MANAGER)
            .map_err(|e| WlanError::ScanFailed(format!("扫描网络失败: {}", e)))?;
        
        if networks.is_empty() {
            return Err(WlanError::new(0, "未扫描到任何WiFi网络"));
        }

        LogHelper::info(sender, format!("扫描完成，发现 {} 个WiFi网络", networks.len()));

        let ssids: Vec<&str> = configs.iter().map(|c| c.ssid.as_str()).collect();
        
        if let Some(best_network) = find_best_network_from_list(&networks, &ssids) {
            LogHelper::info(sender, format!(
                "选择信号最好的WiFi: {} (信号强度: {}%, 认证: {}, 加密: {})",
                best_network.ssid,
                best_network.signal_quality,
                best_network.auth_algorithm_str(),
                best_network.cipher_algorithm_str()
            ));

            let config = match configs.iter().find(|c| c.ssid == best_network.ssid) {
                Some(c) => c,
                None => {
                    LogHelper::warning(sender, format!("未找到WiFi '{}' 的配置信息", best_network.ssid));
                    return Err(WlanError::new(0, format!("未找到WiFi配置: {}", best_network.ssid)));
                }
            };
            
            if best_network.can_connect() {
                connect_wifi_with_algorithm(
                    &self.handle,
                    &interface_guid,
                    config,
                    best_network.auth_algorithm,
                    best_network.cipher_algorithm,
                )?;

                self.wait_for_connection(sender, &config.ssid)?;
                return Ok(best_network.ssid.clone());
            } else {
                LogHelper::warning(sender, format!(
                    "WiFi '{}' 不可连接: {}",
                    best_network.ssid,
                    best_network.not_connectable_reason_str()
                ));
            }
        }

        Err(WlanError::new(0, "未找到可连接的WiFi网络"))
    }

    fn wait_for_connection(&self, sender: &Sender<AppEvent>, expected_ssid: &str) -> Result<(), WlanError> {
        let interface_guid = self.handle.get_interface_guid()
            .map_err(|e| WlanError::InterfaceFailed(format!("获取接口 GUID 失败: {}", e)))?;

        const MAX_WAIT_TIME: Duration = Duration::from_secs(30);
        const STABLE_CHECK_COUNT: usize = 2;
        let start_time = Instant::now();
        let mut stable_count = 0;

        LogHelper::debug(sender, "开始等待连接建立...");
        
        while start_time.elapsed() < MAX_WAIT_TIME {
            thread::sleep(Duration::from_millis(1000));
            
            let status = get_connection_status(&self.handle, &interface_guid)?;
            
            if status.is_connected {
                if let Some(ref connected_ssid) = status.ssid {
                    if connected_ssid == expected_ssid {
                        stable_count += 1;
                        if stable_count >= STABLE_CHECK_COUNT {
                            LogHelper::debug(sender, format!("连接验证完成，总耗时 {:?}", start_time.elapsed()));
                            return Ok(());
                        }
                    }
                }
            }
        }
        
        Err(WlanError::ConnectionTimeout)
    }

    pub fn connect_simple(&self, sender: &Sender<AppEvent>, ssid: &str, password: &str) -> Result<(), WlanError> {
        let config = WifiConfig {
            ssid: ssid.to_string(),
            password: password.to_string(),
        };
        self.connect_smart(sender, &config)
    }

    pub fn connect_simple_with_retry(&self, sender: &Sender<AppEvent>, ssid: &str, password: &str, retries: usize) -> Result<(), WlanError> {
        let config = WifiConfig {
            ssid: ssid.to_string(),
            password: password.to_string(),
        };
        self.connect_smart_with_retry(sender, &config, retries)
    }

    pub fn connect_auto(&self, sender: &Sender<AppEvent>, ssid: &str, password: &str) -> Result<(), WlanError> {
        let interface_guid = self.handle.get_interface_guid()
            .map_err(|e| WlanError::InterfaceFailed(format!("获取接口 GUID 失败: {}", e)))?;

        LogHelper::info(sender, format!("正在扫描WiFi网络 '{}'...", ssid));
        let networks = scan_networks_with_log(&self.handle, &interface_guid, Some(sender), &GLOBAL_CACHE_MANAGER)
            .map_err(|e| WlanError::ScanFailed(format!("扫描网络失败: {}", e)))?;

        if let Some(network) = find_best_network_by_ssid(&networks, ssid) {
            LogHelper::info(sender, format!(
                "找到WiFi '{}' - 信号:{}% 认证:{} 加密:{} 可连接:{}",
                ssid,
                network.signal_quality,
                network.auth_algorithm_str(),
                network.cipher_algorithm_str(),
                network.can_connect()
            ));

            if !network.can_connect() {
                return Err(WlanError::new(0, format!(
                    "WiFi不可连接: {}",
                    network.not_connectable_reason_str()
                )));
            }

            if let Some(ref profile_name) = network.profile_name {
                LogHelper::info(sender, format!("使用已有配置文件: {}", profile_name));
                connect_with_profile(&self.handle, &interface_guid, profile_name)?;
            } else {
                let config = WifiConfig {
                    ssid: ssid.to_string(),
                    password: password.to_string(),
                };
                connect_wifi_with_algorithm(
                    &self.handle,
                    &interface_guid,
                    &config,
                    network.auth_algorithm,
                    network.cipher_algorithm,
                )?;
            }

            self.wait_for_connection(sender, ssid)?;
            Ok(())
        } else {
            Err(WlanError::new(0, format!("未找到WiFi网络: {}", ssid)))
        }
    }
}

pub fn handle_network_connection(sender: &Sender<AppEvent>) -> Result<(), ActiveKmsError> {
    let manager = WifiManager::new()?;
    let configs = manager.configs();

    LogHelper::info(sender, "正在检测网络类型...");
    let network_type = manager.get_network_type();
    LogHelper::info(sender, format!("当前网络类型: {}", network_type.to_chinese()));

    if !network_type.has_network() {
        LogHelper::warning(sender, "未检测到以太网或无线网络连接，跳过网络连通性测试");
        if should_skip_wifi_config(sender, configs) {
            return Ok(());
        }
        return connect_wifi_by_signal_quality(sender, &manager, configs);
    }

    let interface_guid = manager.handle.get_interface_guid()
        .map_err(|e| WlanError::InterfaceFailed(format!("获取接口 GUID 失败: {}", e)))?;
    
    let connection_status = get_connection_status(&manager.handle, &interface_guid)
        .map_err(|e| WlanError::InterfaceFailed(format!("获取连接状态失败: {}", e)))?;

    if let Some(ref ssid) = connection_status.ssid {
        LogHelper::info(sender, format!("当前连接的WiFi: {}", ssid));
        
        if connection_status.is_authenticating {
            LogHelper::warning(sender, format!("WiFi '{}' 正在认证中，等待认证完成...", ssid));
            thread::sleep(Duration::from_secs(3));
        }
    }

    LogHelper::info(sender, "========== 开始执行网络连通性测试任务 ==========");
    LogHelper::info(sender, "正在检测网络连通性...");
    LogHelper::info(sender, "测试项目: IP地址TCP端口(53/80) + 域名TCP端口(80/443)");
    match manager.check_network_full_with_log(sender) {
        Ok(_) => {
            return Ok(());
        }
        Err(e) => {
            LogHelper::warning(sender, format!("网络连通测试失败: {}", e));
            if connection_status.is_connected {
                LogHelper::warning(sender, format!("WiFi已连接但网络不通 (状态: {})，可能原因：", connection_status.interface_state));
                LogHelper::info(sender, "1. WIFI距离远、信号弱");
                LogHelper::info(sender, "2. 网络防火墙限制");
                LogHelper::info(sender, "3. DNS服务器不可用");
                LogHelper::info(sender, "继续执行后续任务...");
                thread::sleep(Duration::from_secs(2));
                return Ok(());
            } else if connection_status.is_authenticating {
                LogHelper::warning(sender, "WiFi正在认证中，网络暂时不可用");
                LogHelper::info(sender, "继续执行后续任务...");
                thread::sleep(Duration::from_secs(2));
                return Ok(());
            } else {
                LogHelper::warning(sender, "网络不通，尝试连接 WiFi...");
            }
        }
    }

    if should_skip_wifi_config(sender, configs) {
        return Ok(());
    }

    if network_type == NetworkType::Wireless {
        LogHelper::info(sender, "检测到无线网络，先断开当前连接...");
        if let Err(e) = manager.disconnect() {
            LogHelper::warning(sender, format!("断开连接失败: {}", e));
        }
        thread::sleep(Duration::from_secs(1));
    }

    connect_wifi_by_signal_quality(sender, &manager, configs)
}

fn should_skip_wifi_config(sender: &Sender<AppEvent>, configs: &WifiConfigs) -> bool {
    if configs.is_empty() {
        LogHelper::warning(sender, "未配置 WiFi 信息，跳过 WiFi 连接");
        thread::sleep(Duration::from_secs(2));
        return true;
    }

    if configs.is_default() {
        LogHelper::warning(sender, "检测到完全默认的 WiFi 配置 (wifi1=test1, password1=test1, wifi2=test2, password2=test2)");
        LogHelper::info(sender, "检查条件: 只有当所有4个配置都是默认值时才会跳过连接");
        LogHelper::info(sender, "修改方法: 编辑 start.cmd 文件，将第5-8行的 test1/test2 替换为您的 WiFi 名称和密码");
        LogHelper::info(sender, "示例: set wifi1=MyHomeWiFi");
        LogHelper::info(sender, "       set password1=MyPassword123");
        LogHelper::warning(sender, "跳过 WiFi 连接，继续执行激活等操作");
        thread::sleep(Duration::from_secs(2));
        return true;
    }

    false
}

fn connect_wifi_by_signal_quality(sender: &Sender<AppEvent>, manager: &WifiManager, configs: &WifiConfigs) -> Result<(), ActiveKmsError> {
    LogHelper::info(sender, "========== 信号质量优先连接策略 ==========");
    LogHelper::info(sender, "扫描WiFi网络，分析信号质量...");
    
    let config_slice = configs.as_slice();
    if config_slice.is_empty() {
        LogHelper::warning(sender, "没有可用的WiFi配置");
        return Ok(());
    }

    let ssids: Vec<&str> = config_slice.iter().map(|c| c.ssid.as_str()).collect();
    LogHelper::info(sender, format!("配置的WiFi: {}", ssids.join(", ")));

    match manager.connect_best_signal(sender, &config_slice) {
        Ok(connected_ssid) => {
            LogHelper::success(sender, format!("已连接到信号最好的WiFi: {}", connected_ssid));
            
            thread::sleep(Duration::from_secs(2));
            for check_attempt in 0..3 {
                if check_attempt > 0 {
                    thread::sleep(Duration::from_secs(2));
                }
                LogHelper::info(sender, format!("网络检查中... ({}/3)", check_attempt + 1));
                
                if manager.is_network_available() {
                    LogHelper::success(sender, "网络连通");
                    return Ok(());
                }
            }
            
            LogHelper::warning(sender, "WiFi已连接但网络暂时不通");
            return Ok(());
        }
        Err(e) => {
            LogHelper::warning(sender, format!("信号优先连接失败: {}", e));
            LogHelper::info(sender, "尝试按顺序连接...");
        }
    }

    for (idx, config) in config_slice.iter().enumerate() {
        LogHelper::info(sender, format!("尝试连接 WiFi {} ({}/{})...", config.ssid, idx + 1, config_slice.len()));
        thread::sleep(Duration::from_secs(1));

        match manager.connect_smart_with_retry(sender, config, 0) {
            Ok(_) => {
                LogHelper::success(sender, format!("已连接到 {}", config.ssid));
                
                thread::sleep(Duration::from_secs(2));
                for check_attempt in 0..3 {
                    if check_attempt > 0 {
                        thread::sleep(Duration::from_secs(2));
                    }
                    LogHelper::info(sender, format!("网络检查中... ({}/3)", check_attempt + 1));
                    
                    if manager.is_network_available() {
                        LogHelper::success(sender, "网络连通");
                        return Ok(());
                    }
                }
                
                LogHelper::warning(sender, format!("{} 已连接但网络暂时不通", config.ssid));
                if let Err(e) = manager.disconnect() {
                    LogHelper::warning(sender, format!("断开连接失败: {}", e));
                }
                thread::sleep(Duration::from_secs(1));
            }
            Err(e) => {
                LogHelper::warning(sender, format!("连接 {} 失败: {}", config.ssid, e));
            }
        }
    }

    LogHelper::warning(sender, "所有WiFi连接尝试失败，继续执行后续任务...");
    thread::sleep(Duration::from_secs(2));
    Ok(())
}
